import * as echarts from "../charts";
import { formatBytes, type StressTestSample } from "../types";
import { WORKLOAD_TIERS } from "./presets";
import type { calculateTierStats } from "./helpers";

export function buildTimeOptions(samples: StressTestSample[], readSamples: () => StressTestSample[]): echarts.EChartsOption {
  if (samples.length === 0) {
    return {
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
    };
  }

  const times = samples.map((s) => `${s.elapsed_secs.toFixed(1)}s`);
  const seqData = samples.map((s) => (s.phase.includes("Sequential") ? s.instant_mb_s : null));
  const randomData = samples.map((s) => (s.phase.includes("Random") ? s.instant_mb_s : null));
  const latencyData = samples.map((s) => s.latency_ms);

  return {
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
        const s = readSamples()[idx];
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
  };
}

export function buildChunkOptions(getCalculatedTierStats: (id: string) => ReturnType<typeof calculateTierStats>): echarts.EChartsOption {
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

  return {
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
  };
}
