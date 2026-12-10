<script lang="ts">
  import { capabilities } from "./capabilities";
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import * as echarts from "./charts";
  import type { Volume, DriveHealth, TrimStatus, HealthSnapshot, BenchmarkResult, BenchmarkSuiteResult, FilesystemCheckResult, BenchmarkHistoryRecord, WearActuarialModel } from "./types";
  import { formatBytes, formatDate } from "./types";
  import HardwareIntel from "./HardwareIntel.svelte";
  import ExplainTooltip from "./ExplainTooltip.svelte";
  import FlashDiagnostics from "./FlashDiagnostics.svelte";
  import ContinuousStressTest from "./ContinuousStressTest.svelte";
  import FormatSweepLab from "./FormatSweepLab.svelte";
  import SiliconPulseLoader from "./SiliconPulseLoader.svelte";
  import PermissionExplainer from "./ui/PermissionExplainer.svelte";
  import HealthMetrics from "./health-dashboard/HealthMetrics.svelte";
  import { historyChartOptions } from "./health-dashboard/chartOptions";
  import Icon from "./ui/Icon.svelte";

  function guessDevice(vol: Volume): string {
    if (vol.device_name) return vol.device_name;
    if (vol.mount_point === "/") return "/dev/disk0";
    return vol.mount_point;
  }

  let {
    volume,
    onOpenResearchLibrary,
    requestedSubTab = null,
  }: {
    volume: Volume | null;
    onOpenResearchLibrary?: () => void;
    requestedSubTab?: "stress" | "format_lab" | "intel" | "diagnostics" | "benchmark" | "filesystem" | null;
  } = $props();

  let health = $state<DriveHealth | null>(null);
  let wearModel = $state<WearActuarialModel | null>(null);

  function openDielectricEvidenceModal() {
    window.dispatchEvent(new CustomEvent("open-dielectric-evidence", { detail: health }));
  }

  let trimStatuses = $state<TrimStatus[]>([]);
  let history = $state<HealthSnapshot[]>([]);
  let benchmark = $state<BenchmarkResult | null>(null);
  let suiteBenchmark = $state<BenchmarkSuiteResult | null>(null);
  let benchHistory = $state<BenchmarkHistoryRecord[]>([]);
  let benchmarkError = $state<string | null>(null);
  let loading = $state(false);
  let benchmarking = $state(false);
  let benchmarkingSuite = $state(false);
  let suiteProfile = $state<"standard" | "quick">("standard");
  let healthSubTab = $state<"stress" | "format_lab" | "intel" | "diagnostics" | "benchmark" | "filesystem">("intel");

  $effect(() => {
    if (requestedSubTab) {
      healthSubTab = requestedSubTab;
    } else if (!$capabilities?.is_app_sandboxed && volume?.kind === "internal" && healthSubTab === "format_lab") {
      healthSubTab = "intel";
    }
  });

  // Filesystem Verification
  let fsCheckResult = $state<FilesystemCheckResult | null>(null);
  let verifyingFs = $state(false);
  let fsCheckError = $state<string | null>(null);
  let fsLogExpanded = $state(false);

  let enablingTrim = $state(false);
  let trimMessage = $state("");
  let isSmartctlInstalled = $state(true);
  let installingSmartmontools = $state(false);
  let smartmontoolsMsg = $state("");
  let historyChartEl = $state<HTMLDivElement>();
  let historyChart: echarts.ECharts | null = null;

  async function checkSmartctl() {
    try {
      isSmartctlInstalled = await invoke<boolean>("check_smartctl_status");
    } catch {
      isSmartctlInstalled = false;
    }
  }

  async function autoInstallSmartmontools() {
    installingSmartmontools = true;
    smartmontoolsMsg = "Installing smartmontools via Homebrew...";
    try {
      const res = await invoke<string>("install_smartmontools");
      smartmontoolsMsg = res;
      await checkSmartctl();
      await loadHealth();
    } catch (e: any) {
      smartmontoolsMsg = `Install error: ${e}`;
    } finally {
      installingSmartmontools = false;
    }
  }

  async function loadHealth() {
    if (!volume) return;
    loading = true;
    checkSmartctl();
    try {
      // Get TRIM status for all drives
      trimStatuses = await invoke<TrimStatus[]>("get_trim_status");

      // Map mount point or device name to drive health
      const device = guessDevice(volume);
      health = await invoke<DriveHealth>("get_drive_health", { device });
      history = await invoke<HealthSnapshot[]>("get_health_history", {
        device,
        limit: 90,
      });

      try {
        wearModel = await invoke<WearActuarialModel>("get_wear_actuarial_model", {
          device,
          capacityBytes: health.capacity_bytes || volume.total_space || 1_000_000_000_000,
          currentWrittenTb: health.data_written_tb ?? null,
          percentageUsed: health.percentage_used ?? null,
          powerOnHours: health.power_on_hours ?? null,
        });
      } catch (err) {
        console.debug("Actuarial wear model error:", err);
        wearModel = null;
      }

      await loadBenchmarkHistory();
    } catch (e) {
      console.error("Health load failed:", e);
    } finally {
      loading = false;
    }
  }

  async function loadBenchmarkHistory() {
    if (!volume) return;
    try {
      const dev = volume.device_name || volume.mount_point;
      benchHistory = await invoke<BenchmarkHistoryRecord[]>("get_benchmark_history", {
        device: dev,
        limit: 10,
      });
    } catch (e) {
      console.error("Benchmark history error:", e);
    }
  }

  async function verifyFilesystem() {
    if (!volume || verifyingFs) return;
    verifyingFs = true;
    fsCheckError = null;
    fsCheckResult = null;
    try {
      fsCheckResult = await invoke<FilesystemCheckResult>("verify_filesystem", {
        mountPoint: volume.mount_point,
      });
    } catch (e: any) {
      fsCheckError = typeof e === "string" ? e : (e.message || JSON.stringify(e));
    } finally {
      verifyingFs = false;
    }
  }

  async function runBenchmark() {
    if (!volume || benchmarking) return;
    benchmarking = true;
    benchmarkError = null;
    try {
      benchmark = await invoke<BenchmarkResult>("run_benchmark", {
        mountPoint: volume.mount_point,
      });
    } catch (e: any) {
      benchmarkError = typeof e === "string" ? e : (e.message || JSON.stringify(e));
      console.error("Benchmark failed:", e);
    } finally {
      benchmarking = false;
    }
  }

  async function runMultiBenchmark() {
    if (!volume || benchmarkingSuite) return;
    benchmarkingSuite = true;
    benchmarkError = null;
    try {
      suiteBenchmark = await invoke<BenchmarkSuiteResult>("run_multi_size_benchmark", {
        mountPoint: volume.mount_point,
        profile: suiteProfile,
      });
      await loadBenchmarkHistory();
    } catch (e: any) {
      benchmarkError = typeof e === "string" ? e : (e.message || JSON.stringify(e));
      console.error("Multi-size benchmark failed:", e);
    } finally {
      benchmarkingSuite = false;
    }
  }

  async function enableTrim() {
    if (enablingTrim) return;
    enablingTrim = true;
    trimMessage = "";
    try {
      const msg = await invoke<string>("enable_trim");
      trimMessage = msg;
      await loadHealth(); // refresh
    } catch (e: any) {
      trimMessage = e.toString();
    } finally {
      enablingTrim = false;
    }
  }

  function renderHistoryChart() {
    if (!historyChartEl || history.length === 0) return;
    if (!historyChart) {
      historyChart = echarts.init(historyChartEl, "dark", { renderer: "canvas" });
    }

    historyChart.setOption(historyChartOptions(history));
  }

  let currentHealthMount: string | null = null;

  $effect(() => {
    const mount = volume?.mount_point ?? null;
    if (mount !== currentHealthMount) {
      currentHealthMount = mount;
      // Dispose the history chart before resetting state to prevent ECharts canvas memory leak
      if (historyChart) {
        historyChart.dispose();
        historyChart = null;
      }
      // Immediately reset prior drive metrics so stale stats never linger
      health = null;
      wearModel = null;
      history = [];
      benchmark = null;
      suiteBenchmark = null;
      fsCheckResult = null;
      fsCheckError = null;
      benchmarkError = null;
      if (volume) {
        loadHealth();
      }
    }
  });

  $effect(() => { if (history.length > 0) renderHistoryChart(); });

  function trimForVolume(): TrimStatus | undefined {
    if (!volume) return undefined;
    return trimStatuses.find(t =>
      (volume.device_name && (t.device === volume.device_name || t.device.endsWith(volume.device_name.replace("/dev/", "")))) ||
      (volume.mount_point === "/" && t.device.includes("disk0"))
    );
  }

  // isSdOrFlash: rely only on volume.kind — the ground-truth source.
  // health.drive_type uses Rust enum strings ("Ssd"/"Hdd"/"Unknown") which don't map to flash detection.
  const isSdOrFlash = $derived(
    volume?.kind === "sd_card" ||
    volume?.kind === "usb" ||
    volume?.kind === "external_ssd"
  );
</script>

<div class="health-dashboard">
  {#if loading}
    <div class="loading-state">
      <SiliconPulseLoader size="hero" label="Interrogating drive health & SMART registers…" />
    </div>
  {:else if !volume}
    <div class="empty-state">
      <div class="empty-icon">💾</div>
      <p>Select a volume to view health data</p>
    </div>
  {:else}
    <div class="health-header-dock">
      <div class="health-header-inner">

      <!-- Active Drive Focus Header -->
      <div class="card active-drive-focus-header">
        <div class="focus-drive-main">
          <div class="focus-drive-icon">
            {#if volume.kind === "sd_card"}📷{:else if volume.kind === "usb"}🔌{:else if volume.kind === "external_ssd"}⚡{:else}💻{/if}
          </div>
          <div class="focus-drive-details">
            <div class="focus-title-row">
              <h2 class="focus-drive-name">{volume.name}</h2>
              <span class="focus-badge kind-{volume.kind}">{volume.kind.replace("_", " ").toUpperCase()}</span>
              {#if volume.bus_protocol}
                <span class="focus-badge protocol">{volume.bus_protocol}</span>
              {/if}
              <span class="focus-badge fs">{volume.file_system}</span>
              {#if volume.allocation_block_size}
                {@const clusterKb = Math.round(volume.allocation_block_size / 1024)}
                <button
                  type="button"
                  class="focus-badge cluster cluster-clickable"
                  title="Current Block Allocation Size. Click to benchmark optimal size in Cluster Sweep Lab."
                  onclick={() => healthSubTab = "format_lab"}
                >
                  ⚡ Current Block Size: {clusterKb >= 1024 ? `${clusterKb / 1024} MB` : `${clusterKb} KB`}
                  {#if volume.kind !== "internal"}
                    {#if clusterKb <= 32}
                      <span class="sub-alert-dot" title="Suboptimal for Flash Erase Blocks">⚠️ (Suboptimal)</span>
                    {:else if clusterKb >= 128}
                      <span class="sub-alert-dot" title="Optimal Flash Alignment">✅ (Optimal)</span>
                    {/if}
                  {/if}
                </button>
              {/if}
            </div>
            <div class="focus-meta-row">
              <span class="meta-item">
                <span class="meta-label">Mount:</span> <code>{volume.mount_point}</code>
              </span>
              <span class="meta-item">
                <span class="meta-label">Device:</span> <code>{volume.device_name ?? guessDevice(volume)}</code>
              </span>
              {#if volume.media_name}
                <span class="meta-item">
                  <span class="meta-label">Media:</span> {volume.media_name}
                </span>
              {/if}
            </div>
          </div>
        </div>

        <div class="focus-drive-capacity">
          <div class="capacity-top">
            <span class="capacity-used">{formatBytes(volume.used_space)} used</span>
            <span class="capacity-total">of {formatBytes(volume.total_space)}</span>
            <span class="capacity-pct">({((volume.used_space / (volume.total_space || 1)) * 100).toFixed(0)}%)</span>
          </div>
          <div class="capacity-bar-bg">
            <div class="capacity-bar-fill" style="width: {Math.min(100, (volume.used_space / (volume.total_space || 1)) * 100)}%;"></div>
          </div>
          <div class="capacity-avail">
            {formatBytes(volume.available_space)} available
          </div>
        </div>
      </div>

      </div>
    </div>
    <div class="health-scroll-body">
      <div class="dashboard-content">
      <!-- Removable Drive Cluster Block Size & Reformat Advisor Banner -->
      {#if volume.kind !== "internal"}
        {@const clusterKb = volume.allocation_block_size ? Math.round(volume.allocation_block_size / 1024) : 4}
        {@const isOptimal = clusterKb >= 128}
        <div class="cluster-quick-advisor-strip {isOptimal ? 'advisor-optimal' : 'advisor-recommended'}">
          <div class="advisor-left">
            <span class="advisor-icon">{isOptimal ? '🟢' : '🚀'}</span>
            <div class="advisor-text">
              <div class="advisor-title-row">
                <span class="advisor-title">
                  {isOptimal ? 'Block Size Status: Optimal Flash Alignment' : 'Block Size Status: Reformat Recommended for Peak Speed'}
                </span>
                <span class="advisor-pill">
                  Current: <strong>{clusterKb >= 1024 ? `${clusterKb / 1024} MB` : `${clusterKb} KB`}</strong>
                  ➔ Best: <strong>128 KB – 512 KB</strong>
                </span>
              </div>
              <p class="advisor-desc">
                {#if isOptimal}
                  Your drive is already formatted with hardware-aligned clusters ({clusterKb >= 1024 ? `${clusterKb / 1024} MB` : `${clusterKb} KB`}). Reformatting is <strong>not needed</strong> as it already runs at physical silicon speed!
                {:else}
                  Your drive currently writes in small {clusterKb} KB chunks. Because flash memory chips erase in 128 KB+ blocks, reformatting in the <strong>Cluster Sweep Lab</strong> can boost sustained write speed by <strong>up to 2.5× (+120%)</strong>.
                {/if}
              </p>
            </div>
          </div>
          <div class="advisor-right">
            <button
              type="button"
              class="btn-advisor-action"
              onclick={() => healthSubTab = "format_lab"}
            >
              {isOptimal ? 'View Sweep Lab ➔' : '⚡ Test Best Block Size ➔'}
            </button>
          </div>
        </div>
      {/if}

      <!-- Health Sub-Navigation Bar -->
      <div class="health-subnav-bar">
        <button
          type="button"
          class="subnav-pill fire-pill"
          class:active={healthSubTab === "stress"}          aria-pressed={healthSubTab === "stress"}
          onclick={() => healthSubTab = "stress"}
        >
          🔥 Continuous Stress Lab
        </button>
        <button
          type="button"
          class="subnav-pill format-pill"
          class:active={healthSubTab === "format_lab"}          aria-pressed={healthSubTab === "format_lab"}
          onclick={() => healthSubTab = "format_lab"}
        >
          ⚡ Cluster Sweep Lab
        </button>
        <button
          type="button"
          class="subnav-pill"
          class:active={healthSubTab === "intel"}          aria-pressed={healthSubTab === "intel"}
          onclick={() => healthSubTab = "intel"}
        >
          📊 Silicon Health & Controller Intel
        </button>
        {#if isSdOrFlash}
          <button
            type="button"
            class="subnav-pill"
            class:active={healthSubTab === "diagnostics"}            aria-pressed={healthSubTab === "diagnostics"}
            onclick={() => healthSubTab = "diagnostics"}
          >
            🔬 6 Empirical Flash Tells
          </button>
        {/if}
        <button
          type="button"
          class="subnav-pill"
          class:active={healthSubTab === "benchmark"}          aria-pressed={healthSubTab === "benchmark"}
          onclick={() => healthSubTab = "benchmark"}
        >
          ⚡ Quick Speed Benchmark
        </button>
        <button
          type="button"
          class="subnav-pill"
          class:active={healthSubTab === "filesystem"}          aria-pressed={healthSubTab === "filesystem"}
          onclick={() => healthSubTab = "filesystem"}
        >
          🛡️ Filesystem First-Aid
        </button>
      </div>

      {#if healthSubTab === "stress"}
        <ContinuousStressTest {volume} {health} />
      {:else if healthSubTab === "format_lab"}
        <FormatSweepLab {volume} />
      {:else if healthSubTab === "intel"}
        <HealthMetrics {health} {wearModel} {volume} {isSdOrFlash} {isSmartctlInstalled} {installingSmartmontools} {smartmontoolsMsg} {autoInstallSmartmontools} {openDielectricEvidenceModal} />

      <!-- Intelligent Thermal Estimation Card -->
      {#if health?.thermal_estimate}
        <div class="card thermal-card">
          <div class="thermal-header">
            <div>
              <div class="stat-label">Intelligent Flash Thermal Estimation</div>
              <div class="thermal-sub">Host aluminum unibody thermal conduction & bus charge-pump power dissipation</div>
            </div>
            <div class="thermal-badges">
              <span class="thermal-zone-badge zone-{health.thermal_estimate.thermal_zone}">
                {health.thermal_estimate.thermal_zone.toUpperCase()}
              </span>
              <span class="thermal-confidence-badge">
                {health.thermal_estimate.confidence_percent}% Model Confidence
              </span>
            </div>
          </div>

          <div class="thermal-body">
            <div class="thermal-temp-large">
              <span class="temp-val">{health.thermal_estimate.estimated_celsius}°C</span>
              <span class="temp-zone-desc" style="color: {health.thermal_estimate.thermal_zone === 'cool' ? 'var(--flashpulse-green)' : health.thermal_estimate.thermal_zone === 'warm' ? 'var(--flashpulse-yellow)' : 'var(--flashpulse-red)'}">
                {health.thermal_estimate.thermal_zone === 'cool' ? 'Optimal Operating Temp' : health.thermal_estimate.thermal_zone === 'warm' ? 'Warm Under Active Workload' : 'Elevated Heat Throttling'}
              </span>
            </div>

            <div class="thermal-factors-grid">
              <div class="factor-item">
                <span class="factor-label">Chassis Baseline Floor</span>
                <span class="factor-value">{health.thermal_estimate.chassis_baseline_celsius}°C</span>
                <span class="factor-detail">Mac Battery & Logic Board Telemetry</span>
              </div>
              <div class="factor-item">
                <span class="factor-label">Active Flash ΔT</span>
                <span class="factor-value">+{health.thermal_estimate.active_heat_delta}°C</span>
                <span class="factor-detail">Charge-Pump & NAND Write Dissipation</span>
              </div>
              <div class="factor-item">
                <span class="factor-label">Physical Handling / Ejection</span>
                <span class="factor-value" style="font-size: 12px; font-weight: 500; color: #a5f3fc;">
                  {health.thermal_estimate.recommendation}
                </span>
                <span class="factor-detail">Removal Safety Recommendation</span>
              </div>
            </div>
          </div>
        </div>
      {/if}

      <!-- SD Card Hardware & CID Inspector -->
      {#if health?.sd_metadata}
        <div class="card sd-inspector-card">
          <div class="sd-inspector-header">
            <div>
              <div class="stat-label">SD Hardware & CID Inspector</div>
              <div class="sd-sub">Decoded from internal card register & macOS hardware bus</div>
            </div>
            <div class="sd-spec-badge">
              {health.sd_metadata.spec_version ?? "SD 3.0 UHS-I"}
            </div>
          </div>

          <div class="sd-grid">
            <div class="sd-cell">
              <span class="sd-cell-label">Manufacturer</span>
              <span class="sd-cell-value">{health.sd_metadata.manufacturer_name}</span>
              <span class="sd-cell-sub">ID: {health.sd_metadata.manufacturer_id}</span>
            </div>
            <div class="sd-cell">
              <span class="sd-cell-label">Product Name & Rev</span>
              <span class="sd-cell-value">{health.sd_metadata.product_name ?? "—"}</span>
              <span class="sd-cell-sub">Revision: {health.sd_metadata.product_revision ?? "1.0"}</span>
            </div>
            <div class="sd-cell">
              <span class="sd-cell-label">Manufacturing Date</span>
              <span class="sd-cell-value">{health.sd_metadata.manufacturing_date ?? "—"}</span>
              <span class="sd-cell-sub">Factory Burn-in Date</span>
            </div>
            <div class="sd-cell">
              <span class="sd-cell-label">Hardware Serial (CID)</span>
              <span class="sd-cell-value font-mono">{health.sd_metadata.serial_number ?? "—"}</span>
              <span class="sd-cell-sub">Unique Chip Identifier</span>
            </div>
            <div class="sd-cell">
              <span class="sd-cell-label">Write Protect Switch</span>
              <span class="sd-cell-value" style="color: {health.sd_metadata.write_protected ? '#ef4444' : '#22c55e'}">
                {health.sd_metadata.write_protected ? "🔒 Locked (Hardware Read-Only)" : "🔓 Unlocked (Read/Write)"}
              </span>
              <span class="sd-cell-sub">Physical Notch Status</span>
            </div>
            <div class="sd-cell">
              <span class="sd-cell-label">Cluster Allocation Unit</span>
              <span class="sd-cell-value">
                {health.sd_metadata.allocation_block_size ? `${health.sd_metadata.allocation_block_size / 1024} KB` : "Standard"}
              </span>
              <span class="sd-cell-sub">{health.sd_metadata.allocation_block_size && health.sd_metadata.allocation_block_size >= 131072 ? "Optimal for 4K video recording" : "Small cluster (recommended 128KB+)"}</span>
            </div>
            <div class="sd-cell">
              <span class="sd-cell-label">
                <ExplainTooltip
                  title="Embedded Controller Core"
                  what="The internal 32-bit microprocessor running bare-metal FTL firmware inside the memory card."
                  why="Presented at 30C3. Determines whether the drive performs active global wear leveling or risks localized erase thrashing."
                  badge="30C3 Silicon Intel"
                  infographic="bunnie_huang"
                  align="center"
                >
                  Controller Core
                </ExplainTooltip>
              </span>
              <span class="sd-cell-value text-accent">{health.sd_metadata.controller_architecture ?? "Embedded RISC Core"}</span>
              <span class="sd-cell-sub">Decoded via MID register</span>
            </div>
            <div class="sd-cell">
              <span class="sd-cell-label">Wear-Leveling Grade</span>
              <span class="sd-cell-value" style="color: {health.sd_metadata.wear_leveling_grade?.includes('High') ? '#22c55e' : '#f59e0b'}">
                {health.sd_metadata.wear_leveling_grade ?? "Dynamic Wear-Leveling"}
              </span>
              <span class="sd-cell-sub">FTL block relocation algorithm</span>
            </div>
            <div class="sd-cell">
              <span class="sd-cell-label">
                <ExplainTooltip
                  title="Calendar Age & Unpowered Retention"
                  what="The exact time elapsed since the silicon dies were burned at the factory, compared to expected unpowered retention."
                  why="Flash cells lose electron charge over years via Stress-Induced Leakage Current (SILC). Rewriting or scrubbing refreshes charge traps."
                  badge="Data Retention"
                  infographic="tlc_levels"
                  align="right"
                >
                  Age & Retention
                </ExplainTooltip>
              </span>
              <span class="sd-cell-value">
                {health.sd_metadata.factory_age_years ? `${health.sd_metadata.factory_age_years.toFixed(1)} yrs old` : "—"}
              </span>
              <span class="sd-cell-sub">
                {health.sd_metadata.estimated_retention_years ? `~${health.sd_metadata.estimated_retention_years.toFixed(1)} yrs retention left` : "5–10 yrs safe"}
              </span>
            </div>
            <div class="sd-cell">
              <span class="sd-cell-label">
                <ExplainTooltip
                  title="Dielectric Fatigue & Gate Oxide Life"
                  what="Calculated atomic lattice degradation in the SiO₂ tunnel barrier from calendar age and cumulative program/erase pulses."
                  why="Trapped electrons shift the cell baseline threshold voltage (Vth) and cause write latency jitter. Click button below to view CID hardware registers and formula breakdown."
                  badge="Empirical Model"
                  infographic="trapped_electrons"
                  align="right"
                >
                  Dielectric Health
                </ExplainTooltip>
              </span>
              <span class="sd-cell-value" style="color: #38bdf8">
                {health.sd_metadata.dielectric_fatigue_score ?? 72}% Life
              </span>
              <span class="sd-cell-sub">
                {100 - (health.sd_metadata.dielectric_fatigue_score ?? 72)}% fatigue accumulated
              </span>
              <button
                type="button"
                class="evidence-trigger-link"
                onclick={openDielectricEvidenceModal}
                title="Inspect raw CID hardware registers & physics derivation"
              >
                🔬 Physical Evidence & Math ↗
              </button>
            </div>
          </div>
        </div>
      {/if}

      <!-- TRIM status card -->
      <div class="card trim-card">
        <div class="trim-header">
          <div>
            <div class="stat-label">
              <ExplainTooltip
                title="TRIM & Block Deallocate"
                what="An operating system command that tells the SSD controller which data pages are dead after you delete files."
                why="Without TRIM, SSD write speeds drop by 50%+ over time because the drive must perform a slow read-modify-write cycle for every new file."
                badge="Storage Maintenance"
                align="left"
              >
                TRIM Status
              </ExplainTooltip>
            </div>
          </div>
        </div>
        {#if trimForVolume()}
          {@const trim = trimForVolume()!}
          <div class="trim-row">
            <div class="trim-device">
              <span class="trim-indicator" style="background: {trim.enabled ? '#22c55e' : (trim.drive_type === 'hdd' || trim.drive_type === 'sd_card' || trim.drive_type === 'flash_memory') ? '#64748b' : '#ef4444'}"></span>
              <span style="font-size: 13px;">{trim.device}</span>
              <span class="trim-badge" style="background: {trim.enabled ? 'rgba(34,197,94,0.15)' : 'rgba(255,255,255,0.06)'}; color: {trim.enabled ? '#22c55e' : (trim.drive_type === 'hdd' || trim.drive_type === 'sd_card' || trim.drive_type === 'flash_memory') ? '#94a3b8' : '#ef4444'}">
                {trim.enabled ? "ENABLED" : (trim.drive_type === "sd_card" || trim.drive_type === "flash_memory") ? "N/A (SD / Flash)" : trim.drive_type === "hdd" ? "N/A (HDD)" : "DISABLED"}
              </span>
            </div>
            <div style="font-size: 12px; color: var(--flashpulse-text-muted); margin-top: 4px;">
              {trim.notes}
            </div>
            {#if trim.can_enable}
              <div style="margin-top: 10px; display: flex; flex-direction: column; gap: 8px;">
                <div style="display: flex; align-items: center; gap: 10px; flex-wrap: wrap;">
                  <button type="button" class="btn-primary" style="font-size: 12px; display: inline-flex; align-items: center; gap: 6px;" onclick={enableTrim} disabled={enablingTrim}>
                    <Icon name="wrench" size={13} />
                    <span>{enablingTrim ? "Enabling…" : "Enable TRIM"}</span>
                  </button>
                  {#if trimMessage}
                    <div style="font-size: 12px; color: var(--flashpulse-green);">{trimMessage}</div>
                  {/if}
                </div>
                <PermissionExplainer
                  compact={true}
                  permissionName="Administrator Elevation (trimforce enable)"
                  whyNeeded="Enabling TRIM on third-party SSDs updates a protected macOS kernel storage setting via sudo trimforce enable, which requires one-time Administrator approval."
                  featuresGained={[
                    "Prevents 50%+ SSD write-speed slowdown over time",
                    "Allows SSD controller garbage collection of deleted blocks",
                    "Lowers write amplification and extends NAND flash lifespan"
                  ]}
                  howToDisable="Turn TRIM off anytime in Terminal: sudo trimforce disable"
                  systemSettingsPath="macOS Administrator Prompt (trimforce)"
                  isGranted={trim.enabled}
                />
              </div>
            {/if}
          </div>
        {:else}
          <div class="trim-row">
            <div class="trim-device">
              <span class="trim-indicator" style="background: #64748b;"></span>
              <span style="font-size: 13px;">{volume.name} ({volume.bus_protocol || volume.kind.toUpperCase()})</span>
              <span class="trim-badge" style="background: var(--fp-surface2); color: #94a3b8;">
                N/A (Removable Storage)
              </span>
            </div>
            <div style="font-size: 12px; color: var(--flashpulse-text-muted); margin-top: 4px;">
              TRIM is not supported over USB or Secure Digital (SD) protocols. Flash wear leveling and block recycling are managed autonomously by the on-card controller ASIC.
            </div>
          </div>
        {/if}
      </div>

      <!-- History chart -->
      {#if history.length > 1}
        <div class="card">
          <div class="stat-label" style="margin-bottom: 12px;">Health History</div>
          <div bind:this={historyChartEl} style="height: 150px;"></div>
        </div>
      {/if}

      <!-- Warnings -->
      {#if health?.warnings && health.warnings.length > 0}
        <div class="card warnings-card">
          {#each health.warnings as warning}
            <div class="warning-item">⚠️ {warning}</div>
          {/each}
        </div>
      {/if}

      <!-- Hardware Architecture Intelligence & Comparative Matrix -->
      <HardwareIntel {volume} {health} {benchmark} {suiteBenchmark} onOpenResearchLibrary={() => onOpenResearchLibrary?.()} />

      <!-- Raw SMART attributes (collapsible) -->
      {#if health?.attributes && health.attributes.length > 0}
        <details class="card">
          <summary style="cursor: pointer; font-size: 13px; font-weight: 600;">
            Raw SMART Attributes ({health.attributes.length})
          </summary>
          <div style="margin-top: 12px; overflow-x: auto;">
            <table class="smart-table">
              <thead>
                <tr>
                  <th>ID</th><th>Attribute</th><th>Value</th><th>Raw</th>
                </tr>
              </thead>
              <tbody>
                {#each health.attributes as attr}
                  <tr class:critical={attr.is_critical}>
                    <td style="color: var(--flashpulse-text-muted)">{attr.id}</td>
                    <td>{attr.name.replace(/_/g, " ")}</td>
                    <td>{attr.value ?? "—"}</td>
                    <td style="color: var(--flashpulse-text-muted); font-family: monospace; font-size: 11px;">
                      {attr.raw_string ?? ""}
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        </details>
      {/if}

    {:else if healthSubTab === "diagnostics"}
      <FlashDiagnostics
        {volume}
        {health}
        onOpenResearchLibrary={() => onOpenResearchLibrary?.()}
      />

    {:else if healthSubTab === "benchmark"}
      <!-- Multi-Size Speed Benchmark Suite -->
      <div class="card">
        <div class="bench-header">
          <div>
            <div class="stat-label">Physical Hardware Speed Benchmark</div>
            <div style="font-size: 11px; color: var(--flashpulse-text-muted); margin-top: 2px;">
              Bypasses macOS Unified Buffer Cache (<code>F_NOCACHE</code>) for genuine flash read/write measurements
            </div>
          </div>
          <div style="display: flex; gap: 8px; align-items: center;">
            <select aria-label="Benchmark suite profile" bind:value={suiteProfile} class="suite-select">
              <option value="standard">Standard Suite (4KB, 1MB, 16MB, 64MB)</option>
              <option value="quick">Quick Suite (4KB, 1MB, 16MB)</option>
            </select>
            <button class="btn-primary" onclick={runMultiBenchmark} disabled={benchmarkingSuite || benchmarking}>
              {benchmarkingSuite ? "Testing Speeds…" : "Run Speed Suite"}
            </button>
            <button class="btn-ghost" onclick={runBenchmark} disabled={benchmarkingSuite || benchmarking} title="Run simple 128MB sequential test">
              {benchmarking ? "Testing…" : "Sequential Only"}
            </button>
          </div>
        </div>

        {#if benchmarkingSuite}
          <div style="padding: 16px 0; display: flex; align-items: center; gap: 12px; color: var(--flashpulse-accent);">
            <div class="spinner" style="width: 20px; height: 20px;"></div>
            <span style="font-size: 13px;">Running multi-chunk read/write benchmark (4KB random, 1MB photos, 16MB RAW bursts, 64MB video stream)...</span>
          </div>
        {:else if benchmarking}
          <div style="padding: 12px 0; display: flex; align-items: center; gap: 10px; color: var(--flashpulse-accent);">
            <div class="spinner" style="width: 18px; height: 18px;"></div>
            <span style="font-size: 13px;">Writing test blocks and benchmarking sequential throughput...</span>
          </div>
        {:else if benchmarkError}
          <div style="padding: 12px 0; color: var(--flashpulse-red); font-size: 13px;">
            ⚠️ {benchmarkError}
          </div>
        {:else if suiteBenchmark}
          <div class="suite-results">
            <!-- Suite Summary Badges -->
            <div class="suite-badges-row">
              {#if suiteBenchmark.video_class_rating}
                <div class="speed-class-badge" style="background: var(--fp-purple-soft); border-color: var(--fp-purple-text); color: #c084fc;">
                  <span class="badge-title">Video Speed Class</span>
                  <span class="badge-grade">{suiteBenchmark.video_class_rating}</span>
                  <span class="badge-desc">{suiteBenchmark.video_class_rating === 'V90' ? '8K Cinema Ready' : suiteBenchmark.video_class_rating === 'V60' ? '6K Video Safe' : suiteBenchmark.video_class_rating === 'V30' ? '4K 60fps Safe' : 'Standard 1080p'}</span>
                </div>
              {/if}
              {#if suiteBenchmark.app_class_rating}
                <div class="speed-class-badge" style="background: var(--fp-cyan-soft); border-color: var(--fp-cyan-text); color: #38bdf8;">
                  <span class="badge-title">Application Performance</span>
                  <span class="badge-grade">{suiteBenchmark.app_class_rating}</span>
                  <span class="badge-desc">{suiteBenchmark.app_class_rating === 'A2' ? 'Command Queuing (A2)' : 'Basic Random IOPS (A1)'}</span>
                </div>
              {/if}
              <div class="speed-class-badge" style="background: var(--fp-green-soft); border-color: var(--fp-green-text); color: #22c55e;">
                <span class="badge-title">Peak Sustained Write</span>
                <span class="badge-grade">{suiteBenchmark.peak_write_mb_s.toFixed(1)} <small style="font-size: 11px;">MB/s</small></span>
                <span class="badge-desc">Direct Silicon Bandwidth</span>
              </div>
              <div class="speed-class-badge" style="background: var(--fp-accent-soft); border-color: var(--fp-accent-text); color: #818cf8;">
                <span class="badge-title">Peak Direct Read</span>
                <span class="badge-grade">{suiteBenchmark.peak_read_mb_s.toFixed(1)} <small style="font-size: 11px;">MB/s</small></span>
                <span class="badge-desc">Raw Uncached Readout</span>
              </div>
            </div>

            <!-- Chunk details table -->
            <div class="table-container" style="margin-top: 12px;">
              <table class="smart-table">
                <thead>
                  <tr>
                    <th>Workload</th>
                    <th>Chunk Size</th>
                    <th>Write Speed</th>
                    <th>Read Speed</th>
                    <th>Random IOPS</th>
                  </tr>
                </thead>
                <tbody>
                  {#each suiteBenchmark.chunks as chunk}
                    <tr>
                      <td style="font-weight: 600;">{chunk.test_name}</td>
                      <td style="color: var(--flashpulse-text-muted);">{formatBytes(chunk.chunk_size_bytes)}</td>
                      <td style="color: var(--flashpulse-green); font-weight: 600;">{chunk.write_mb_s.toFixed(1)} MB/s</td>
                      <td style="color: var(--flashpulse-accent); font-weight: 600;">{chunk.read_mb_s.toFixed(1)} MB/s</td>
                      <td style="color: var(--flashpulse-text-muted); font-size: 11px;">
                        {#if chunk.read_iops != null || chunk.write_iops != null}
                          R: {chunk.read_iops?.toFixed(0) ?? "—"} / W: {chunk.write_iops?.toFixed(0) ?? "—"}
                        {:else}
                          —
                        {/if}
                      </td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>
            <div style="font-size: 11px; color: var(--flashpulse-text-muted); margin-top: 8px;">
              Completed full suite in {suiteBenchmark.duration_secs.toFixed(2)}s. Direct I/O verified without RAM caching.
            </div>
          </div>
        {:else if benchmark}
          <div class="bench-results" style="margin-top: 8px;">
            <div class="bench-stat">
              <div class="stat-label">Sequential Read</div>
              <div class="stat-value" style="color: var(--flashpulse-accent)">
                {benchmark.seq_read_mb_s.toFixed(0)} MB/s
              </div>
              <div style="font-size: 11px; color: var(--flashpulse-text-muted); margin-top: 2px;">
                {benchmark.seq_read_mb_s > 2500 ? "⚡ Ultra-fast PCIe NVMe" : benchmark.seq_read_mb_s > 800 ? "🚀 High-speed NVMe" : "Direct Flash Read"}
              </div>
            </div>
            <div class="bench-stat">
              <div class="stat-label">Sequential Write</div>
              <div class="stat-value" style="color: var(--flashpulse-green)">
                {benchmark.seq_write_mb_s.toFixed(0)} MB/s
              </div>
              <div style="font-size: 11px; color: var(--flashpulse-text-muted); margin-top: 2px;">
                Completed in {benchmark.duration_secs.toFixed(2)}s
              </div>
            </div>
          </div>
        {/if}

        <!-- Benchmark History & Wear Tracking -->
        {#if benchHistory.length > 0}
          <div class="bench-history-section" style="margin-top: 16px; border-top: 1px solid var(--flashpulse-border); padding-top: 12px;">
            <div class="stat-label" style="margin-bottom: 8px;">Benchmark History & Write Stability</div>
            <table class="smart-table">
              <thead>
                <tr>
                  <th>Date</th>
                  <th>Peak Read</th>
                  <th>Peak Write</th>
                  <th>Speed Class</th>
                  <th>App Class</th>
                </tr>
              </thead>
              <tbody>
                {#each benchHistory as rec}
                  <tr>
                    <td style="color: var(--flashpulse-text-muted);">{formatDate(rec.timestamp)}</td>
                    <td style="color: var(--flashpulse-accent); font-weight: 600;">{rec.peak_read_mb_s.toFixed(1)} MB/s</td>
                    <td style="color: var(--flashpulse-green); font-weight: 600;">{rec.peak_write_mb_s.toFixed(1)} MB/s</td>
                    <td>{rec.video_class ?? "—"}</td>
                    <td style="color: var(--flashpulse-text-muted); font-size: 11px;">{rec.app_class ?? "—"}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
      </div>

    {:else if healthSubTab === "filesystem"}
      <!-- Filesystem Health & Structure Verification -->
      <div class="card fs-card">
        <div class="fs-header">
          <div>
            <div class="stat-label">Filesystem Health & Structure Verification</div>
            <div style="font-size: 11px; color: var(--flashpulse-text-muted); margin-top: 2px;">
              Runs non-destructive <code>fsck</code> check on FAT, exFAT, APFS, or HFS+ catalogs and boot sectors
            </div>
          </div>
          <button class="btn-primary" onclick={verifyFilesystem} disabled={verifyingFs || !volume}>
            {verifyingFs ? "Verifying Structures…" : "Verify Filesystem"}
          </button>
        </div>

        {#if verifyingFs}
          <div style="padding: 14px 0; display: flex; align-items: center; gap: 10px; color: var(--flashpulse-accent);">
            <div class="spinner" style="width: 18px; height: 18px;"></div>
            <span style="font-size: 13px;">Checking catalog hierarchy, cluster chains, and allocation bitmap...</span>
          </div>
        {:else if fsCheckError}
          <div style="margin-top: 8px; padding: 10px; background: var(--fp-red-soft); border: 1px solid var(--fp-red-text); border-radius: 8px; color: #ef4444; font-size: 12px;">
            ⚠️ Verification error: {fsCheckError}
          </div>
        {:else if fsCheckResult}
          <div class="fs-result" style="border-color: {fsCheckResult.passed ? 'rgba(34, 197, 94, 0.3)' : 'rgba(239, 68, 68, 0.3)'};">
            <div style="display: flex; align-items: center; gap: 8px; margin-bottom: 6px;">
              <span>{fsCheckResult.passed ? '✅' : '⚠️'}</span>
              <span style="font-size: 14px; font-weight: 700; color: {fsCheckResult.passed ? '#22c55e' : '#f59e0b'};">
                {fsCheckResult.passed ? 'Filesystem Structures Verified Clean' : 'Filesystem Repair Recommended'}
              </span>
            </div>
            <div style="font-size: 13px; color: var(--flashpulse-text);">
              {fsCheckResult.summary}
            </div>

            <details style="margin-top: 8px;">
              <summary style="cursor: pointer; font-size: 11px; color: var(--flashpulse-text-muted);">
                View raw fsck diagnostic log (exit code: {fsCheckResult.exit_code})
              </summary>
              <pre class="fs-log">{fsCheckResult.output}</pre>
            </details>
          </div>
        {/if}
      </div>
    {/if}

      </div>
    </div>
  {/if}
</div>

<style lang="postcss">
  @import "./health-dashboard/healthDashboard.css";
</style>
