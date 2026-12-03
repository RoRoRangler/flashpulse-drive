<script lang="ts">
  import { onMount, onDestroy } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import * as echarts from "./charts";
  import type { Volume, DriveHealth, StressTestConfig, StressTestSample, StressTestSummary, StressTestStatus } from "./types";
  import { formatBytes } from "./types";
  import Icon from "./ui/Icon.svelte";

  let {
    volume,
    health,
  }: {
    volume: Volume | null;
    health?: DriveHealth | null;
  } = $props();

  // Configuration state
  let workloadMode = $state<"comprehensive" | "video_stream" | "iops_torture" | "counterfeit_verify">("comprehensive");
  let durationSeconds = $state<number>(0); // 0 = continuous loop until stopped
  let verifyIntegrity = $state<boolean>(true);

  // Execution state
  let isRunning = $state<boolean>(false);
  let starting = $state<boolean>(false);
  let stopping = $state<boolean>(false);
  let userCancelled = $state<boolean>(false);
  let errorMessage = $state<string | null>(null);
  let activeRunId = $state<number | null>(null);
  const retiredRunIds = new Set<number>();

  // Telemetry data
  let samples = $state<StressTestSample[]>([]);
  let currentSample = $state<StressTestSample | null>(null);
  let summary = $state<StressTestSummary | null>(null);
  let activeTab = $state<"timeseries" | "chunks" | "logs">("timeseries");

  // Chart elements & instances
  let timeChartEl = $state<HTMLDivElement>();
  let timeChart: echarts.ECharts | null = null;
  let chunkChartEl = $state<HTMLDivElement>();
  let chunkChart: echarts.ECharts | null = null;

  let unlistenPoint: UnlistenFn | null = null;
  let unlistenComplete: UnlistenFn | null = null;
  let chartUpdateScheduled = false;

  // Max samples to keep in memory for graph & tier aggregation performance
  const MAX_POINTS = 300;
  const MAX_TIER_SAMPLES = 500;

  function pushBounded(arr: number[], val: number, maxLen = MAX_TIER_SAMPLES) {
    if (arr.length >= maxLen) {
      arr.shift();
    }
    arr.push(val);
  }

  function parseRunIdFromStartResponse(resp: string): number | null {
    const match = resp.match(/Run ID:\s*(\d+)/i);
    if (!match) return null;
    const parsed = Number(match[1]);
    return Number.isFinite(parsed) ? parsed : null;
  }

  function isStaleRunEvent(eventRunId: number | null | undefined): boolean {
    if (eventRunId == null) return false;
    if (retiredRunIds.has(eventRunId)) return true;
    if (activeRunId !== null && eventRunId !== activeRunId) return true;
    return false;
  }

  // Workload Tier Definitions for Silicon Scaling Analysis
  interface WorkloadTier {
    id: string;
    bytes: number;
    shortLabel: string;
    axisLabel: string;
    category: "random" | "sequential";
    icon: string;
    useCase: string;
    targetBadge: string;
    targetMinMbS: number;
    targetIops?: number;
    desc: string;
  }

  const WORKLOAD_TIERS: WorkloadTier[] = [
    {
      id: "4k_random",
      bytes: 4 * 1024,
      shortLabel: "4 KB Random",
      axisLabel: "4 KB\nRandom",
      category: "random",
      icon: "📱",
      useCase: "App Performance & OS Boot (A1/A2)",
      targetBadge: "Target: A1 (1.5 MB/s)",
      targetMinMbS: 1.5,
      targetIops: 1500,
      desc: "Simulates OS boot disks (Raspberry Pi), SQLite queries, and app data caches. Heavily bound by FTL IOPS.",
    },
    {
      id: "16k_random",
      bytes: 16 * 1024,
      shortLabel: "16 KB Random",
      axisLabel: "16 KB\nClustered",
      category: "random",
      icon: "🗂️",
      useCase: "Database & Filesystem Metadata",
      targetBadge: "Target: A2 Clustered",
      targetMinMbS: 4.0,
      targetIops: 500,
      desc: "Tests Flash Translation Layer (FTL) page remapping and clustered filesystem metadata flushes.",
    },
    {
      id: "1m_seq",
      bytes: 1024 * 1024,
      shortLabel: "1 MB Sequential",
      axisLabel: "1 MB\nPhoto RAW",
      category: "sequential",
      icon: "📷",
      useCase: "Photo RAW & Continuous Bursts",
      targetBadge: "Target: Class 10 (10 MB/s)",
      targetMinMbS: 10.0,
      desc: "Standard mirrorless/DSLR camera continuous RAW photo bursts and standard 1080p video ingest.",
    },
    {
      id: "16m_seq",
      bytes: 16 * 1024 * 1024,
      shortLabel: "16 MB Sequential",
      axisLabel: "16 MB\n4K Cinema",
      category: "sequential",
      icon: "🎬",
      useCase: "4K UHD Cinema Streams (ProRes/XAVC)",
      targetBadge: "Target: V30/V60 (30–60 MB/s)",
      targetMinMbS: 30.0,
      desc: "High-bitrate 4K 60p, ProRes 422 HQ video recording. Requires steady multi-plane NAND allocation.",
    },
    {
      id: "64m_seq",
      bytes: 64 * 1024 * 1024,
      shortLabel: "64 MB Sequential",
      axisLabel: "64 MB\n8K Cinema",
      category: "sequential",
      icon: "🎥",
      useCase: "8K Cinema & Deep Buffer Soak",
      targetBadge: "Target: V90 (90 MB/s)",
      targetMinMbS: 60.0,
      desc: "Prolonged massive buffer stream. Exposes thermal throttling, SLC cache overflow, and FTL garbage collection stalls.",
    },
  ];

  interface TierStatsData {
    speeds: number[];
    latencies: number[];
    iopsList: number[];
  }

  function createInitialTierStats(): Record<string, TierStatsData> {
    return {
      "4k_random": { speeds: [], latencies: [], iopsList: [] },
      "16k_random": { speeds: [], latencies: [], iopsList: [] },
      "1m_seq": { speeds: [], latencies: [], iopsList: [] },
      "16m_seq": { speeds: [], latencies: [], iopsList: [] },
      "64m_seq": { speeds: [], latencies: [], iopsList: [] },
    };
  }

  let tierStatsMap = $state<Record<string, TierStatsData>>(createInitialTierStats());

  function getTierIdForSample(pt: StressTestSample): string {
    if (pt.chunk_size_bytes <= 8 * 1024) return "4k_random";
    if (pt.chunk_size_bytes <= 64 * 1024) return "16k_random";
    if (pt.chunk_size_bytes <= 4 * 1024 * 1024) return "1m_seq";
    if (pt.chunk_size_bytes <= 32 * 1024 * 1024) return "16m_seq";
    return "64m_seq";
  }

  function getCalculatedTierStats(tierId: string) {
    const d = tierStatsMap[tierId];
    if (!d || d.speeds.length === 0) {
      return {
        count: 0,
        avg: 0,
        peak: 0,
        avgLatency: 0,
        iops: 0,
      };
    }

    const sorted = [...d.speeds].sort((a, b) => a - b);
    const p95Idx = Math.min(Math.floor(sorted.length * 0.95), sorted.length - 1);
    const peak = sorted[p95Idx];

    const countToUse = sorted.length >= 10 ? p95Idx + 1 : sorted.length;
    const avg = sorted.slice(0, countToUse).reduce((a, b) => a + b, 0) / countToUse;

    const avgLatency = d.latencies.reduce((a, b) => a + b, 0) / d.latencies.length;
    const avgIops = d.iopsList.length ? d.iopsList.reduce((a, b) => a + b, 0) / d.iopsList.length : 0;

    return {
      count: d.speeds.length,
      avg: Math.round(avg * 10) / 10,
      peak: Math.round(peak * 10) / 10,
      avgLatency: Math.round(avgLatency * 10) / 10,
      iops: Math.round(avgIops),
    };
  }

  onMount(async () => {
    // Listen for real-time stress test telemetry samples
    try {
      unlistenPoint = await listen<StressTestSample>("stress-test-point", (event) => {
        if (userCancelled || stopping) return;
        const pt = event.payload;
        if (isStaleRunEvent(pt.run_id)) return;
        if (activeRunId === null && pt.run_id != null) {
          activeRunId = pt.run_id;
        }

        currentSample = pt;
        isRunning = true;

        // Append sample with sliding window
        if (samples.length >= MAX_POINTS) {
          samples.shift();
        }
        samples.push(pt);

        // Update workload tier aggregation with outlier sanitization and bounded 500-item window
        const tierId = getTierIdForSample(pt);
        if (tierStatsMap[tierId]) {
          const isRandom = tierId.includes("random");
          // Eliminate single-microsecond CPU/SRAM cache spikes (e.g. 2,326 MB/s on 4KB)
          const sanitizedSpeed = isRandom
            ? Math.min(pt.instant_mb_s, 250.0)
            : Math.min(pt.instant_mb_s, 600.0);
          pushBounded(tierStatsMap[tierId].speeds, sanitizedSpeed);
          pushBounded(tierStatsMap[tierId].latencies, pt.latency_ms);
          if (pt.iops && pt.iops > 0) {
            pushBounded(tierStatsMap[tierId].iopsList, Math.min(pt.iops, 50000.0));
          } else if (isRandom && pt.latency_ms > 0) {
            pushBounded(
              tierStatsMap[tierId].iopsList,
              Math.min(1000.0 / Math.max(pt.latency_ms, 0.05), 50000.0)
            );
          }
        }

        if (!chartUpdateScheduled) {
          chartUpdateScheduled = true;
          requestAnimationFrame(() => {
            chartUpdateScheduled = false;
            updateTimeChart();
            if (activeTab === "chunks") {
              updateChunkChart();
            }
          });
        }
      });

      unlistenComplete = await listen<StressTestSummary>("stress-test-complete", (event) => {
        const sum = event.payload;
        if (isStaleRunEvent(sum.run_id)) return;
        if (sum.run_id != null) {
          retiredRunIds.add(sum.run_id);
        }
        activeRunId = null;
        summary = sum;
        isRunning = false;
        stopping = false;
        userCancelled = false;
        updateTimeChart();
        updateChunkChart();
      });

      // Poll initial status
      const status = await invoke<StressTestStatus>("get_stress_test_status");
      if (status.is_running) {
        isRunning = true;
        if (status.current_sample) {
          currentSample = status.current_sample;
          if (status.current_sample.run_id != null) {
            activeRunId = status.current_sample.run_id;
          }
        }
      } else if (status.summary) {
        summary = status.summary;
      }
    } catch (e) {
      console.error("Stress test listener setup error:", e);
    }

    window.addEventListener("resize", handleResize);
    setTimeout(updateTimeChart, 80);
  });

  onDestroy(() => {
    if (unlistenPoint) unlistenPoint();
    if (unlistenComplete) unlistenComplete();
    window.removeEventListener("resize", handleResize);
    if (timeChart) timeChart.dispose();
    if (chunkChart) chunkChart.dispose();
  });

  function handleResize() {
    timeChart?.resize();
    chunkChart?.resize();
  }

  async function startTest() {
    if (!volume?.mount_point || isRunning || starting) return;
    starting = true;
    userCancelled = false;
    stopping = false;
    errorMessage = null;
    summary = null;
    samples = [];
    tierStatsMap = createInitialTierStats();
    if (activeRunId !== null) {
      retiredRunIds.add(activeRunId);
      activeRunId = null;
    }
    if (currentSample?.run_id != null) {
      retiredRunIds.add(currentSample.run_id);
    }
    currentSample = null;

    const config: StressTestConfig = {
      mount_point: volume.mount_point,
      duration_seconds: durationSeconds > 0 ? durationSeconds : null,
      target_mb: null,
      workload_mode: workloadMode,
      verify_integrity: verifyIntegrity,
    };

    try {
      const resp = await invoke<string>("start_continuous_stress_test", {
        mountPoint: volume.mount_point,
        config,
      });
      const parsedId = parseRunIdFromStartResponse(resp);
      if (parsedId !== null) {
        activeRunId = parsedId;
        retiredRunIds.delete(parsedId);
      }
      isRunning = true;
    } catch (e: unknown) {
      errorMessage = typeof e === "string"
        ? e
        : e instanceof Error
          ? e.message
          : JSON.stringify(e);
      isRunning = false;
    } finally {
      starting = false;
    }
  }

  async function stopTest() {
    if (stopping) return;
    stopping = true;
    userCancelled = true;
    isRunning = false;
    if (activeRunId !== null) {
      retiredRunIds.add(activeRunId);
      activeRunId = null;
    }
    if (currentSample?.run_id != null) {
      retiredRunIds.add(currentSample.run_id);
    }
    try {
      await invoke<boolean>("stop_continuous_stress_test");
    } catch (e: unknown) {
      console.error("Stop test error:", e);
    } finally {
      stopping = false;
    }
  }

  function initOrGetTimeChart(): echarts.ECharts | null {
    if (!timeChartEl) return null;
    if (!timeChart) {
      timeChart = echarts.init(timeChartEl, "dark", { renderer: "canvas" });
    }
    return timeChart;
  }

  function updateTimeChart() {
    const chart = initOrGetTimeChart();
    if (!chart) return;

    if (samples.length === 0) {
      chart.setOption({
        backgroundColor: "transparent",
        animation: false,
        title: {
          text: "STANDBY: Ready for Endurance Stress Run",
          subtext: "Click 'Start Continuous Stress Test' above to map real-time silicon throughput",
          left: "center",
          top: "40%",
          textStyle: { color: "#64748b", fontSize: 13, fontWeight: "normal" },
          subtextStyle: { color: "#475569", fontSize: 11 },
        },
        grid: { left: 55, right: 60, top: 35, bottom: 35 },
        legend: {
          data: ["Sequential Write", "Random Write", "Latency Spike"],
          textStyle: { color: "#94a3b8", fontSize: 11 },
          top: 4,
        },
        xAxis: {
          type: "category",
          data: ["0s", "10s", "20s", "30s", "40s", "50s", "60s"],
          axisLine: { lineStyle: { color: "rgba(255,255,255,0.15)" } },
          axisLabel: { color: "#64748b", fontSize: 10 },
        },
        yAxis: [
          {
            type: "value",
            name: "MB/s",
            max: 120,
            nameTextStyle: { color: "#22c55e", fontSize: 11 },
            axisLine: { lineStyle: { color: "rgba(255,255,255,0.15)" } },
            splitLine: { lineStyle: { color: "rgba(255,255,255,0.05)" } },
            axisLabel: { color: "#94a3b8", fontSize: 10 },
          },
          {
            type: "value",
            name: "ms",
            max: 200,
            nameTextStyle: { color: "#f59e0b", fontSize: 11 },
            position: "right",
            axisLine: { lineStyle: { color: "rgba(255,255,255,0.15)" } },
            splitLine: { show: false },
            axisLabel: { color: "#f59e0b", fontSize: 10 },
          },
        ],
        series: [
          {
            name: "Sequential Write",
            type: "line",
            data: [],
            markLine: {
              silent: true,
              symbol: "none",
              data: [
                { yAxis: 90, lineStyle: { color: "#a855f7", type: "dashed", width: 1 }, label: { formatter: "V90 (8K)", position: "insideEndTop", color: "#c084fc", fontSize: 9 } },
                { yAxis: 60, lineStyle: { color: "#3b82f6", type: "dashed", width: 1 }, label: { formatter: "V60 (6K)", position: "insideEndTop", color: "#60a5fa", fontSize: 9 } },
                { yAxis: 30, lineStyle: { color: "#10b981", type: "dashed", width: 1 }, label: { formatter: "V30 (4K)", position: "insideEndTop", color: "#34d399", fontSize: 9 } },
                { yAxis: 10, lineStyle: { color: "#eab308", type: "dashed", width: 1 }, label: { formatter: "Class 10", position: "insideEndTop", color: "#facc15", fontSize: 9 } },
              ],
            },
          },
        ],
      });
      return;
    }

    const times = samples.map((s) => `${s.elapsed_secs.toFixed(1)}s`);
    const seqData = samples.map((s) => (s.phase.includes("Sequential") ? s.instant_mb_s : null));
    const randomData = samples.map((s) => (s.phase.includes("Random") ? s.instant_mb_s : null));
    const latencyData = samples.map((s) => s.latency_ms);

    chart.setOption({
      title: { show: false },
      backgroundColor: "transparent",
      animation: false,
      grid: { left: 55, right: 60, top: 35, bottom: 35 },
      tooltip: {
        trigger: "axis",
        backgroundColor: "rgba(18, 22, 34, 0.95)",
        borderColor: "rgba(99, 102, 241, 0.4)",
        textStyle: { color: "#e2e8f0", fontSize: 12 },
        formatter: (params: any) => {
          if (!params || !params.length) return "";
          const idx = params[0].dataIndex;
          const s = samples[idx];
          if (!s) return "";
          return `
            <div style="font-weight: 700; margin-bottom: 4px; color: #fff;">${s.phase} (${s.elapsed_secs.toFixed(1)}s)</div>
            <div style="display: flex; justify-content: space-between; gap: 16px; font-size: 11px;">
              <span style="color: #94a3b8;">Block Size:</span>
              <span style="font-weight: 600;">${formatBytes(s.chunk_size_bytes)}</span>
            </div>
            <div style="display: flex; justify-content: space-between; gap: 16px; font-size: 11px;">
              <span style="color: #22c55e;">Throughput:</span>
              <span style="font-weight: 600; color: #22c55e;">${s.instant_mb_s.toFixed(1)} MB/s</span>
            </div>
            <div style="display: flex; justify-content: space-between; gap: 16px; font-size: 11px;">
              <span style="color: #f59e0b;">Write Latency:</span>
              <span style="font-weight: 600; color: #f59e0b;">${s.latency_ms.toFixed(2)} ms</span>
            </div>
            ${s.iops ? `<div style="display: flex; justify-content: space-between; gap: 16px; font-size: 11px;"><span style="color: #38bdf8;">IOPS:</span><span style="font-weight: 600; color: #38bdf8;">${s.iops.toFixed(0)} IOPS</span></div>` : ""}
            <div style="display: flex; justify-content: space-between; gap: 16px; font-size: 11px; margin-top: 4px; border-top: 1px solid rgba(255,255,255,0.1); padding-top: 4px;">
              <span style="color: #94a3b8;">Total Written:</span>
              <span>${formatBytes(s.total_bytes_written)}</span>
            </div>
          `;
        },
      },
      legend: {
        data: ["Sequential Write", "Random Write", "Latency Spike"],
        textStyle: { color: "#94a3b8", fontSize: 11 },
        top: 4,
      },
      xAxis: {
        type: "category",
        data: times,
        axisLine: { lineStyle: { color: "rgba(255,255,255,0.15)" } },
        axisLabel: { color: "#64748b", fontSize: 10 },
      },
      yAxis: [
        {
          type: "value",
          name: "MB/s",
          nameTextStyle: { color: "#22c55e", fontSize: 11 },
          axisLine: { lineStyle: { color: "rgba(255,255,255,0.15)" } },
          splitLine: { lineStyle: { color: "rgba(255,255,255,0.05)" } },
          axisLabel: { color: "#94a3b8", fontSize: 10 },
        },
        {
          type: "value",
          name: "ms",
          nameTextStyle: { color: "#f59e0b", fontSize: 11 },
          position: "right",
          axisLine: { lineStyle: { color: "rgba(255,255,255,0.15)" } },
          splitLine: { show: false },
          axisLabel: { color: "#f59e0b", fontSize: 10 },
        },
      ],
      series: [
        {
          name: "Sequential Write",
          type: "line",
          data: seqData,
          smooth: true,
          connectNulls: true,
          lineStyle: { color: "#22c55e", width: 2.5 },
          areaStyle: {
            color: new echarts.graphic.LinearGradient(0, 0, 0, 1, [
              { offset: 0, color: "rgba(34, 197, 94, 0.25)" },
              { offset: 1, color: "rgba(34, 197, 94, 0.0)" },
            ]),
          },
          markLine: {
            silent: true,
            symbol: "none",
            data: [
              { yAxis: 90, lineStyle: { color: "#a855f7", type: "dashed", width: 1 }, label: { formatter: "V90 (8K)", position: "insideEndTop", color: "#c084fc", fontSize: 9 } },
              { yAxis: 60, lineStyle: { color: "#3b82f6", type: "dashed", width: 1 }, label: { formatter: "V60 (6K)", position: "insideEndTop", color: "#60a5fa", fontSize: 9 } },
              { yAxis: 30, lineStyle: { color: "#10b981", type: "dashed", width: 1 }, label: { formatter: "V30 (4K)", position: "insideEndTop", color: "#34d399", fontSize: 9 } },
              { yAxis: 10, lineStyle: { color: "#eab308", type: "dashed", width: 1 }, label: { formatter: "Class 10", position: "insideEndTop", color: "#facc15", fontSize: 9 } },
            ],
          },
        },
        {
          name: "Random Write",
          type: "line",
          data: randomData,
          connectNulls: true,
          lineStyle: { color: "#38bdf8", width: 2 },
          itemStyle: { color: "#38bdf8" },
          showSymbol: true,
          symbolSize: 4,
        },
        {
          name: "Latency Spike",
          type: "line",
          yAxisIndex: 1,
          data: latencyData,
          lineStyle: { color: "#f59e0b", width: 1.5, type: "dotted" },
          itemStyle: { color: "#f59e0b" },
          symbol: "none",
        },
      ],
    });
  }

  function updateChunkChart() {
    if (!chunkChartEl) return;
    if (!chunkChart) {
      chunkChart = echarts.init(chunkChartEl, "dark", { renderer: "canvas" });
    }

    const tierStats = WORKLOAD_TIERS.map((tier) => ({
      tier,
      stats: getCalculatedTierStats(tier.id),
    }));

    const avgSpeeds = tierStats.map((t) => t.stats.avg);
    const peakSpeeds = tierStats.map((t) => t.stats.peak);

    // Maximum observed speed among both average and peak
    const maxVal = Math.max(...avgSpeeds, ...peakSpeeds, 10);
    // Dynamic clean Y-axis max: at least 100 MB/s for standard SD scale, or 1.25x max observed
    const yAxisMax = Math.max(100, Math.ceil((maxVal * 1.25) / 10) * 10);

    chunkChart.setOption({
      backgroundColor: "transparent",
      animation: true,
      grid: { left: 70, right: 35, top: 48, bottom: 48 },
      legend: {
        data: ["Sustained Average (MB/s)", "Peak Burst (MB/s)"],
        top: 8,
        textStyle: { color: "#94a3b8", fontSize: 11 },
        itemGap: 24,
      },
      tooltip: {
        trigger: "axis",
        backgroundColor: "rgba(15, 23, 42, 0.94)",
        borderColor: "rgba(99, 102, 241, 0.35)",
        borderWidth: 1,
        padding: [10, 14],
        textStyle: { color: "#f8fafc", fontSize: 12 },
        formatter: (params: any) => {
          if (!Array.isArray(params) || params.length === 0) return "";
          const idx = params[0].dataIndex;
          const t = WORKLOAD_TIERS[idx];
          const s = tierStats[idx].stats;

          let html = `<div style="font-weight:700;margin-bottom:6px;font-size:13px;color:#fff;">${t.icon} ${t.shortLabel} — ${t.useCase}</div>`;
          if (s.count === 0) {
            html += `<div style="color:#94a3b8;font-size:11px;">Awaiting test stage data...</div>`;
            return html;
          }
          html += `<div style="display:flex;justify-content:space-between;gap:18px;margin-bottom:3px;">
            <span style="color:#94a3b8;">Sustained Average:</span>
            <strong style="color:#34d399;">${s.avg.toFixed(1)} MB/s</strong>
          </div>`;
          html += `<div style="display:flex;justify-content:space-between;gap:18px;margin-bottom:3px;">
            <span style="color:#94a3b8;">Peak Sustained Burst:</span>
            <strong style="color:#38bdf8;">${s.peak.toFixed(1)} MB/s</strong>
          </div>`;
          if (t.category === "random") {
            html += `<div style="display:flex;justify-content:space-between;gap:18px;margin-bottom:3px;">
              <span style="color:#94a3b8;">Controller Agility:</span>
              <strong style="color:#f59e0b;">${s.iops.toLocaleString()} IOPS</strong>
            </div>`;
          }
          html += `<div style="display:flex;justify-content:space-between;gap:18px;margin-bottom:6px;">
            <span style="color:#94a3b8;">Average Latency:</span>
            <strong style="color:#cbd5e1;">${s.avgLatency.toFixed(1)} ms</strong>
          </div>`;
          const meetsTarget = s.avg >= t.targetMinMbS;
          html += `<div style="margin-top:6px;padding-top:6px;border-top:1px solid rgba(255,255,255,0.1);font-size:11px;color:${meetsTarget ? "#34d399" : "#f59e0b"};">
            ${meetsTarget ? "✓ Certified: " + t.targetBadge : "⚠️ Caution: Below optimal threshold for " + t.useCase}
          </div>`;
          return html;
        },
      },
      xAxis: {
        type: "category",
        data: WORKLOAD_TIERS.map((t) => t.axisLabel),
        axisLabel: {
          color: "#94a3b8",
          fontSize: 11,
          interval: 0,
          lineHeight: 15,
        },
        axisLine: { lineStyle: { color: "rgba(255,255,255,0.12)" } },
        axisTick: { alignWithLabel: true },
      },
      yAxis: {
        type: "value",
        name: "Throughput (MB/s)",
        nameTextStyle: { color: "#64748b", fontSize: 10, padding: [0, 0, 4, 0] },
        splitLine: { lineStyle: { color: "rgba(255,255,255,0.05)" } },
        axisLabel: {
          color: "#94a3b8",
          fontSize: 10,
          formatter: "{value} MB/s",
        },
        max: yAxisMax,
      },
      series: [
        {
          name: "Sustained Average (MB/s)",
          type: "bar",
          data: avgSpeeds,
          barWidth: 26,
          itemStyle: {
            color: new echarts.graphic.LinearGradient(0, 0, 0, 1, [
              { offset: 0, color: "#10b981" },
              { offset: 1, color: "#047857" },
            ]),
            borderRadius: [4, 4, 0, 0],
          },
          markLine: {
            symbol: "none",
            silent: true,
            data: [
              {
                yAxis: 90,
                name: "V90 (8K Video)",
                lineStyle: { color: "rgba(192, 132, 252, 0.55)", type: "dashed", width: 1 },
                label: { formatter: "V90 (90 MB/s)", position: "insideEndTop", color: "#c084fc", fontSize: 9 },
              },
              {
                yAxis: 60,
                name: "V60 (6K Video)",
                lineStyle: { color: "rgba(96, 165, 250, 0.55)", type: "dashed", width: 1 },
                label: { formatter: "V60 (60 MB/s)", position: "insideEndTop", color: "#60a5fa", fontSize: 9 },
              },
              {
                yAxis: 30,
                name: "V30 (4K Video)",
                lineStyle: { color: "rgba(34, 197, 94, 0.55)", type: "dashed", width: 1 },
                label: { formatter: "V30 (30 MB/s)", position: "insideEndTop", color: "#22c55e", fontSize: 9 },
              },
              {
                yAxis: 10,
                name: "Class 10 (1080p)",
                lineStyle: { color: "rgba(245, 158, 11, 0.55)", type: "dashed", width: 1 },
                label: { formatter: "C10 (10 MB/s)", position: "insideEndTop", color: "#f59e0b", fontSize: 9 },
              },
            ],
          },
        },
        {
          name: "Peak Burst (MB/s)",
          type: "bar",
          data: peakSpeeds,
          barWidth: 26,
          itemStyle: {
            color: new echarts.graphic.LinearGradient(0, 0, 0, 1, [
              { offset: 0, color: "#38bdf8" },
              { offset: 1, color: "#0284c7" },
            ]),
            borderRadius: [4, 4, 0, 0],
          },
        },
      ],
    });
  }

  // Pre-flight certification evaluation
  const certificationBadge = $derived(() => {
    if (summary) return summary.certification_badge;
    if (!currentSample) return "Awaiting Test Launch";
    if (currentSample.corrupt_bytes > 0) return "FAILED: Data Corruption Detected";
    if (currentSample.buffer_dropouts_count > 5) return "Caution: Severe Buffer Stalls";
    if (currentSample.avg_mb_s >= 90.0) return "Certified: 8K Cinema Ready (V90)";
    if (currentSample.avg_mb_s >= 60.0) return "Certified: 6K Video Ready (V60)";
    if (currentSample.avg_mb_s >= 30.0) return "Certified: 4K Video Safe (V30)";
    if (currentSample.avg_mb_s >= 10.0) return "Class 10 Certified (1080p Video Safe)";
    return "Basic Storage Only (< 10 MB/s)";
  });

  const badgeColor = $derived(() => {
    const b = certificationBadge();
    if (b.includes("FAILED")) return "#ef4444";
    if (b.includes("Caution")) return "#f59e0b";
    if (b.includes("8K") || b.includes("6K")) return "#a855f7";
    if (b.includes("4K")) return "#22c55e";
    if (b.includes("Class 10")) return "#38bdf8";
    return "#94a3b8";
  });
</script>

<div class="stress-container">
  <!-- Header Card -->
  <div class="stress-header-card">
    <div class="header-main-col">
      <div class="header-tag-row">
        <span class="pulse-fire-badge">
          <Icon name="flame" size={12} />
          <span>Continuous Endurance Lab</span>
        </span>
        <span class="direct-io-tag"><code>F_NOCACHE</code> Direct Silicon I/O</span>
        {#if isRunning}
          <span class="live-running-tag">
            <span class="pulse-dot"></span> LIVE TEST ACTIVE ({currentSample ? currentSample.elapsed_secs.toFixed(0) : 0}s)
          </span>
        {/if}
      </div>
      <h2>Continuous Speed &amp; Mission-Readiness Torture Test</h2>
      <p class="header-desc">
        Rigorously stress-tests SD cards, microSDs, USB flash drives, and external SSDs under prolonged multi-size write workloads (4 KB random to 64 MB video stream). Maps real-time throughput over time and verifies bit-exact data integrity, buffer stall dropouts, and thermal throttling before relying on them for <strong>sensitive, no-fail video shoots, embedded OS boots, or mission-critical backups</strong>.
      </p>
    </div>

    <!-- Start / Stop Control Block -->
    <div class="header-action-col">
      {#if !isRunning}
        <button type="button" class="btn-start-stress" onclick={startTest} disabled={!volume || starting}>
          {#if starting}
            <span class="spinner-sm"></span>
            <span>Initializing Direct I/O…</span>
          {:else}
            <Icon name="bolt" size={15} />
            <span>Start Continuous Stress Test</span>
          {/if}
        </button>
      {:else}
        <button type="button" class="btn-stop-stress" onclick={stopTest} disabled={stopping}>
          {#if stopping}
            <span class="spinner-sm"></span>
            <span>Halting Test…</span>
          {:else}
            <Icon name="close" size={15} />
            <span>Stop Stress Test</span>
          {/if}
        </button>
      {/if}
      <span class="target-vol-hint">
        Target: <strong>{volume?.name ?? "No volume"}</strong> ({volume?.mount_point ?? "—"})
      </span>
    </div>
  </div>

  {#if errorMessage}
    <div class="error-banner" role="alert">
      <span class="err-msg-wrap">
        <Icon name="warning" size={14} />
        <span>{errorMessage}</span>
      </span>
      <button type="button" onclick={() => (errorMessage = null)} class="err-close" aria-label="Dismiss error">
        <Icon name="close" size={14} />
      </button>
    </div>
  {/if}

  <!-- Test Configuration Options Bar -->
  <div class="config-bar card">
    <div class="config-item">
      <label for="workload-select" class="config-label">Workload Profile</label>
      <select id="workload-select" bind:value={workloadMode} disabled={isRunning} class="custom-select">
        <option value="comprehensive">Comprehensive Soak (4KB Random → 64MB Cinema Stream)</option>
        <option value="video_stream">Cinema Video Stream (1MB RAW, 16MB 4K, 64MB 8K Stream)</option>
        <option value="iops_torture">Application IOPS & FTL Wear (4KB, 16KB, 64KB Random Writes)</option>
        <option value="counterfeit_verify">Counterfeit Trap & Integrity (Fill & Readback Checksum)</option>
      </select>
    </div>

    <div class="config-item">
      <label for="duration-select" class="config-label">Test Duration</label>
      <select id="duration-select" bind:value={durationSeconds} disabled={isRunning} class="custom-select">
        <option value={0}>Continuous Loop (Runs until manually stopped)</option>
        <option value={60}>1-Minute Quick Burn (60s)</option>
        <option value={300}>5-Minute Standard Soak (300s)</option>
        <option value={1800}>30-Minute Endurance Torture (1800s)</option>
      </select>
    </div>

    <div class="config-item checkbox-item">
      <label class="checkbox-label" title="Continuously writes deterministic cryptographic patterns and reads back to catch fake-capacity wrap-around or silent bit rot">
        <input type="checkbox" bind:checked={verifyIntegrity} disabled={isRunning} />
        <span>Verify Bit-Exact Integrity (H2testw / F3 Style)</span>
      </label>
    </div>
  </div>

  <!-- Pre-Flight Mission Readiness HUD / Cockpit -->
  <div class="hud-grid">
    <!-- Big Readiness Rating Card -->
    <div class="hud-card flight-status-card" style="border-left: 4px solid {badgeColor()};">
      <div class="hud-card-header">
        <span class="hud-card-title">Pre-Flight Mission Readiness</span>
        <span class="status-badge" style="background: {badgeColor()}22; color: {badgeColor()}; border-color: {badgeColor()}44;">
          {certificationBadge()}
        </span>
      </div>
      <p class="flight-rec">
        {summary?.recommendation ?? (currentSample ? "Actively stress testing physical flash NAND cells..." : "Ready to launch pre-flight stress test on this volume.")}
      </p>
      {#if isRunning && currentSample}
        <div class="active-phase-bar">
          <span class="phase-label">Current Phase:</span>
          <span class="phase-name">{currentSample.phase}</span>
          <span class="phase-round">Round #{currentSample.round_number}</span>
        </div>
      {/if}
    </div>

    <!-- Live Telemetry KPI Metrics -->
    <div class="hud-card metric-hud-card">
      <div class="hud-subhead">Sustained Write Speed</div>
      <div class="hud-value text-green">
        {currentSample ? `${currentSample.instant_mb_s.toFixed(1)} MB/s` : summary ? `${summary.sustained_seq_write_mb_s.toFixed(1)} MB/s` : "—"}
      </div>
      <div class="hud-meta">
        Peak: <strong>{currentSample ? `${currentSample.max_mb_s.toFixed(1)} MB/s` : summary ? `${summary.peak_seq_write_mb_s.toFixed(1)} MB/s` : "—"}</strong> · 
        Min: <strong>{currentSample && currentSample.min_mb_s < 9999 ? `${currentSample.min_mb_s.toFixed(1)} MB/s` : summary ? `${summary.min_instant_write_mb_s.toFixed(1)} MB/s` : "—"}</strong>
      </div>
    </div>

    <div class="hud-card metric-hud-card">
      <div class="hud-subhead">Buffer Stall & Dropouts</div>
      <div class="hud-value" style="color: {(currentSample?.buffer_dropouts_count ?? summary?.buffer_dropouts ?? 0) > 0 ? '#f59e0b' : '#22c55e'};">
        {currentSample?.buffer_dropouts_count ?? summary?.buffer_dropouts ?? 0}
        <span style="font-size: 13px; font-weight: 500; color: #94a3b8;">Dropouts</span>
      </div>
      <div class="hud-meta">
        Worst Latency: <strong>{currentSample ? `${currentSample.max_latency_ms.toFixed(1)} ms` : summary ? `${summary.max_latency_ms.toFixed(1)} ms` : "—"}</strong>
      </div>
    </div>

    <div class="hud-card metric-hud-card">
      <div class="hud-subhead">Data Integrity & Bit Check</div>
      <div class="hud-value" style="color: {(currentSample?.corrupt_bytes ?? summary?.corrupt_bytes ?? 0) > 0 ? '#ef4444' : '#38bdf8'};">
        {(currentSample?.corrupt_bytes ?? summary?.corrupt_bytes ?? 0) > 0 ? "CORRUPT!" : "100% Bit-Exact"}
      </div>
      <div class="hud-meta">
        Verified: <strong>{formatBytes(currentSample?.total_bytes_verified ?? summary?.total_bytes_verified ?? 0)}</strong> · 
        Errors: <strong>{currentSample?.corrupt_bytes ?? summary?.corrupt_bytes ?? 0} B</strong>
      </div>
    </div>

    <div class="hud-card metric-hud-card">
      <div class="hud-subhead">Endurance Volume & Time</div>
      <div class="hud-value text-purple">
        {formatBytes(currentSample?.total_bytes_written ?? summary?.total_bytes_written ?? 0)}
      </div>
      <div class="hud-meta">
        Elapsed: <strong>{currentSample ? `${currentSample.elapsed_secs.toFixed(0)}s` : summary ? `${summary.total_duration_secs.toFixed(0)}s` : "0s"}</strong>
      </div>
    </div>
  </div>

  <!-- Interactive Visual Charts Section -->
  <div class="card charts-card">
    <div class="chart-header-row">
      <div class="chart-tab-group">
        <button
          type="button"
          class="chart-tab-btn"
          class:active={activeTab === "timeseries"}
          onclick={() => { activeTab = "timeseries"; setTimeout(updateTimeChart, 50); }}
        >
          <Icon name="insights" size={13} />
          <span>Real-Time Speed Mapping Over Time</span>
        </button>
        <button
          type="button"
          class="chart-tab-btn"
          class:active={activeTab === "chunks"}
          onclick={() => { activeTab = "chunks"; setTimeout(updateChunkChart, 50); }}
        >
          <Icon name="sliders" size={13} />
          <span>Block Size Scaling (4KB → 64MB)</span>
        </button>
        <button
          type="button"
          class="chart-tab-btn"
          class:active={activeTab === "logs"}
          onclick={() => { activeTab = "logs"; }}
        >
          <Icon name="clock" size={13} />
          <span>Live Stress Ticker ({samples.length})</span>
        </button>
      </div>

      {#if isRunning}
        <span class="active-points-badge">
          {samples.length} telemetry ticks recorded
        </span>
      {/if}
    </div>

    <!-- Tab 1: Time Series Multi-line Chart -->
    <div class="chart-view-panel" style="display: {activeTab === 'timeseries' ? 'block' : 'none'};">
      <div bind:this={timeChartEl} class="echarts-box"></div>
      <div class="chart-legend-notes">
        <span><strong style="color: #22c55e;">Green Line:</strong> Sequential Write Speed (MB/s)</span>
        <span><strong style="color: #38bdf8;">Cyan Line:</strong> Random Write Speed (MB/s)</span>
        <span><strong style="color: #f59e0b;">Amber Dots:</strong> Write Completion Latency (ms)</span>
        <span><strong style="color: #c084fc;">Dashed Marks:</strong> Official SD Association Video Classes (V90, V60, V30, C10)</span>
      </div>
    </div>

    <!-- Tab 2: Block Size Scaling & Silicon Throughput -->
    <div class="chart-view-panel" style="display: {activeTab === 'chunks' ? 'block' : 'none'};">
      <!-- 5 Workload Tier Performance Cards -->
      <div class="scaling-cards-grid">
        {#each WORKLOAD_TIERS as tier}
          {@const stats = getCalculatedTierStats(tier.id)}
          <div
            class="tier-card"
            class:tested={stats.count > 0}
            class:active-stage={currentSample && getTierIdForSample(currentSample) === tier.id}
          >
            <div class="tier-card-header">
              <span class="tier-icon">{tier.icon}</span>
              <div class="tier-title-group">
                <span class="tier-name">{tier.shortLabel}</span>
                <span class="tier-target-badge">{tier.targetBadge}</span>
              </div>
            </div>

            <div class="tier-metrics-row">
              <div class="tier-metric-item">
                <span class="tier-metric-label">Sustained Avg</span>
                <span class="tier-metric-val speed-val">
                  {#if stats.count > 0}
                    {stats.avg.toFixed(1)} <span class="unit">MB/s</span>
                  {:else}
                    <span class="pending-txt">Pending…</span>
                  {/if}
                </span>
              </div>
              <div class="tier-metric-item">
                <span class="tier-metric-label">{tier.category === "random" ? "IOPS Agility" : "Peak Burst"}</span>
                <span class="tier-metric-val peak-val">
                  {#if stats.count > 0}
                    {#if tier.category === "random"}
                      {stats.iops.toLocaleString()} <span class="unit">IOPS</span>
                    {:else}
                      {stats.peak.toFixed(1)} <span class="unit">MB/s</span>
                    {/if}
                  {:else}
                    <span class="pending-txt">—</span>
                  {/if}
                </span>
              </div>
            </div>

            <div class="tier-card-footer">
              <span
                class="tier-suitability-tag"
                class:pass={stats.count > 0 && stats.avg >= tier.targetMinMbS}
                class:fail={stats.count > 0 && stats.avg < tier.targetMinMbS}
                class:idle={stats.count === 0}
              >
                {#if stats.count === 0}
                  ⏳ Queued in soak test
                {:else if stats.avg >= tier.targetMinMbS}
                  ✓ {tier.useCase}
                {:else}
                  ⚠️ Below {tier.targetBadge}
                {/if}
              </span>
            </div>
          </div>
        {/each}
      </div>

      <!-- Main Comparative Scaling Chart -->
      <div class="scaling-chart-box">
        <div class="scaling-chart-titlebar">
          <div class="titlebar-left">
            <span class="scaling-title">Physical NAND Silicon Throughput Curve</span>
            <span class="scaling-subtitle">Compares sustained write speed vs. peak burst across 4 KB to 64 MB blocks with SD Association rating lines</span>
          </div>
        </div>
        <div bind:this={chunkChartEl} class="echarts-box-scaling"></div>
      </div>

      <!-- Flash Controller Architecture & FTL Explainer -->
      <div class="ftl-explainer-grid">
        <div class="ftl-card">
          <div class="ftl-icon">🔬</div>
          <div class="ftl-body">
            <h4>Why 4 KB Random Writes Are Slower</h4>
            <p>
              Flash memory NAND dies have physical page sizes of 16 KB and erase block sizes of 4 MB to 8 MB. Writing a tiny 4 KB block forces the onboard ARM Flash Translation Layer (FTL) controller into an intensive <strong>Read-Modify-Write (RMW)</strong> cycle, causing write amplification and lowering MB/s while stressing IOPS.
            </p>
          </div>
        </div>

        <div class="ftl-card">
          <div class="ftl-icon">🚀</div>
          <div class="ftl-body">
            <h4>Why 64 MB Sequential Writes Are Faster</h4>
            <p>
              Large 16 MB–64 MB buffers allow the controller to stream data directly across multiple parallel NAND dies and planes simultaneously without metadata recalculation. This tests the card's maximum continuous sustained bandwidth for <strong>4K/8K cinema video recording</strong>.
            </p>
          </div>
        </div>

        <div class="ftl-card">
          <div class="ftl-icon">🛡️</div>
          <div class="ftl-body">
            <h4>How to Read Your Drive's Scaling Curve</h4>
            <p>
              A healthy flash controller shows a smooth, monotonic upward curve from 4 KB to 64 MB. If speed collapses or flatlines during large 64 MB writes, the card suffers from <strong>thermal throttling, SLC cache exhaustion, or controller stall</strong>.
            </p>
          </div>
        </div>
      </div>
    </div>

    <!-- Tab 3: Live Event Log -->
    <div class="chart-view-panel" style="display: {activeTab === 'logs' ? 'block' : 'none'};">
      <div class="logs-scroll-area">
        {#if samples.length === 0}
          <div class="empty-logs-hint">No stress test telemetry recorded yet. Click "Start Continuous Stress Test" above.</div>
        {:else}
          {#each samples.slice().reverse().slice(0, 50) as s}
            <div class="log-entry-row">
              <span class="log-time">{s.elapsed_secs.toFixed(1)}s</span>
              <span class="log-phase" class:seq={s.phase.includes("Sequential")} class:rnd={s.phase.includes("Random")}>
                {s.phase}
              </span>
              <span class="log-size">{formatBytes(s.chunk_size_bytes)}</span>
              <span class="log-speed">{s.instant_mb_s.toFixed(1)} MB/s</span>
              <span class="log-lat">{s.latency_ms.toFixed(2)} ms</span>
              {#if s.latency_ms > 300}
                <span class="log-warn-tag">BUFFER STALL</span>
              {/if}
            </div>
          {/each}
        {/if}
      </div>
    </div>
  </div>

  <!-- Summary Card (When Test is Complete) -->
  {#if summary}
    <div class="card final-summary-card">
      <div class="summary-badge-header">
        <span class="badge-icon">🏁</span>
        <div>
          <h3>Mission Readiness Stress Test Final Report</h3>
          <p class="summary-sub">Tested on {summary.mount_point} for {summary.total_duration_secs.toFixed(1)} seconds</p>
        </div>
      </div>

      <div class="summary-grid">
        <div class="summary-stat-cell">
          <span class="k">Sustained Video Write</span>
          <span class="v text-green">{summary.sustained_seq_write_mb_s.toFixed(1)} MB/s</span>
          <span class="sub">Guaranteed cinema streaming speed</span>
        </div>

        <div class="summary-stat-cell">
          <span class="k">Peak Random IOPS</span>
          <span class="v text-cyan">{summary.peak_random_iops.toFixed(0)} IOPS</span>
          <span class="sub">4K random write throughput</span>
        </div>

        <div class="summary-stat-cell">
          <span class="k">p99 Latency / Max Spike</span>
          <span class="v" style="color: {summary.max_latency_ms > 300 ? '#f59e0b' : '#22c55e'};">
            {summary.p99_latency_ms.toFixed(1)} ms / {summary.max_latency_ms.toFixed(1)} ms
          </span>
          <span class="sub">{summary.buffer_dropouts} buffer stall dropouts detected</span>
        </div>

        <div class="summary-stat-cell">
          <span class="k">Thermal Throttling Drift</span>
          <span class="v" style="color: {summary.thermal_throttling_detected ? '#ef4444' : '#22c55e'};">
            {summary.speed_degradation_pct > 0 ? `-${summary.speed_degradation_pct.toFixed(1)}%` : "0% (Stable)"}
          </span>
          <span class="sub">{summary.thermal_throttling_detected ? "Significant thermal degradation" : "Controller maintained steady clock"}</span>
        </div>

        <div class="summary-stat-cell">
          <span class="k">Bit-Exact Verification</span>
          <span class="v" style="color: {summary.corruption_detected ? '#ef4444' : '#38bdf8'};">
            {summary.corruption_detected ? `${summary.corrupt_bytes} B Corrupt!` : "100% Passed"}
          </span>
          <span class="sub">{formatBytes(summary.total_bytes_verified)} verified with zero mismatches</span>
        </div>

        <div class="summary-stat-cell">
          <span class="k">Total Volume Written</span>
          <span class="v text-purple">{formatBytes(summary.total_bytes_written)}</span>
          <span class="sub">Direct silicon NAND writes</span>
        </div>
      </div>
    </div>
  {/if}
</div>

<style>
  .stress-container {
    display: flex;
    flex-direction: column;
    gap: 16px;
    margin-top: 16px;
  }

  .stress-header-card {
    background: rgba(18, 22, 34, 0.88);
    border: 1px solid rgba(99, 102, 241, 0.35);
    border-radius: 14px;
    padding: 20px 24px;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 24px;
    box-shadow: 0 10px 32px rgba(0, 0, 0, 0.45);
    backdrop-filter: blur(16px);
    -webkit-backdrop-filter: blur(16px);
  }

  .header-main-col {
    flex: 1;
  }

  .header-tag-row {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 8px;
    flex-wrap: wrap;
  }

  .pulse-fire-badge {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 10px;
    font-weight: 800;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    padding: 3px 8px;
    border-radius: 4px;
    background: rgba(239, 68, 68, 0.18);
    color: #fca5a5;
    border: 1px solid rgba(239, 68, 68, 0.35);
  }

  .direct-io-tag {
    font-size: 10px;
    font-weight: 700;
    padding: 2px 7px;
    border-radius: 4px;
    background: rgba(56, 189, 248, 0.15);
    color: #38bdf8;
    border: 1px solid rgba(56, 189, 248, 0.3);
  }

  .live-running-tag {
    font-size: 10px;
    font-weight: 800;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 2px 8px;
    border-radius: 4px;
    background: rgba(34, 197, 94, 0.2);
    color: #4ade80;
    border: 1px solid rgba(34, 197, 94, 0.4);
    animation: pulseGlow 1.5s infinite;
  }

  .pulse-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: #22c55e;
    box-shadow: 0 0 8px #22c55e;
  }

  @keyframes pulseGlow {
    0%, 100% { opacity: 1; }
    50% { opacity: 0.6; }
  }

  .stress-header-card h2 {
    margin: 0 0 6px;
    font-size: 18px;
    font-weight: 700;
    color: #fff;
    letter-spacing: -0.01em;
  }

  .header-desc {
    margin: 0;
    font-size: 12px;
    line-height: 1.5;
    color: #94a3b8;
    max-width: 720px;
  }

  .header-action-col {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 8px;
    flex-shrink: 0;
  }

  .btn-start-stress {
    background: linear-gradient(135deg, #10b981 0%, #059669 100%);
    color: #fff;
    font-weight: 700;
    font-size: 13px;
    padding: 10px 18px;
    border-radius: 8px;
    border: none;
    cursor: pointer;
    box-shadow: 0 4px 14px rgba(16, 185, 129, 0.35);
    transition: all 0.15s ease;
    display: flex;
    align-items: center;
    gap: 8px;
    white-space: nowrap;
  }

  .btn-start-stress:hover:not(:disabled) {
    background: linear-gradient(135deg, #34d399 0%, #059669 100%);
    transform: translateY(-1px);
    box-shadow: 0 6px 20px rgba(16, 185, 129, 0.5);
  }

  .btn-stop-stress {
    background: linear-gradient(135deg, #ef4444 0%, #b91c1c 100%);
    color: #fff;
    font-weight: 700;
    font-size: 13px;
    padding: 10px 18px;
    border-radius: 8px;
    border: none;
    cursor: pointer;
    box-shadow: 0 4px 14px rgba(239, 68, 68, 0.35);
    transition: all 0.15s ease;
    display: flex;
    align-items: center;
    gap: 8px;
    white-space: nowrap;
  }

  .btn-stop-stress:hover:not(:disabled) {
    background: linear-gradient(135deg, #f87171 0%, #b91c1c 100%);
    transform: translateY(-1px);
  }

  .target-vol-hint {
    font-size: 11px;
    color: #94a3b8;
  }

  .config-bar {
    display: flex;
    align-items: center;
    gap: 18px;
    padding: 14px 18px;
    flex-wrap: wrap;
    background: rgba(18, 22, 34, 0.6);
  }

  .config-item {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .checkbox-item {
    flex-direction: row;
    align-items: center;
    margin-left: auto;
  }

  .config-label {
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    color: #94a3b8;
    letter-spacing: 0.04em;
  }

  .custom-select {
    background: rgba(30, 36, 54, 0.9);
    border: 1px solid rgba(255, 255, 255, 0.15);
    color: #e2e8f0;
    font-size: 12px;
    padding: 6px 10px;
    border-radius: 6px;
    outline: none;
  }

  .checkbox-label {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: #cbd5e1;
    cursor: pointer;
  }

  /* HUD Cockpit */
  .hud-grid {
    display: grid;
    grid-template-columns: 2fr 1fr 1fr 1fr 1fr;
    gap: 12px;
  }

  @media (max-width: 1024px) {
    .hud-grid {
      grid-template-columns: 1fr 1fr;
    }
    .flight-status-card {
      grid-column: span 2;
    }
  }

  .hud-card {
    background: rgba(24, 28, 44, 0.7);
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 10px;
    padding: 14px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
  }

  .hud-card-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
  }

  .hud-card-title {
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: #94a3b8;
  }

  .status-badge {
    font-size: 10px;
    font-weight: 800;
    padding: 2px 8px;
    border-radius: 4px;
    border: 1px solid;
    white-space: nowrap;
  }

  .flight-rec {
    margin: 8px 0 0;
    font-size: 12px;
    line-height: 1.4;
    color: #cbd5e1;
  }

  .active-phase-bar {
    margin-top: 8px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11px;
    background: rgba(255, 255, 255, 0.05);
    padding: 4px 8px;
    border-radius: 6px;
  }

  .phase-label {
    color: #94a3b8;
  }

  .phase-name {
    font-weight: 600;
    color: #38bdf8;
  }

  .phase-round {
    margin-left: auto;
    color: #a855f7;
    font-weight: 700;
  }

  .hud-subhead {
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    color: #94a3b8;
    margin-bottom: 4px;
  }

  .hud-value {
    font-size: 20px;
    font-weight: 800;
    letter-spacing: -0.02em;
    margin: 4px 0;
  }

  .hud-meta {
    font-size: 11px;
    color: #64748b;
  }

  .hud-meta strong {
    color: #cbd5e1;
  }

  .text-green { color: #22c55e; }
  .text-purple { color: #c084fc; }
  .text-cyan { color: #38bdf8; }

  /* Charts Card */
  .charts-card {
    padding: 16px;
  }

  .chart-header-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 12px;
  }

  .chart-tab-group {
    display: flex;
    gap: 6px;
  }

  .chart-tab-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid rgba(255, 255, 255, 0.1);
    color: #94a3b8;
    font-size: 11px;
    font-weight: 600;
    padding: 6px 12px;
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .chart-tab-btn.active {
    background: rgba(99, 102, 241, 0.2);
    border-color: rgba(99, 102, 241, 0.4);
    color: #fff;
  }

  .active-points-badge {
    font-size: 11px;
    color: #64748b;
  }

  .echarts-box {
    width: 100%;
    height: 310px;
  }

  /* Silicon Scaling Dashboard Styles */
  .scaling-cards-grid {
    display: grid;
    grid-template-columns: repeat(5, 1fr);
    gap: 10px;
    margin-bottom: 14px;
  }

  @media (max-width: 1100px) {
    .scaling-cards-grid {
      grid-template-columns: repeat(3, 1fr);
    }
  }

  .tier-card {
    background: rgba(15, 23, 42, 0.7);
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 8px;
    padding: 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    transition: all 0.2s ease;
  }

  .tier-card.active-stage {
    border-color: rgba(99, 102, 241, 0.6);
    background: rgba(99, 102, 241, 0.1);
    box-shadow: 0 0 16px rgba(99, 102, 241, 0.2);
  }

  .tier-card.tested {
    border-color: rgba(255, 255, 255, 0.12);
  }

  .tier-card-header {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .tier-icon {
    font-size: 16px;
    line-height: 1;
  }

  .tier-title-group {
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .tier-name {
    font-size: 12px;
    font-weight: 700;
    color: #f1f5f9;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .tier-target-badge {
    font-size: 9px;
    font-weight: 600;
    color: #94a3b8;
  }

  .tier-metrics-row {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
    background: rgba(0, 0, 0, 0.2);
    padding: 6px 8px;
    border-radius: 6px;
    border: 1px solid rgba(255, 255, 255, 0.04);
  }

  .tier-metric-item {
    display: flex;
    flex-direction: column;
  }

  .tier-metric-label {
    font-size: 9px;
    color: #64748b;
    text-transform: uppercase;
    font-weight: 700;
    letter-spacing: 0.02em;
  }

  .tier-metric-val {
    font-size: 13px;
    font-weight: 800;
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  }

  .tier-metric-val.speed-val {
    color: #34d399;
  }

  .tier-metric-val.peak-val {
    color: #38bdf8;
  }

  .tier-metric-val .unit {
    font-size: 9px;
    font-weight: 600;
    color: #64748b;
  }

  .pending-txt {
    font-size: 11px;
    color: #475569;
    font-weight: 500;
  }

  .tier-card-footer {
    margin-top: auto;
  }

  .tier-suitability-tag {
    font-size: 10px;
    font-weight: 600;
    padding: 3px 6px;
    border-radius: 4px;
    display: inline-block;
    width: 100%;
    text-align: center;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .tier-suitability-tag.pass {
    background: rgba(16, 185, 129, 0.15);
    color: #34d399;
    border: 1px solid rgba(16, 185, 129, 0.3);
  }

  .tier-suitability-tag.fail {
    background: rgba(245, 158, 11, 0.15);
    color: #fbbf24;
    border: 1px solid rgba(245, 158, 11, 0.3);
  }

  .tier-suitability-tag.idle {
    background: rgba(255, 255, 255, 0.04);
    color: #64748b;
    border: 1px solid rgba(255, 255, 255, 0.06);
  }

  .scaling-chart-box {
    background: rgba(15, 23, 42, 0.5);
    border: 1px solid rgba(255, 255, 255, 0.06);
    border-radius: 8px;
    padding: 12px 14px 6px;
  }

  .scaling-chart-titlebar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 4px;
  }

  .scaling-title {
    font-size: 12px;
    font-weight: 700;
    color: #e2e8f0;
    display: block;
  }

  .scaling-subtitle {
    font-size: 10px;
    color: #64748b;
    display: block;
  }

  .echarts-box-scaling {
    width: 100%;
    height: 290px;
  }

  .ftl-explainer-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 12px;
    margin-top: 14px;
  }

  @media (max-width: 900px) {
    .ftl-explainer-grid {
      grid-template-columns: 1fr;
    }
  }

  .ftl-card {
    display: flex;
    gap: 12px;
    background: rgba(15, 23, 42, 0.5);
    border: 1px solid rgba(255, 255, 255, 0.05);
    border-radius: 8px;
    padding: 12px 14px;
  }

  .ftl-icon {
    font-size: 20px;
    line-height: 1;
    flex-shrink: 0;
  }

  .ftl-body h4 {
    margin: 0 0 4px;
    font-size: 11px;
    font-weight: 700;
    color: #e2e8f0;
  }

  .ftl-body p {
    margin: 0;
    font-size: 10px;
    line-height: 1.45;
    color: #94a3b8;
  }

  .ftl-body strong {
    color: #f1f5f9;
  }

  .chart-legend-notes {
    display: flex;
    align-items: center;
    gap: 16px;
    margin-top: 8px;
    padding-top: 8px;
    border-top: 1px solid rgba(255, 255, 255, 0.06);
    font-size: 10px;
    color: #94a3b8;
    flex-wrap: wrap;
  }

  .logs-scroll-area {
    height: 290px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    font-size: 11px;
    padding: 4px;
  }

  .empty-logs-hint {
    color: #64748b;
    text-align: center;
    padding: 40px;
  }

  .log-entry-row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 5px 8px;
    background: rgba(255, 255, 255, 0.02);
    border-radius: 4px;
  }

  .log-time { color: #64748b; width: 45px; }
  .log-phase { color: #e2e8f0; width: 230px; font-weight: 600; }
  .log-phase.seq { color: #4ade80; }
  .log-phase.rnd { color: #38bdf8; }
  .log-size { color: #94a3b8; width: 80px; }
  .log-speed { color: #22c55e; font-weight: 700; width: 90px; }
  .log-lat { color: #f59e0b; width: 70px; }
  .log-warn-tag {
    background: rgba(239, 68, 68, 0.2);
    color: #ef4444;
    font-weight: 800;
    font-size: 9px;
    padding: 2px 6px;
    border-radius: 4px;
    border: 1px solid rgba(239, 68, 68, 0.4);
  }

  /* Final Summary Card */
  .final-summary-card {
    background: rgba(18, 22, 34, 0.95);
    border: 1px solid rgba(34, 197, 94, 0.4);
    padding: 20px;
  }

  .summary-badge-header {
    display: flex;
    align-items: center;
    gap: 14px;
    margin-bottom: 16px;
  }

  .badge-icon {
    font-size: 26px;
  }

  .summary-badge-header h3 {
    margin: 0 0 4px;
    font-size: 16px;
    color: #fff;
  }

  .summary-sub {
    margin: 0;
    font-size: 11px;
    color: #94a3b8;
  }

  .summary-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 12px;
  }

  @media (max-width: 900px) {
    .summary-grid {
      grid-template-columns: 1fr;
    }
  }

  .summary-stat-cell {
    background: rgba(255, 255, 255, 0.03);
    border: 1px solid rgba(255, 255, 255, 0.07);
    border-radius: 8px;
    padding: 12px;
    display: flex;
    flex-direction: column;
  }

  .summary-stat-cell .k {
    font-size: 11px;
    font-weight: 600;
    color: #94a3b8;
  }

  .summary-stat-cell .v {
    font-size: 18px;
    font-weight: 800;
    margin: 4px 0 2px;
  }

  .summary-stat-cell .sub {
    font-size: 10px;
    color: #64748b;
  }

  .error-banner {
    display: flex;
    justify-content: space-between;
    align-items: center;
    background: rgba(239, 68, 68, 0.15);
    border: 1px solid rgba(239, 68, 68, 0.4);
    border-radius: 8px;
    padding: 10px 14px;
    color: #fca5a5;
    font-size: 12px;
  }

  .err-msg-wrap {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }

  .err-close {
    background: none;
    border: none;
    color: #fca5a5;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .spinner-sm {
    width: 14px;
    height: 14px;
    border: 2px solid rgba(255, 255, 255, 0.3);
    border-top-color: #fff;
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to { transform: rotate(360deg); }
  }
</style>
