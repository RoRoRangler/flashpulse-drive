<script lang="ts">
  import { onMount, onDestroy } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import * as echarts from "./charts";
  import type { Volume, DriveHealth, StressTestConfig, StressTestSample, StressTestSummary, StressTestStatus } from "./types";
  import { formatBytes } from "./types";
  import Icon from "./ui/Icon.svelte";
  import { buildTimeOptions, buildChunkOptions } from "./continuous-stress/chartOptions";
  import { WORKLOAD_TIERS } from "./continuous-stress/presets";
  import { pushBounded, parseRunIdFromStartResponse, createInitialTierStats, getTierIdForSample, calculateTierStats, type TierStatsData } from "./continuous-stress/helpers";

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
  function isStaleRunEvent(eventRunId: number | null | undefined): boolean {
    if (eventRunId == null) return false;
    if (retiredRunIds.has(eventRunId)) return true;
    if (activeRunId !== null && eventRunId !== activeRunId) return true;
    return false;
  }

  let tierStatsMap = $state<Record<string, TierStatsData>>(createInitialTierStats());

  function getCalculatedTierStats(tierId: string) {
    return calculateTierStats(tierStatsMap[tierId]);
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

    chart.setOption(buildTimeOptions(samples, () => samples));
  }

  function updateChunkChart() {
    if (!chunkChartEl) return;
    if (!chunkChart) {
      chunkChart = echarts.init(chunkChartEl, "dark", { renderer: "canvas" });
    }

    chunkChart.setOption(buildChunkOptions(getCalculatedTierStats));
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
        {(currentSample?.corrupt_bytes ?? summary?.corrupt_bytes ?? 0) > 0 ? "CORRUPT!" : (currentSample?.total_bytes_verified ?? summary?.total_bytes_verified ?? 0) > 0 ? "Bit-exact" : "Awaiting verification"}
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
          aria-pressed={activeTab === "timeseries"}
          class:active={activeTab === "timeseries"}
          onclick={() => { activeTab = "timeseries"; setTimeout(updateTimeChart, 50); }}
        >
          <Icon name="insights" size={13} />
          <span>Real-Time Speed Mapping Over Time</span>
        </button>
        <button
          type="button"
          class="chart-tab-btn"
          aria-pressed={activeTab === "chunks"}
          class:active={activeTab === "chunks"}
          onclick={() => { activeTab = "chunks"; setTimeout(updateChunkChart, 50); }}
        >
          <Icon name="sliders" size={13} />
          <span>Block Size Scaling (4KB → 64MB)</span>
        </button>
        <button
          type="button"
          class="chart-tab-btn"
          aria-pressed={activeTab === "logs"}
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
            {summary.corruption_detected ? `${summary.corrupt_bytes} B Corrupt!` : summary.total_bytes_verified > 0 ? "100% Passed" : "No bytes verified"}
          </span>
          <span class="sub">{formatBytes(summary.total_bytes_verified)} verified</span>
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

<style lang="postcss">
  @import "./continuous-stress/continuousStress.css";
</style>
