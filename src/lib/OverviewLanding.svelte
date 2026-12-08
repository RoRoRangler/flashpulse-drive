<script lang="ts">
  import { capabilities, editionBadge } from "./capabilities";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import type { Volume, SessionDeltaReport, BenchmarkResult } from "./types";
  import { formatBytes } from "./types";
  import Icon from "./ui/Icon.svelte";
  import PermissionExplainer from "./ui/PermissionExplainer.svelte";
  import { tasks } from "./overview-landing/tasks";
  import { workloads, meetsWorkloadTarget } from "./overview-landing/workloads";
  import { formatRelativeTime, volumeIconName, getClusterVerdict } from "./overview-landing/helpers";

  let {
    volume,
    volumes = [],
    onNavigate,
    onEjectVolume,
  }: {
    volume: Volume | null;
    volumes: Volume[];
    onNavigate: (tab: "overview" | "health" | "map" | "hygiene" | "recovery" | "insights", subtab?: string) => void;
    onEjectVolume?: (volume: Volume) => void;
  } = $props();

  let fdaGranted = $state<boolean>(true);
  let hostArch = $state<string>("Apple Silicon");
  let ejecting = $state<boolean>(false);
  let ejectMsg = $state<string | null>(null);
  let scrollContainer: HTMLElement | null = null;
  let deltaReport = $state<SessionDeltaReport | null>(null);
  let loadingDelta = $state<boolean>(false);

  // Speed test and Advanced options state
  let testedMount = $state("");
  let benchmarking = $state<boolean>(false);
  let benchmarkResult = $state<BenchmarkResult | null>(null);
  let benchmarkError = $state<string | null>(null);
  let showAdvancedOptions = $state<boolean>(false);

  const isExternal = $derived(
    volume ? (volume.kind !== "internal" || volume.is_removable) : false
  );

  async function runQuickSpeedTest() {
    if (!volume || benchmarking) return;
    testedMount = volume.mount_point;
    benchmarkResult = null;
    benchmarking = true;
    benchmarkError = null;
    try {
      benchmarkResult = await invoke<BenchmarkResult>("run_benchmark", {
        mountPoint: volume.mount_point,
      });
    } catch (e: any) {
      benchmarkError = typeof e === "string" ? e : (e.message || JSON.stringify(e));
      console.error("Quick speed test error:", e);
    } finally {
      benchmarking = false;
    }
  }

  async function loadDeltaReport(vol: Volume) {
    loadingDelta = true;
    try {
      deltaReport = await invoke<SessionDeltaReport>("get_session_delta_report", {
        mountPoint: vol.mount_point,
        currentUsedBytes: vol.used_space,
        totalBytes: vol.total_space,
        availableBytes: vol.available_space,
      });
    } catch (e) {
      console.debug("Session delta load error:", e);
      deltaReport = null;
    } finally {
      loadingDelta = false;
    }
  }

  $effect(() => {
    if (volume) {
      loadDeltaReport(volume);
    } else {
      deltaReport = null;
    }
  });

  onMount(async () => {
    if (typeof window !== "undefined" && "scrollRestoration" in history) {
      history.scrollRestoration = "manual";
    }
    if (scrollContainer) {
      scrollContainer.scrollTop = 0;
    }
    try {
      if ($capabilities?.is_app_sandboxed !== false) return;
      fdaGranted = await invoke<boolean>("check_full_disk_access");
    } catch {
      fdaGranted = true;
    }
    try {
      hostArch = await invoke<string>("get_host_arch");
    } catch {
      hostArch = "Apple Silicon";
    }
  });

  async function openFdaSettings() {
    try {
      if ($capabilities?.is_app_sandboxed !== false) return;
      await invoke("open_full_disk_access_settings");
    } catch (e) {
      console.error("Open FDA settings error:", e);
    }
  }

  async function handleEject() {
    if (!volume || !volume.is_removable) return;
    ejecting = true;
    ejectMsg = null;
    try {
      if (onEjectVolume) {
        onEjectVolume(volume);
      } else {
        await invoke("eject_volume", { mountPoint: volume.mount_point });
      }
      ejectMsg = `${volume.name} safely unmounted`;
    } catch (e: any) {
      ejectMsg = `Eject error: ${e}`;
    } finally {
      ejecting = false;
    }
  }

  // Derive drive specifics
  const clusterKb = $derived(
    volume?.allocation_block_size ? Math.round(volume.allocation_block_size / 1024) : null
  );

  const clusterVerdict = $derived(volume ? getClusterVerdict(volume.kind, clusterKb) : null);

  const externalCount = $derived(volumes.filter(v => v.kind !== "internal").length);
  const internalCount = $derived(volumes.filter(v => v.kind === "internal").length);

</script>

<div class="overview-dashboard" bind:this={scrollContainer}>
  <div class="overview-container">
  {#if $editionBadge}
    <p>{$editionBadge}</p>
    <button onclick={() => onNavigate("health", "format_lab")}>Fast Silicon Chunk Sweep</button>
  {/if}
  <section class="hero-card">
    <div class="hero-left">
      <div class="quick-hero-top">
        <div>
          <h1 class="quick-hero-heading">1-Click Speed Test</h1>
          <p class="quick-hero-lead">Test real physical drive speed, check SSD &amp; SD card health, see what's using space, and recover lost files — 100% offline {$capabilities?.platform === "ios" ? "on your iPhone or iPad." : "on your Mac."}</p>
        </div>
        {#if volume}
          <span class="selected-drive-pill">
            <Icon name={volumeIconName(volume.kind)} size={14} />
            <strong>{volume.name}</strong>
            <small>{$capabilities?.platform === "ios" || $capabilities?.is_app_sandboxed ? "App Sandbox • Offline Storage" : volume.mount_point}</small>
          </span>
        {/if}
      </div>

      <div class="quick-hero-cta-row">
        <button class="btn-test-speed" disabled={!volume || benchmarking} onclick={runQuickSpeedTest}>
          <Icon name="bolt" size={16} />
          <span>{benchmarking ? `Testing ${volume?.name ?? "drive"} (Direct-I/O)…` : `Start Speed Test${volume ? ` · ${volume.name}` : ""}`}</span>
        </button>
      </div>

      {#if benchmarkResult && volume && benchmarkResult.mount_point === volume.mount_point}
        <div class="speed-hud-result">
          <div class="speed-meter-row">
            <div class="speed-meter-box write-box">
              <span class="meter-label">WRITE SPEED (PHYSICAL NAND)</span>
              <strong class="meter-val">
                {Math.round(benchmarkResult.seq_write_mb_s).toLocaleString()} <small>MB/s</small>
              </strong>
              <span class="meter-sub">
                {benchmarkResult.seq_write_mb_s >= 1000
                  ? `${(benchmarkResult.seq_write_mb_s / 1000).toFixed(2)} GB/s sustained Direct-I/O + F_FULLFSYNC`
                  : `Unbuffered F_NOCACHE physical write (${benchmarkResult.duration_secs.toFixed(2)}s total)`}
              </span>
            </div>
            <div class="speed-meter-box read-box">
              <span class="meter-label">READ SPEED (PHYSICAL NAND)</span>
              <strong class="meter-val">
                {Math.round(benchmarkResult.seq_read_mb_s).toLocaleString()} <small>MB/s</small>
              </strong>
              <span class="meter-sub">
                {benchmarkResult.seq_read_mb_s >= 1000
                  ? `${(benchmarkResult.seq_read_mb_s / 1000).toFixed(2)} GB/s uncached Direct-I/O DMA`
                  : "Uncached Direct-I/O sequential read"}
              </span>
            </div>
          </div>

          <div class="ready-for-block">
            <span class="ready-for-label">Will It Work For?</span>
            <div class="ready-pills-row">
              {#each workloads as workload}
                {@const passes = meetsWorkloadTarget(benchmarkResult.seq_write_mb_s, workload.target)}
                <span class="ready-pill" class:pass={passes} class:below={!passes}>
                  <Icon name={passes ? "check" : "warning"} size={12} />
                  <strong>{workload.name}</strong>
                  <small>{passes ? "Ready" : `< ${workload.target} MB/s`}</small>
                </span>
              {/each}
            </div>
          </div>
        </div>
      {/if}

      {#if benchmarkError && volume?.mount_point === testedMount}
        <div class="bench-error-banner" role="alert">
          <Icon name="warning" size={15} />
          <span>{benchmarkError}</span>
        </div>
      {/if}
    </div>
  </section>
  <div class="landing-tasks">
    {#each tasks as task}
      <button class="feature-card" aria-label={task.title} onclick={() => onNavigate(task.tab)}>
        <Icon name={task.icon} size={22} /><strong>{task.title}</strong><span>{task.label}</span><p>{task.detail}</p>
      </button>
    {/each}
  </div>
  <button class="btn-toggle-advanced" aria-expanded={showAdvancedOptions} onclick={() => showAdvancedOptions = !showAdvancedOptions}>
    <Icon name="sliders" size={16} /> {showAdvancedOptions ? "Hide Advanced Options" : "Explore Advanced Options"}
  </button>
  {#if showAdvancedOptions}
  {#if isExternal && volume}
    <!-- Dedicated External Media Acceleration Hub -->
    <section class="hero-card external-hero-card">
      <div class="external-hero-left">
        <div class="hero-badge-row">
          <span class="external-chip">
            <Icon name={volumeIconName(volume.kind)} size={12} />
            <span>
              {#if volume.kind === 'sd_card'}SD CARD DETECTED{:else if volume.kind === 'usb'}USB DRIVE DETECTED{:else if volume.kind === 'external_ssd'}EXTERNAL SSD DETECTED{:else}EXTERNAL STORAGE DETECTED{/if}
            </span>
          </span>
          <span class="fs-chip">{volume.file_system}</span>
          {#if volume.bus_protocol}
            <span class="bus-chip">{volume.bus_protocol}</span>
          {/if}
          {#if clusterKb}
            <span class="cluster-chip" class:optimal={clusterKb >= 128} class:suboptimal={clusterKb < 128}>
              <Icon name={clusterKb >= 128 ? "check" : "warning"} size={11} />
              <span>{clusterKb >= 1024 ? `${clusterKb / 1024} MB` : `${clusterKb} KB`} Cluster</span>
            </span>
          {/if}
          <span class="engine-chip">
            <Icon name="bolt" size={12} />
            <span>Direct-I/O Active</span>
          </span>
        </div>

        <div class="external-title-row">
          <div class="external-drive-icon">
            <Icon name={volumeIconName(volume.kind)} size={28} />
          </div>
          <div class="external-title-meta">
            <h1 class="external-hero-title">{volume.name}</h1>
            <p class="external-hero-sub">
              Path: <code>{$capabilities?.platform === "ios" || $capabilities?.is_app_sandboxed ? "App Sandbox • Offline Storage" : volume.mount_point}</code> &bull; Total: <strong>{formatBytes(volume.total_space)}</strong> &bull; Free: <span class="text-emerald">{formatBytes(volume.available_space)}</span>
            </p>
          </div>
        </div>

        <!-- Expandable Advanced Options Drawer -->
        {#if showAdvancedOptions}
          <div class="advanced-options-grid">
            <button type="button" class="adv-card" onclick={() => onNavigate("map")}>
              <span class="adv-icon color-cyan"><Icon name="map" size={18} /></span>
              <div class="adv-info">
                <span class="adv-title">Storage Map</span>
                <span class="adv-desc">Interactive space treemap, container groupings & largest files</span>
              </div>
            </button>

            <button type="button" class="adv-card" onclick={() => onNavigate("health", "format_lab")}>
              <span class="adv-icon color-amber"><Icon name="bolt" size={18} /></span>
              <div class="adv-info">
                <span class="adv-title">Format Sweep Lab</span>
                <span class="adv-desc">Benchmark cluster sizes (4KB to 2MB) & find peak flash speed</span>
              </div>
            </button>

            <button type="button" class="adv-card" onclick={() => onNavigate("health", "intel")}>
              <span class="adv-icon color-purple"><Icon name="cpu" size={18} /></span>
              <div class="adv-info">
                <span class="adv-title">CID Hardware Intel</span>
                <span class="adv-desc">Decode OEM silicon ID, serial number, and verify genuine capacity</span>
              </div>
            </button>

            <button type="button" class="adv-card" onclick={() => onNavigate("recovery")}>
              <span class="adv-icon color-rose"><Icon name="recovery" size={18} /></span>
              <div class="adv-info">
                <span class="adv-title">Lost File Recovery</span>
                <span class="adv-desc">Carve deleted RAW photos, 4K video & camera files with zero-write safety</span>
              </div>
            </button>

            <button type="button" class="adv-card" onclick={() => onNavigate("health", "stress")}>
              <span class="adv-icon color-amber"><Icon name="flame" size={18} /></span>
              <div class="adv-info">
                <span class="adv-title">Flash Stress Test</span>
                <span class="adv-desc">Endurance burn-in & thermal throttling diagnostics</span>
              </div>
            </button>

            <button type="button" class="adv-card" onclick={() => onNavigate("hygiene")}>
              <span class="adv-icon color-emerald"><Icon name="hygiene" size={18} /></span>
              <div class="adv-info">
                <span class="adv-title">Deep Clean & Hygiene</span>
                <span class="adv-desc">Purge Spotlight index files, `.Trashes`, and hidden caches</span>
              </div>
            </button>

            <button type="button" class="adv-card" onclick={() => onNavigate("health", "benchmark")}>
              <span class="adv-icon color-cyan"><Icon name="insights" size={18} /></span>
              <div class="adv-info">
                <span class="adv-title">Benchmark Suite</span>
                <span class="adv-desc">Run multi-file block size Direct-I/O matrix comparison</span>
              </div>
            </button>
          </div>
        {/if}
      </div>

      <div class="external-hero-right">
        <div class="system-stats-box">
          <div class="stats-header">
            <span class="stats-title">PHYSICAL MEDIUM</span>
            <span class="stats-count">{volume.is_removable ? 'Removable' : 'Fixed'}</span>
          </div>
          <div class="stats-row">
            <span class="stats-label">Filesystem</span>
            <span class="stats-val">{volume.file_system}</span>
          </div>
          <div class="stats-row">
            <span class="stats-label">Device Node</span>
            <span class="stats-val"><code>{volume.device_name || 'disk'}</code></span>
          </div>
          <div class="stats-row">
            <span class="stats-label">Cluster Size</span>
            <span class="stats-val">{clusterKb ? `${clusterKb} KB` : 'Standard'}</span>
          </div>
          <div class="stats-engine-card">
            <div class="engine-card-header">
              <span class="engine-card-label">Direct-I/O Engine</span>
              <span class="engine-card-val text-emerald">
                <Icon name="bolt" size={12} />
                <span>Active</span>
              </span>
            </div>
            <p class="engine-card-sub">
              Measures true NAND cell write speeds, ignoring macOS dirty page buffers.
            </p>
          </div>
        </div>
      </div>
    </section>
  {:else}
    <!-- Hero Mission Banner -->
    <section class="hero-card">
      <div class="hero-left">
        <div class="hero-badge-row">
          <span class="platform-chip">
            <Icon name="cpu" size={12} />
            <span>{hostArch} Native</span>
          </span>
          <span class="engine-chip">
            <Icon name="bolt" size={12} />
            <span>Direct-I/O Engine (F_NOCACHE)</span>
          </span>
          {#if $capabilities?.is_app_sandboxed === false && $capabilities?.supports_raw_smart && !fdaGranted}
            <button type="button" class="fda-chip fda-warning" onclick={openFdaSettings} title="Click to open macOS System Settings">
              <Icon name="warning" size={12} />
              <span>Full Disk Access Recommended ➔</span>
            </button>
          {:else if $capabilities?.is_app_sandboxed === false && fdaGranted}
            <span class="fda-chip fda-ok">
              <Icon name="shield" size={12} />
              <span>Full Disk Access Active</span>
            </span>
          {/if}
        </div>

        <h1 class="hero-title">
          The Precision Storage & Silicon Companion
        </h1>
        <p class="hero-subtitle">
          FlashPulse Drive gives you complete transparency and control over your Mac's storage. Inspect raw NVMe and NAND flash health, visualize space hogs in real time, tune external SD cards and SSDs for up to 34× faster write speeds, and safely purge gigabytes of junk.
        </p>

        <div class="hero-quick-actions">
          <button type="button" class="btn-primary-hero" onclick={() => onNavigate("map")}>
            <span class="btn-icon"><Icon name="map" size={15} /></span>
            <span>Explore Storage Map</span>
          </button>
          <button type="button" class="btn-secondary-hero" onclick={() => onNavigate("health", volume?.kind === "internal" ? "intel" : "format_lab")}>
            <span class="btn-icon"><Icon name="health" size={15} /></span>
            <span>Inspect Drive Health</span>
          </button>
          <button type="button" class="btn-secondary-hero" onclick={() => onNavigate("hygiene")}>
            <span class="btn-icon"><Icon name="hygiene" size={15} /></span>
            <span>Clean Junk Files</span>
          </button>
        </div>
      </div>

      <div class="hero-right">
        <div class="system-stats-box">
          <div class="stats-header">
            <span class="stats-title">STORAGE TOPOLOGY</span>
            <span class="stats-count">{volumes.length} Connected</span>
          </div>
          <div class="stats-row">
            <span class="stats-label">Internal Silicon</span>
            <span class="stats-val">{internalCount} NVMe Fabric</span>
          </div>
          <div class="stats-row">
            <span class="stats-label">Removable Media</span>
            <span class="stats-val">{externalCount} External</span>
          </div>
          <div class="stats-engine-card">
            <div class="engine-card-header">
              <span class="engine-card-label">Benchmark Engine</span>
              <span class="engine-card-val text-emerald">Direct-I/O Active</span>
            </div>
            <p class="engine-card-sub">
              Bypasses macOS RAM cache (F_NOCACHE) to benchmark physical flash speed
            </p>
          </div>
        </div>
      </div>
    </section>
  {/if}

  <!-- FTUE Onboarding Hints when no external drive is connected or Full Disk Access is limited -->
  {#if $capabilities?.is_app_sandboxed === false && $capabilities?.supports_raw_smart && (externalCount === 0 || !fdaGranted)}
    <section class="ftue-hints-grid">
      {#if externalCount === 0}
        <div class="ftue-hint-card">
          <div class="ftue-hint-icon">
            <Icon name="sd" size={18} />
          </div>
          <div class="ftue-hint-body">
            <div class="ftue-hint-title">Connect an SD Card, USB Drive, or External SSD</div>
            <p class="ftue-hint-desc">
              Hotplug any external flash drive to unlock the <strong>Cluster Size Optimization Lab</strong>, <strong>Direct-I/O Speed Tests</strong>, <strong>Counterfeit Verification</strong>, and <strong>Zero-Write File Recovery</strong>.
            </p>
          </div>
        </div>
      {/if}
      {#if $capabilities?.is_app_sandboxed === false && $capabilities?.supports_raw_smart && !fdaGranted}
        <div class="ftue-hint-perm">
          <PermissionExplainer
            compact={true}
            permissionName="Full Disk Access (Optional for Macintosh HD)"
            whyNeeded="macOS restricts apps from reading ~/Library caches, Mail attachments, and Time Machine local snapshots without Full Disk Access."
            featuresGained={[
              "Complete byte-accurate Storage Map on Macintosh HD",
              "Full ~/Library/Caches and Time Machine snapshot cleanup"
            ]}
            howToDisable="Toggle FlashPulse Drive off anytime in System Settings → Privacy & Security → Full Disk Access."
            systemSettingsPath="System Settings → Privacy & Security → Full Disk Access"
            isGranted={fdaGranted}
          />
        </div>
      {/if}
    </section>
  {/if}

  <!-- Active Drive At-A-Glance Status Card -->
  {#if volume}
    <section class="active-drive-card">
      <div class="card-header-row">
        <div class="drive-title-group">
          <span class="drive-icon-large">
            <Icon name={volumeIconName(volume.kind)} size={28} />
          </span>
          <div class="drive-meta">
            <div class="drive-name-row">
              <h2 class="drive-name">{volume.name}</h2>
              <span class="kind-tag kind-{volume.kind}">
                {volume.kind.replace("_", " ").toUpperCase()}
              </span>
              <span class="fs-tag">{volume.file_system}</span>
              {#if volume.bus_protocol}
                <span class="bus-tag">{volume.bus_protocol}</span>
              {/if}
            </div>
            <p class="drive-paths">
              <span>Mount: <code>{$capabilities?.platform === "ios" || $capabilities?.is_app_sandboxed ? "App Sandbox • Offline Storage" : volume.mount_point}</code></span>
              {#if volume.device_name}
                <span>Device: <code>{volume.device_name}</code></span>
              {/if}
            </p>
          </div>
        </div>

        <!-- Quick Eject for external media -->
        {#if volume.is_removable}
          <div class="eject-action-group">
            <button
              type="button"
              class="btn-eject"
              disabled={ejecting}
              onclick={handleEject}
              title="Safely unmount and flush write caches (⌘E)"
            >
              {#if ejecting}
                <span class="spinner-tiny"></span> Unmounting…
              {:else}
                <Icon name="eject" size={14} />
                <span>Safe Eject</span>
              {/if}
            </button>
            {#if ejectMsg}
              <span class="eject-status-msg">{ejectMsg}</span>
            {/if}
          </div>
        {/if}
      </div>

      <!-- Capacity & Geometry Grid -->
      <div class="drive-vitals-grid">
        <!-- Capacity Bar -->
        <div class="vital-tile capacity-tile">
          <div class="vital-header">
            <span class="vital-label">STORAGE CAPACITY</span>
            <span class="vital-val-highlight">
              {formatBytes(volume.used_space)} used ({((volume.used_space / (volume.total_space || 1)) * 100).toFixed(0)}%)
            </span>
          </div>
          <div class="capacity-meter">
            <div
              class="capacity-meter-fill"
              style="width: {Math.min(100, (volume.used_space / (volume.total_space || 1)) * 100)}%;"
            ></div>
          </div>
          <div class="vital-sub">
            <span class="text-emerald">{formatBytes(volume.available_space)} available</span>
            <span>of {formatBytes(volume.total_space)} total</span>
          </div>
        </div>

        <!-- Silicon / Cluster Geometry -->
        <div class="vital-tile geometry-tile">
          <div class="vital-header">
            <span class="vital-label">HARDWARE ALLOCATION & HEALTH</span>
            {#if volume.kind === "internal"}
              <span class="vital-badge badge-optimal">Apple Fabric NVMe</span>
            {:else if clusterVerdict}
              <span class="vital-badge {clusterVerdict.badgeClass}">{clusterVerdict.label}</span>
            {/if}
          </div>
          <p class="geometry-description">
            {#if volume.kind === "internal"}
              Direct system boot storage with APFS container encryption and automated TRIM garbage collection active.
            {:else if clusterVerdict}
              {clusterVerdict.desc}
            {:else}
              Cluster block allocation size: {clusterKb ? `${clusterKb} KB` : "Standard"}.
            {/if}
          </p>
          <div class="vital-actions">
            {#if volume.kind !== "internal"}
              <button
                type="button"
                class="vital-action-btn"
                onclick={() => onNavigate("health", "format_lab")}
              >
                <Icon name="bolt" size={13} />
                <span>{clusterVerdict?.actionLabel || "Test Best Block Size"} ➔</span>
              </button>
            {:else}
              <button
                type="button"
                class="vital-action-btn"
                onclick={() => onNavigate("health", "intel")}
              >
                <Icon name="health" size={13} />
                <span>View NVMe Health & SMART ➔</span>
              </button>
            {/if}
          </div>
        </div>
      </div>
    </section>

    <!-- Differential Storage Velocity & Session Delta (What Changed Between Launches) -->
    {#if deltaReport}
      <section class="delta-session-card">
        <div class="delta-card-left">
          <div class="delta-header-row">
            <span class="delta-badge">
              <Icon name="bolt" size={12} />
              <span>DIFFERENTIAL VELOCITY LEDGER</span>
            </span>
            <span
              class="delta-sync-pill"
              class:pill-growth={deltaReport.is_growth && deltaReport.delta_bytes > 50000000}
              class:pill-freed={!deltaReport.is_growth && deltaReport.delta_bytes < -50000000}
            >
              {deltaReport.sync_status}
            </span>
          </div>

          <div class="delta-main-row">
            <div class="delta-metric-box">
              <span class="metric-tiny-label">STORAGE CHANGE SINCE LAST LAUNCH</span>
              <span
                class="metric-huge-val"
                class:val-green={!deltaReport.is_growth}
                class:val-amber={deltaReport.is_growth && deltaReport.delta_bytes > 1000000000}
              >
                {deltaReport.delta_human}
              </span>
              <span class="metric-sub-note">
                {#if deltaReport.previous_timestamp}
                  Compared to previous session ({formatRelativeTime(deltaReport.previous_timestamp)})
                {:else}
                  Initial baseline session logged
                {/if}
              </span>
            </div>

            <div class="delta-divider"></div>

            <div class="delta-engine-box">
              <span class="metric-tiny-label">FAST-RESUME CACHE STATUS</span>
              <div class="engine-resume-status">
                {#if deltaReport.cached_tree_available}
                  <span class="status-ready">
                    <Icon name="check" size={13} />
                    <span>Verified Cache In-Memory</span>
                  </span>
                  <p class="status-desc">
                    Subtrees verified via directory mtimes. Resumed in &lt;50ms without full disk crawl.
                  </p>
                {:else}
                  <span class="status-fresh">
                    <Icon name="bolt" size={13} />
                    <span>Rapid Initial Index Ready</span>
                  </span>
                  <p class="status-desc">
                    Interactive map scan will cache this volume's tree for sub-second future launches.
                  </p>
                {/if}
              </div>
            </div>
          </div>

          {#if deltaReport.top_delta_dirs && deltaReport.top_delta_dirs.length > 0}
            <div class="delta-dirs-row">
              <span class="dirs-label">TOP MODIFIED FOLDERS:</span>
              <div class="dirs-chips">
                {#each deltaReport.top_delta_dirs as dir}
                  <div class="dir-chip" title="{dir.path} (Modified {formatRelativeTime(dir.modified_timestamp)})">
                    <span class="chip-folder-icon"><Icon name="folder" size={12} /></span>
                    <span class="chip-name">{dir.name}</span>
                    <span class="chip-time font-mono">{formatRelativeTime(dir.modified_timestamp)}</span>
                  </div>
                {/each}
              </div>
            </div>
          {/if}
        </div>

        <div class="delta-card-right">
          <button
            type="button"
            class="btn-delta-sync"
            onclick={() => onNavigate("map")}
            title="Open Storage Map with fast resume"
          >
            <span class="btn-delta-icon"><Icon name="map" size={18} /></span>
            <span class="btn-delta-main">Open Storage Map</span>
            <span class="btn-delta-sub">Instant Cached Resume ➔</span>
          </button>
        </div>
      </section>
    {/if}
  {/if}

  <!-- What Can FlashPulse Drive Do For You? 4 Core Feature Cards -->
  <section class="features-section">
    <div class="section-title-row">
      <h2 class="section-title">What Would You Like To Do?</h2>
      <p class="section-subtitle">Click any capability below to jump straight in</p>
    </div>

    <div class="features-grid">
      <!-- 1. Storage Map -->
      <button type="button" class="feature-card" onclick={() => onNavigate("map")}>
        <div class="feature-icon-wrapper color-cyan">
          <Icon name="map" size={22} />
        </div>
        <div class="feature-badge">VISUAL SPACE FINDER</div>
        <h3 class="feature-name">Storage Treemap & Map</h3>
        <p class="feature-desc">
          Visualize where your gigabytes went using interactive treemaps and sunburst rings. Spot giant 4K video clips, hidden project caches, and old downloads in seconds.
        </p>
        <ul class="feature-points">
          <li>Interactive nested zoom navigation</li>
          <li>Instant category breakdown (Videos, Dev, Media)</li>
          <li>Reveal or trash directly in Finder</li>
        </ul>
        <div class="feature-card-footer">
          <span class="card-action-link">Open Storage Map ➔</span>
        </div>
      </button>

      <!-- 2. Cluster Sweep Lab -->
      <button type="button" class="feature-card" onclick={() => onNavigate("health", "format_lab")}>
        <div class="feature-icon-wrapper color-amber">
          <Icon name="bolt" size={22} />
        </div>
        <div class="feature-badge">SPEED ACCELERATOR</div>
        <h3 class="feature-name">Cluster Size Optimization</h3>
        <p class="feature-desc">
          Flash memory cards (SDXC, CFexpress, portable SSDs) erase data in 128 KB – 2 MB blocks. Tuning your format to physical erase blocks delivers up to <strong>34× faster sustained write speeds</strong>.
        </p>
        <ul class="feature-points">
          <li>Direct-I/O unbuffered silicon benchmarks</li>
          <li>Cinema camera presets (Sony FX3, Canon RAW, BRAW)</li>
          <li>Plain-English "Should You Reformat?" advisor</li>
        </ul>
        <div class="feature-card-footer">
          <span class="card-action-link">Launch Cluster Lab ➔</span>
        </div>
      </button>

      <!-- 3. Silicon Health & SMART -->
      <button type="button" class="feature-card" onclick={() => onNavigate("health", "intel")}>
        <div class="feature-icon-wrapper color-purple">
          <Icon name="health" size={22} />
        </div>
        <div class="feature-badge">HARDWARE TELEMETRY</div>
        <h3 class="feature-name">Silicon Health & SMART Forensics</h3>
        <p class="feature-desc">
          Query real-time hardware telemetry straight from disk controllers. Track remaining NAND spare blocks, total terabytes written (TBW), controller temperatures, and TRIM efficiency.
        </p>
        <ul class="feature-points">
          <li>Accurate health score & life forecast</li>
          <li>SD card counterfeit & genuine silicon verification</li>
          <li>Automated TRIM status & enablement guide</li>
        </ul>
        <div class="feature-card-footer">
          <span class="card-action-link">Check Drive Health ➔</span>
        </div>
      </button>

      <!-- 4. Deep Clean -->
      <button type="button" class="feature-card" onclick={() => onNavigate("hygiene")}>
        <div class="feature-icon-wrapper color-emerald">
          <Icon name="hygiene" size={22} />
        </div>
        <div class="feature-badge">SPACE RECLAMATION</div>
        <h3 class="feature-name">Deep Clean & Disk Hygiene</h3>
        <p class="feature-desc">
          Safely find and clean development caches (Xcode DerivedData, Node modules, Cargo builds), duplicate files, and leftover system clutter with zero risk of accidental data loss.
        </p>
        <ul class="feature-points">
          <li>Accurate byte-for-byte duplicate file detector</li>
          <li>Ghost camera index cleaner (.Trashes, Spotlight)</li>
          <li>Safe dry-run preview before any deletion</li>
        </ul>
        <div class="feature-card-footer">
          <span class="card-action-link">Scan & Clean Junk ➔</span>
        </div>
      </button>

      <!-- 5. Lost File & Photo Recovery -->
      <button type="button" class="feature-card" onclick={() => onNavigate("recovery")}>
        <div class="feature-icon-wrapper color-rose">
          <Icon name="recovery" size={22} />
        </div>
        <div class="feature-badge">DATA RESCUE & CARVING</div>
        <h3 class="feature-name">Lost File & Photo Recovery</h3>
        <p class="feature-desc">
          Accidentally deleted camera footage or formatted your SD card? Deep-carve RAW photos, unclosed 4K video clips, field audio recordings, and drone telemetry with zero-write forensic safety.
        </p>
        <ul class="feature-points">
          <li>Embedded JPEG extraction from camera RAWs</li>
          <li>Unclosed <code>mdat</code> video stream salvage (GoPro / Drones)</li>
          <li>Forensic Hex inspector & Garfinkel tail validation</li>
        </ul>
        <div class="feature-card-footer">
          <span class="card-action-link">Open Recovery Lab ➔</span>
        </div>
      </button>
    </div>
  </section>

  <!-- Quick Start 3-Step Guide Strip -->
  <section class="quickstart-strip">
    <div class="quickstart-step">
      <span class="step-num">1</span>
      <div class="step-content">
        <h4 class="step-title">Select a Drive</h4>
        <p class="step-text">Choose your internal Macintosh HD, external SSD, or SD card from the left sidebar.</p>
      </div>
    </div>
    <div class="step-arrow">➔</div>
    <div class="quickstart-step">
      <span class="step-num">2</span>
      <div class="step-content">
        <h4 class="step-title">Inspect & Benchmark</h4>
        <p class="step-text">Check SMART health, view space usage, or run a fast non-destructive silicon sweep.</p>
      </div>
    </div>
    <div class="step-arrow">➔</div>
    <div class="quickstart-step">
      <span class="step-num">3</span>
      <div class="step-content">
        <h4 class="step-title">Optimize & Clean</h4>
        <p class="step-text">Format with optimal NAND-aligned clusters or safely purge gigabytes of junk.</p>
      </div>
    </div>
  </section>
  {/if}
  </div>
</div>

<style lang="postcss">
  @import "./overview-landing/overviewLanding.css";
</style>
