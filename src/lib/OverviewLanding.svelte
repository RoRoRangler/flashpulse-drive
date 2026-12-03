<script lang="ts">
  import { capabilities, editionBadge } from "./capabilities";
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import type { Volume, SessionDeltaReport, BenchmarkResult } from "./types";
  import { formatBytes } from "./types";
  import Icon from "./ui/Icon.svelte";
  import PermissionExplainer from "./ui/PermissionExplainer.svelte";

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

  const workloads = [
    { name: "4K 60fps Video", target: 50 },
    { name: "8K RAW Cinema", target: 800 },
    { name: "Photo Bursts", target: 100 },
    { name: "Daily Backups", target: 10 },
  ];
  const tasks = [
    { tab: "map", title: "See What's Using Space", label: "Storage Map", detail: "See big folders and caches in a visual treemap.", icon: "map" },
    { tab: "health", title: "Check Drive Health", label: "Drive Health", detail: "Inspect wear, temperature, and counterfeit or stress checks.", icon: "health" },
    { tab: "hygiene", title: "Free Up Space Safely", label: "Deep Clean", detail: "Review caches, duplicates, and hidden camera files before cleanup.", icon: "shield" },
    { tab: "recovery", title: "Recover Lost Files", label: "File Recovery", detail: "Scan read-only and save recovered photos and videos to another drive.", icon: "drive" },
  ] as const;

  function formatRelativeTime(ts: number): string {
    const diffSec = Math.max(1, Math.floor(Date.now() / 1000) - ts);
    if (diffSec < 60) return "Just now";
    if (diffSec < 3600) return `${Math.floor(diffSec / 60)}m ago`;
    if (diffSec < 86400) return `${Math.floor(diffSec / 3600)}h ago`;
    return `${Math.floor(diffSec / 86400)}d ago`;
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

  const clusterVerdict = $derived.by(() => {
    if (!volume || volume.kind === "internal") return null;
    if (!clusterKb) return { label: "Unknown", color: "gray", desc: "Scan required to read geometry" };
    if (clusterKb >= 128) {
      return {
        label: `${clusterKb >= 1024 ? `${clusterKb / 1024} MB` : `${clusterKb} KB`} — Hardware Aligned`,
        badgeClass: "badge-optimal",
        desc: "Aligned to NAND flash erase blocks for peak physical write speed.",
        actionLabel: "View Performance Lab",
      };
    }
    return {
      label: `${clusterKb} KB — Suboptimal Baseline`,
      badgeClass: "badge-suboptimal",
      desc: "Small clusters force flash controller Read-Modify-Write churn. Reformatting can boost speed up to 2.5× to 34×.",
      actionLabel: "Optimize Cluster Size",
    };
  });

  const externalCount = $derived(volumes.filter(v => v.kind !== "internal").length);
  const internalCount = $derived(volumes.filter(v => v.kind === "internal").length);

  function volumeIconName(kind?: string | null): string {
    switch (kind) {
      case "sd_card": return "sd";
      case "usb": return "usb";
      case "external_ssd": return "bolt";
      case "time_machine": return "clock";
      case "network": return "globe";
      case "external": return "drive";
      default: return "monitor";
    }
  }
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
                {@const passes = benchmarkResult.seq_write_mb_s >= workload.target}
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
      <button class="feature-card" onclick={() => onNavigate(task.tab)}>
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

<style>
  .landing-tasks { display:grid; grid-template-columns:repeat(auto-fit,minmax(min(210px,100%),1fr)); gap:12px; }
  .quick-hero-top {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 16px;
    flex-wrap: wrap;
  }
  .quick-hero-heading {
    margin: 0 0 6px;
    font-size: 22px;
    font-weight: 800;
    letter-spacing: -0.02em;
    color: var(--fp-text-primary);
  }
  .quick-hero-lead {
    margin: 0;
    font-size: 13.5px;
    line-height: 1.5;
    color: var(--fp-text-secondary);
    max-width: 680px;
  }
  .selected-drive-pill {
    min-width: 0;
    max-width: 100%;
    box-sizing: border-box;
    overflow: hidden;
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 6px 12px;
    border-radius: 999px;
    background: var(--fp-bg-subtle);
    border: 1px solid var(--fp-border);
    color: var(--fp-text-primary);
    font-size: 12.5px;
  }
  .selected-drive-pill strong,
  .selected-drive-pill small {
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .selected-drive-pill small {
    color: var(--fp-text-muted);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 11px;
  }
  .quick-hero-cta-row {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 4px;
  }
  .ready-for-block {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .ready-for-label {
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--fp-text-muted);
  }
  .ready-pills-row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .ready-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 5px 11px;
    border-radius: 999px;
    font-size: 12px;
    border: 1px solid var(--fp-border);
    background: var(--fp-bg-card);
    color: var(--fp-text-primary);
  }
  .ready-pill.pass {
    border-color: rgba(16, 185, 129, 0.35);
    background: rgba(16, 185, 129, 0.10);
    color: var(--fp-green, #10b981);
  }
  .ready-pill.below {
    border-color: rgba(245, 158, 11, 0.35);
    background: rgba(245, 158, 11, 0.10);
    color: var(--fp-yellow, #f59e0b);
  }
  .ready-pill strong {
    color: var(--fp-text-primary);
    font-weight: 600;
  }
  .ready-pill small {
    font-size: 11px;
    opacity: 0.85;
  }
  .bench-error-banner {
    display: flex;
    align-items: center;
    gap: 9px;
    margin-top: 6px;
    padding: 10px 14px;
    border-radius: 10px;
    background: rgba(239, 68, 68, 0.10);
    border: 1px solid rgba(239, 68, 68, 0.32);
    color: var(--fp-red, #ef4444);
    font-size: 12.5px;
    line-height: 1.45;
  }
  .overview-dashboard {
    height: 100%;
    overflow-y: auto;
    overflow-x: hidden;
    padding: 22px 28px 40px;
    box-sizing: border-box;
    width: 100%;
  }

  .overview-dashboard::-webkit-scrollbar {
    width: 6px;
  }
  .overview-dashboard::-webkit-scrollbar-track {
    background: transparent;
  }
  .overview-dashboard::-webkit-scrollbar-thumb {
    background: var(--fp-scrollbar-thumb);
    border-radius: 3px;
  }
  .overview-dashboard::-webkit-scrollbar-thumb:hover {
    background: var(--fp-scrollbar-thumb-hover);
  }

  .overview-container {
    display: flex;
    flex-direction: column;
    gap: 22px;
    max-width: 1350px;
    margin: 0 auto;
    width: 100%;
    animation: fadeIn 0.3s ease-out;
  }

  @keyframes fadeIn {
    from { opacity: 0; transform: translateY(6px); }
    to { opacity: 1; transform: translateY(0); }
  }

  /* Hero Section */
  .hero-card {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 32px;
    padding: 28px 32px;
    background: var(--fp-card-bg);
    border: 1px solid var(--fp-border);
    border-radius: 18px;
    box-shadow: var(--fp-shadow-card);
    backdrop-filter: blur(18px);
    -webkit-backdrop-filter: blur(18px);
  }

  .hero-left {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 15px;
  }

  .hero-badge-row {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }

  .platform-chip, .engine-chip, .fda-chip, .external-chip, .fs-chip, .bus-chip, .cluster-chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    font-weight: 600;
    padding: 4px 10px;
    border-radius: 20px;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .platform-chip {
    background: var(--fp-accent-soft);
    color: var(--fp-accent-text);
    border: 1px solid rgba(99, 102, 241, 0.28);
  }

  .engine-chip {
    background: var(--fp-cyan-soft);
    color: var(--fp-cyan-text);
    border: 1px solid rgba(6, 182, 212, 0.28);
  }

  .fda-ok {
    background: var(--fp-green-soft);
    color: var(--fp-green-text);
    border: 1px solid rgba(16, 185, 129, 0.30);
  }

  .fda-warning {
    background: var(--fp-yellow-soft);
    color: var(--fp-yellow-text);
    border: 1px solid rgba(245, 158, 11, 0.38);
    cursor: pointer;
    transition: all 0.2s ease;
  }

  .fda-warning:hover {
    background: rgba(245, 158, 11, 0.25);
    transform: translateY(-1px);
  }

  .hero-title {
    font-size: 28px;
    font-weight: 800;
    line-height: 1.22;
    margin: 0;
    color: var(--fp-text-primary);
    letter-spacing: -0.025em;
  }

  .hero-subtitle {
    font-size: 14px;
    line-height: 1.6;
    color: var(--fp-text-secondary);
    margin: 0;
    max-width: 680px;
  }

  .hero-quick-actions {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 4px;
    flex-wrap: wrap;
  }

  .btn-primary-hero, .btn-secondary-hero {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 10px 18px;
    font-size: 13px;
    font-weight: 600;
    border-radius: 10px;
    cursor: pointer;
    transition: all 0.2s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .btn-primary-hero {
    background: linear-gradient(135deg, #0284c7 0%, #4f46e5 100%);
    color: #ffffff;
    border: 1px solid rgba(56, 189, 248, 0.35);
    box-shadow: 0 4px 14px rgba(2, 132, 199, 0.28);
  }

  .btn-primary-hero:hover {
    filter: brightness(1.06);
    transform: translateY(-1px);
    box-shadow: 0 6px 20px rgba(2, 132, 199, 0.40);
  }

  .btn-secondary-hero {
    background: var(--fp-bg-subtle);
    color: var(--fp-text-primary);
    border: 1px solid var(--fp-border);
  }

  .btn-secondary-hero:hover {
    background: var(--fp-surface-hover);
    border-color: var(--fp-border-strong);
    transform: translateY(-1px);
  }

  .btn-icon {
    display: inline-flex;
    align-items: center;
  }

  /* External Media Acceleration Hub Specifics */
  .external-hero-card {
    background: var(--fp-card-bg);
    border: 1px solid rgba(6, 182, 212, 0.32);
    box-shadow: var(--fp-shadow-card), 0 0 24px rgba(6, 182, 212, 0.08);
  }

  .external-hero-left {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 16px;
    min-width: 0;
  }

  .external-hero-right {
    flex-shrink: 0;
  }

  .external-chip {
    font-weight: 700;
    background: var(--fp-cyan-soft);
    color: var(--fp-cyan-text);
    border: 1px solid rgba(6, 182, 212, 0.35);
  }

  .fs-chip, .bus-chip {
    background: var(--fp-accent-soft);
    color: var(--fp-accent-text);
    border: 1px solid rgba(99, 102, 241, 0.28);
  }

  .cluster-chip.optimal {
    background: var(--fp-green-soft);
    color: var(--fp-green-text);
    border: 1px solid rgba(16, 185, 129, 0.32);
  }

  .cluster-chip.suboptimal {
    background: var(--fp-yellow-soft);
    color: var(--fp-yellow-text);
    border: 1px solid rgba(245, 158, 11, 0.34);
  }

  .external-title-row {
    display: flex;
    align-items: center;
    gap: 16px;
  }

  .external-drive-icon {
    width: 58px;
    height: 58px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--fp-cyan-soft);
    color: var(--fp-cyan-text);
    border: 1px solid rgba(6, 182, 212, 0.28);
    border-radius: 14px;
    box-shadow: var(--fp-shadow-card);
    flex-shrink: 0;
  }

  .external-title-meta {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }

  .external-hero-title {
    font-size: 25px;
    font-weight: 800;
    margin: 0;
    color: var(--fp-text-primary);
    letter-spacing: -0.02em;
  }

  .external-hero-sub {
    font-size: 13px;
    color: var(--fp-text-secondary);
    margin: 0;
  }

  .external-hero-sub code {
    background: var(--fp-code-bg);
    color: var(--fp-text-primary);
    padding: 2px 6px;
    border-radius: 4px;
    font-family: ui-monospace, SFMono-Regular, monospace;
    font-size: 12px;
  }

  /* Primary action row */
  .external-primary-actions {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 2px;
    flex-wrap: wrap;
  }

  .btn-test-speed {
    display: inline-flex;
    align-items: center;
    gap: 9px;
    padding: 11px 20px;
    font-size: 13.5px;
    font-weight: 700;
    border-radius: 11px;
    cursor: pointer;
    background: linear-gradient(135deg, #0284c7 0%, #06b6d4 100%);
    color: #ffffff;
    border: 1px solid rgba(56, 189, 248, 0.4);
    box-shadow: 0 4px 16px rgba(6, 182, 212, 0.28);
    transition: all 0.2s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .btn-test-speed:hover:not(:disabled) {
    transform: translateY(-1px);
    box-shadow: 0 6px 22px rgba(6, 182, 212, 0.42);
    filter: brightness(1.05);
  }

  .btn-test-speed:disabled {
    opacity: 0.8;
    cursor: wait;
  }

  .gauge-spinner {
    display: inline-flex;
    animation: spin 1s infinite linear;
  }

  @keyframes spin {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }

  .btn-toggle-advanced {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 11px 16px;
    font-size: 13px;
    font-weight: 600;
    border-radius: 11px;
    cursor: pointer;
    background: var(--fp-bg-subtle);
    color: var(--fp-text-primary);
    border: 1px solid var(--fp-border);
    transition: all 0.2s ease;
  }

  .btn-toggle-advanced:hover {
    background: var(--fp-surface-hover);
    border-color: var(--fp-border-strong);
  }

  /* Inline Speed HUD: Active State */
  .speed-hud-active {
    display: flex;
    align-items: center;
    gap: 16px;
    background: var(--fp-cyan-soft);
    border: 1px solid rgba(6, 182, 212, 0.30);
    border-radius: 14px;
    padding: 16px 20px;
    margin-top: 6px;
    animation: fadeIn 0.3s ease;
  }

  .hud-pulse-ring {
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: var(--fp-cyan);
    box-shadow: 0 0 0 rgba(6, 182, 212, 0.4);
    animation: pulseRing 1.4s infinite;
    flex-shrink: 0;
  }

  @keyframes pulseRing {
    0% { transform: scale(0.9); box-shadow: 0 0 0 0 rgba(6, 182, 212, 0.7); }
    70% { transform: scale(1); box-shadow: 0 0 0 10px rgba(6, 182, 212, 0); }
    100% { transform: scale(0.9); box-shadow: 0 0 0 0 rgba(6, 182, 212, 0); }
  }

  .hud-status {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .hud-live-tag {
    font-size: 11px;
    font-weight: 700;
    color: var(--fp-cyan-text);
    letter-spacing: 0.5px;
  }


  /* Inline Speed HUD: Result State */
  .speed-hud-result {
    display: flex;
    flex-direction: column;
    gap: 12px;
    margin-top: 8px;
    animation: fadeIn 0.3s ease;
  }

  .speed-meter-row {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    gap: 12px;
  }

  .speed-meter-box {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 14px 18px;
    border-radius: 12px;
    background: var(--fp-bg-card);
    border: 1px solid var(--fp-border);
    box-shadow: var(--fp-shadow-card);
  }

  .write-box {
    border-color: rgba(6, 182, 212, 0.32);
    background: var(--fp-cyan-soft);
  }

  .read-box {
    border-color: rgba(99, 102, 241, 0.32);
    background: var(--fp-accent-soft);
  }

  .meter-label {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.6px;
    color: var(--fp-text-muted);
  }

  .meter-val {
    font-size: 26px;
    font-weight: 800;
    color: var(--fp-text-primary);
    font-variant-numeric: tabular-nums;
  }

  .meter-val small {
    font-size: 14px;
    font-weight: 600;
    color: var(--fp-text-muted);
  }

  .rating-val {
    font-size: 20px;
  }

  .meter-sub {
    font-size: 11px;
    color: var(--fp-text-secondary);
  }

  .alignment-speed-tip {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    background: var(--fp-yellow-soft);
    border: 1px solid rgba(245, 158, 11, 0.30);
    border-radius: 12px;
    padding: 12px 16px;
  }

  .tip-icon {
    color: var(--fp-yellow-text);
    display: inline-flex;
    flex-shrink: 0;
    margin-top: 2px;
  }

  .tip-body {
    font-size: 13px;
    line-height: 1.5;
    color: var(--fp-text-primary);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    flex-wrap: wrap;
    width: 100%;
  }

  .btn-tip-action {
    background: var(--fp-yellow-soft);
    border: 1px solid rgba(245, 158, 11, 0.42);
    color: var(--fp-yellow-text);
    font-size: 12px;
    font-weight: 700;
    padding: 6px 14px;
    border-radius: 8px;
    cursor: pointer;
    transition: all 0.2s ease;
    white-space: nowrap;
  }

  .btn-tip-action:hover {
    background: rgba(245, 158, 11, 0.28);
    transform: translateY(-1px);
  }

  .speed-hud-error {
    display: flex;
    align-items: center;
    gap: 8px;
    background: var(--fp-red-soft);
    border: 1px solid rgba(239, 68, 68, 0.32);
    color: var(--fp-red-text);
    padding: 10px 16px;
    border-radius: 10px;
    font-size: 13px;
    margin-top: 6px;
  }

  /* Expandable Advanced Options Drawer */
  .advanced-options-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));
    gap: 12px;
    margin-top: 12px;
    padding-top: 14px;
    border-top: 1px solid var(--fp-border);
    animation: fadeIn 0.3s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .adv-card {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    background: var(--fp-bg-card);
    border: 1px solid var(--fp-border);
    border-radius: 12px;
    padding: 14px;
    cursor: pointer;
    text-align: left;
    box-shadow: var(--fp-shadow-card);
    transition: all 0.2s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .adv-card:hover {
    background: var(--fp-bg-elevated);
    border-color: rgba(6, 182, 212, 0.45);
    transform: translateY(-2px);
    box-shadow: var(--fp-shadow-card);
  }

  .adv-icon {
    width: 34px;
    height: 34px;
    border-radius: 9px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .adv-info {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .adv-title {
    font-size: 13px;
    font-weight: 700;
    color: var(--fp-text-primary);
  }

  .adv-desc {
    font-size: 11.5px;
    color: var(--fp-text-muted);
    line-height: 1.4;
  }

  /* Hero Right: System Stats */
  .hero-right {
    flex-shrink: 0;
  }

  .system-stats-box {
    background: var(--fp-bg-card);
    border: 1px solid var(--fp-border);
    border-radius: 14px;
    padding: 18px 20px;
    min-width: 310px;
    max-width: 370px;
    display: flex;
    flex-direction: column;
    gap: 11px;
    box-shadow: var(--fp-shadow-card);
  }

  .stats-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    border-bottom: 1px solid var(--fp-border);
    padding-bottom: 8px;
  }

  .stats-title {
    font-size: 10px;
    font-weight: 700;
    color: var(--fp-text-muted);
    letter-spacing: 0.8px;
  }

  .stats-count {
    font-size: 11px;
    font-weight: 600;
    color: var(--fp-cyan-text);
  }

  .stats-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
    font-size: 12px;
  }

  .stats-label {
    color: var(--fp-text-muted);
  }

  .stats-val {
    font-weight: 600;
    color: var(--fp-text-primary);
  }

  .stats-val code {
    background: var(--fp-code-bg);
    padding: 1px 6px;
    border-radius: 4px;
    font-family: ui-monospace, SFMono-Regular, monospace;
    font-size: 11.5px;
  }

  .stats-engine-card {
    background: var(--fp-cyan-soft);
    border: 1px solid rgba(6, 182, 212, 0.25);
    border-radius: 10px;
    padding: 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-top: 2px;
  }

  .engine-card-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
  }

  .engine-card-label {
    font-size: 11px;
    color: var(--fp-text-secondary);
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .engine-card-val {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11.5px;
    font-weight: 700;
    white-space: nowrap;
  }

  .engine-card-sub {
    font-size: 11px;
    color: var(--fp-text-muted);
    line-height: 1.4;
    margin: 0;
  }

  .text-emerald {
    color: var(--fp-green-text) !important;
  }

  /* Active Drive Section */
  .active-drive-card {
    background: var(--fp-bg-card);
    border: 1px solid var(--fp-border);
    border-radius: 16px;
    padding: 22px 24px;
    display: flex;
    flex-direction: column;
    gap: 18px;
    box-shadow: var(--fp-shadow-card);
  }

  .card-header-row {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 20px;
  }

  .drive-title-group {
    display: flex;
    align-items: center;
    gap: 16px;
  }

  .drive-icon-large {
    width: 54px;
    height: 54px;
    background: var(--fp-bg-subtle);
    border: 1px solid var(--fp-border);
    color: var(--fp-accent-text);
    border-radius: 14px;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .drive-meta {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .drive-name-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .drive-name {
    font-size: 20px;
    font-weight: 700;
    color: var(--fp-text-primary);
    margin: 0;
  }

  .kind-tag, .fs-tag, .bus-tag {
    font-size: 10px;
    font-weight: 700;
    padding: 3px 8px;
    border-radius: 6px;
    letter-spacing: 0.4px;
  }

  .kind-tag {
    background: var(--fp-cyan-soft);
    color: var(--fp-cyan-text);
    border: 1px solid rgba(6, 182, 212, 0.28);
  }

  .fs-tag {
    background: var(--fp-bg-subtle);
    color: var(--fp-text-secondary);
    border: 1px solid var(--fp-border);
  }

  .bus-tag {
    background: var(--fp-purple-soft);
    color: var(--fp-purple-text);
    border: 1px solid rgba(168, 85, 247, 0.28);
  }

  .drive-paths {
    font-size: 12px;
    color: var(--fp-text-muted);
    margin: 0;
    display: flex;
    gap: 14px;
    flex-wrap: wrap;
  }

  .drive-paths code {
    background: var(--fp-code-bg);
    padding: 2px 6px;
    border-radius: 4px;
    color: var(--fp-text-secondary);
    font-family: ui-monospace, SFMono-Regular, monospace;
  }

  .eject-action-group {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 6px;
  }

  .btn-eject {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: var(--fp-red-soft);
    color: var(--fp-red-text);
    border: 1px solid rgba(239, 68, 68, 0.30);
    padding: 8px 14px;
    border-radius: 8px;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.2s ease;
  }

  .btn-eject:hover:not(:disabled) {
    background: rgba(239, 68, 68, 0.22);
    border-color: rgba(239, 68, 68, 0.5);
    transform: translateY(-1px);
  }

  .eject-status-msg {
    font-size: 11px;
    color: var(--fp-green-text);
  }

  /* Vitals Grid */
  .drive-vitals-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 16px;
  }

  @media (max-width: 900px) {
    .drive-vitals-grid {
      grid-template-columns: 1fr;
    }
  }

  .vital-tile {
    background: var(--fp-bg-subtle);
    border: 1px solid var(--fp-border);
    border-radius: 12px;
    padding: 16px 20px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .vital-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
  }

  .vital-label {
    font-size: 10px;
    font-weight: 700;
    color: var(--fp-text-muted);
    letter-spacing: 0.8px;
  }

  .vital-val-highlight {
    font-size: 12px;
    font-weight: 600;
    color: var(--fp-text-primary);
  }

  .capacity-meter {
    height: 8px;
    background: var(--fp-meter-track);
    border-radius: 4px;
    overflow: hidden;
  }

  .capacity-meter-fill {
    height: 100%;
    background: linear-gradient(90deg, #06b6d4 0%, #6366f1 100%);
    border-radius: 4px;
    transition: width 0.5s ease;
  }

  .vital-sub {
    display: flex;
    justify-content: space-between;
    font-size: 12px;
    color: var(--fp-text-muted);
  }

  .vital-badge {
    font-size: 11px;
    font-weight: 600;
    padding: 3px 8px;
    border-radius: 6px;
  }

  .badge-optimal {
    background: var(--fp-green-soft);
    color: var(--fp-green-text);
    border: 1px solid rgba(16, 185, 129, 0.30);
  }

  .badge-suboptimal {
    background: var(--fp-yellow-soft);
    color: var(--fp-yellow-text);
    border: 1px solid rgba(245, 158, 11, 0.30);
  }

  .geometry-description {
    font-size: 12.5px;
    color: var(--fp-text-secondary);
    line-height: 1.5;
    margin: 0;
  }

  .vital-actions {
    display: flex;
    justify-content: flex-end;
    margin-top: 4px;
  }

  .vital-action-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    background: none;
    border: none;
    color: var(--fp-cyan-text);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    padding: 0;
    transition: color 0.15s ease;
  }

  .vital-action-btn:hover {
    color: var(--fp-accent-text);
    text-decoration: underline;
  }

  /* Differential Velocity Ledger Card */
  .delta-session-card {
    background: var(--fp-bg-card);
    border: 1px solid rgba(6, 182, 212, 0.28);
    border-radius: 16px;
    padding: 20px 24px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 24px;
    box-shadow: var(--fp-shadow-card);
    backdrop-filter: blur(16px);
    -webkit-backdrop-filter: blur(16px);
  }

  @media (max-width: 900px) {
    .delta-session-card {
      flex-direction: column;
      align-items: stretch;
    }
  }

  .delta-card-left {
    display: flex;
    flex-direction: column;
    gap: 14px;
    flex: 1;
    min-width: 0;
  }

  .delta-header-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }

  .delta-badge {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 10px;
    font-weight: 800;
    letter-spacing: 0.08em;
    color: var(--fp-cyan-text);
    text-transform: uppercase;
  }

  .delta-sync-pill {
    font-size: 11px;
    font-weight: 600;
    padding: 3px 10px;
    border-radius: 6px;
    background: var(--fp-bg-subtle);
    border: 1px solid var(--fp-border);
    color: var(--fp-text-secondary);
  }

  .delta-sync-pill.pill-growth {
    background: var(--fp-yellow-soft);
    border-color: rgba(245, 158, 11, 0.35);
    color: var(--fp-yellow-text);
  }

  .delta-sync-pill.pill-freed {
    background: var(--fp-green-soft);
    border-color: rgba(16, 185, 129, 0.35);
    color: var(--fp-green-text);
  }

  .delta-main-row {
    display: flex;
    align-items: center;
    gap: 24px;
    flex-wrap: wrap;
  }

  .delta-metric-box {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 200px;
  }

  .metric-tiny-label {
    font-size: 9.5px;
    font-weight: 700;
    letter-spacing: 0.06em;
    color: var(--fp-text-muted);
    text-transform: uppercase;
  }

  .metric-huge-val {
    font-size: 26px;
    font-weight: 800;
    color: var(--fp-text-primary);
    letter-spacing: -0.02em;
    line-height: 1.1;
  }

  .metric-huge-val.val-green {
    color: var(--fp-green-text);
  }

  .metric-huge-val.val-amber {
    color: var(--fp-yellow-text);
  }

  .metric-sub-note {
    font-size: 11px;
    color: var(--fp-text-muted);
  }

  .delta-divider {
    width: 1px;
    height: 48px;
    background: var(--fp-border);
  }

  @media (max-width: 768px) {
    .delta-divider {
      display: none;
    }
  }

  .delta-engine-box {
    display: flex;
    flex-direction: column;
    gap: 4px;
    flex: 1;
    min-width: 240px;
  }

  .engine-resume-status {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .status-ready {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 12px;
    font-weight: 700;
    color: var(--fp-cyan-text);
  }

  .status-fresh {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 12px;
    font-weight: 700;
    color: var(--fp-purple-text);
  }

  .status-desc {
    font-size: 11.5px;
    color: var(--fp-text-muted);
    line-height: 1.45;
    margin: 0;
  }

  .delta-dirs-row {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
    border-top: 1px solid var(--fp-border);
    padding-top: 12px;
  }

  .dirs-label {
    font-size: 9.5px;
    font-weight: 700;
    letter-spacing: 0.05em;
    color: var(--fp-text-muted);
  }

  .dirs-chips {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .dir-chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    padding: 3px 9px;
    background: var(--fp-bg-subtle);
    border: 1px solid var(--fp-border);
    border-radius: 6px;
    color: var(--fp-text-secondary);
  }

  .chip-folder-icon {
    display: inline-flex;
    align-items: center;
    color: var(--fp-accent-text);
  }

  .chip-name {
    font-weight: 600;
    color: var(--fp-text-primary);
  }

  .chip-time {
    font-size: 9.5px;
    color: var(--fp-text-muted);
  }

  .delta-card-right {
    display: flex;
    flex-direction: column;
    justify-content: center;
    flex-shrink: 0;
  }

  .btn-delta-sync {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding: 14px 20px;
    background: linear-gradient(135deg, #0284c7 0%, #4f46e5 100%);
    border: 1px solid rgba(56, 189, 248, 0.45);
    border-radius: 12px;
    color: #ffffff;
    cursor: pointer;
    transition: all 0.2s cubic-bezier(0.16, 1, 0.3, 1);
    box-shadow: 0 4px 16px rgba(6, 182, 212, 0.22);
    min-width: 170px;
    text-align: center;
  }

  .btn-delta-sync:hover {
    filter: brightness(1.06);
    transform: translateY(-2px);
    box-shadow: 0 8px 24px rgba(6, 182, 212, 0.34);
  }

  .btn-delta-icon {
    display: inline-flex;
    line-height: 1;
  }

  .btn-delta-main {
    font-size: 13px;
    font-weight: 700;
    color: #ffffff;
  }

  .btn-delta-sub {
    font-size: 10px;
    color: #e0f2fe;
    font-weight: 600;
  }

  /* Features Grid Section */
  .features-section {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .section-title-row {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .section-title {
    font-size: 18px;
    font-weight: 700;
    color: var(--fp-text-primary);
    margin: 0;
  }

  .section-subtitle {
    font-size: 13px;
    color: var(--fp-text-muted);
    margin: 0;
  }

  .features-grid {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 18px;
  }

  @media (max-width: 960px) {
    .features-grid {
      grid-template-columns: 1fr;
    }
  }

  .feature-card {
    background: var(--fp-bg-card);
    border: 1px solid var(--fp-border);
    border-radius: 16px;
    padding: 22px;
    display: flex;
    flex-direction: column;
    gap: 11px;
    cursor: pointer;
    transition: all 0.22s cubic-bezier(0.16, 1, 0.3, 1);
    position: relative;
    overflow: hidden;
    text-align: left;
    font-family: inherit;
    width: 100%;
    color: inherit;
    box-shadow: var(--fp-shadow-card);
  }

  .feature-card:hover {
    background: var(--fp-bg-elevated);
    border-color: var(--fp-accent);
    transform: translateY(-2px);
  }

  .feature-icon-wrapper {
    width: 44px;
    height: 44px;
    border-radius: 12px;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 22px;
  }

  .color-cyan {
    background: var(--fp-cyan-soft);
    color: var(--fp-cyan-text);
    border: 1px solid rgba(6, 182, 212, 0.30);
  }

  .color-amber {
    background: var(--fp-yellow-soft);
    color: var(--fp-yellow-text);
    border: 1px solid rgba(245, 158, 11, 0.30);
  }

  .color-purple {
    background: var(--fp-purple-soft);
    color: var(--fp-purple-text);
    border: 1px solid rgba(168, 85, 247, 0.30);
  }

  .color-emerald {
    background: var(--fp-green-soft);
    color: var(--fp-green-text);
    border: 1px solid rgba(16, 185, 129, 0.30);
  }

  .color-rose {
    background: var(--fp-red-soft);
    color: var(--fp-red-text);
    border: 1px solid rgba(244, 63, 94, 0.30);
  }

  .feature-badge {
    font-size: 10px;
    font-weight: 700;
    color: var(--fp-text-muted);
    letter-spacing: 0.8px;
    text-transform: uppercase;
  }

  .feature-name {
    font-size: 17px;
    font-weight: 700;
    color: var(--fp-text-primary);
    margin: 0;
  }

  .feature-desc {
    font-size: 13px;
    line-height: 1.55;
    color: var(--fp-text-secondary);
    margin: 0;
    flex-grow: 1;
  }

  .feature-points {
    list-style: none;
    padding: 0;
    margin: 4px 0 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .feature-points li {
    font-size: 12px;
    color: var(--fp-text-muted);
  }

  .feature-card-footer {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    margin-top: 8px;
    padding-top: 12px;
    border-top: 1px solid var(--fp-border);
  }

  .card-action-link {
    font-size: 12px;
    font-weight: 600;
    color: var(--fp-cyan-text);
    transition: color 0.15s ease;
  }

  .feature-card:hover .card-action-link {
    color: var(--fp-accent-text);
  }

  /* Quickstart Strip */
  .quickstart-strip {
    display: flex;
    align-items: center;
    justify-content: space-between;
    background: var(--fp-bg-card);
    border: 1px solid var(--fp-border);
    border-radius: 14px;
    padding: 18px 24px;
    gap: 16px;
    box-shadow: var(--fp-shadow-card);
  }

  @media (max-width: 800px) {
    .quickstart-strip {
      flex-direction: column;
      align-items: flex-start;
    }
    .step-arrow {
      display: none;
    }
  }

  .quickstart-step {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    flex: 1;
  }

  .step-num {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    background: var(--fp-cyan-soft);
    color: var(--fp-cyan-text);
    border: 1px solid rgba(6, 182, 212, 0.30);
    font-size: 11px;
    font-weight: 700;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .step-content {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .step-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--fp-text-primary);
    margin: 0;
  }

  .step-text {
    font-size: 12px;
    color: var(--fp-text-muted);
    margin: 0;
    line-height: 1.4;
  }

  .step-arrow {
    color: var(--fp-text-muted);
    font-size: 14px;
    flex-shrink: 0;
  }

  /* Comprehensive Responsive Breakpoints for Compact / Smaller Screens */
  @media (max-width: 900px) {
    .overview-dashboard {
      padding: 16px 14px 36px;
      max-width: 100%;
      overflow-x: hidden;
    }

    .hero-card,
    .external-hero-card {
      flex-direction: column;
      align-items: stretch;
      padding: 20px;
      gap: 18px;
    }

    .hero-left,
    .external-hero-left {
      width: 100%;
      min-width: 0;
    }

    .hero-right,
    .external-hero-right {
      width: 100%;
      min-width: 0;
    }

    .system-stats-box {
      min-width: 0;
      max-width: 100%;
      width: 100%;
      box-sizing: border-box;
    }

    .hero-quick-actions,
    .external-primary-actions {
      flex-wrap: wrap;
      gap: 8px;
      width: 100%;
    }

    .btn-test-speed,
    .btn-toggle-advanced,
    .btn-primary-hero,
    .btn-secondary-hero {
      flex: 1 1 auto;
      justify-content: center;
      min-width: 140px;
      box-sizing: border-box;
    }

    .drive-vitals-grid {
      grid-template-columns: 1fr !important;
      gap: 14px;
    }

    .features-grid {
      grid-template-columns: 1fr;
      gap: 16px;
    }

    .advanced-options-grid {
      grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    }

    .card-header-row {
      flex-direction: column;
      align-items: flex-start;
      gap: 14px;
    }

    .eject-action-group {
      align-items: flex-start;
      width: 100%;
    }

    .external-title-row {
      flex-wrap: wrap;
    }

    .delta-session-card {
      flex-direction: column;
      align-items: stretch;
      padding: 18px 16px;
      gap: 16px;
    }

    .delta-main-row {
      flex-direction: column;
      align-items: flex-start;
      gap: 14px;
    }

    .delta-divider {
      display: none;
    }

    .delta-metric-box,
    .delta-engine-box {
      width: 100%;
      min-width: 0;
    }

    .btn-delta-sync {
      width: 100%;
      min-width: 0;
      box-sizing: border-box;
      justify-content: center;
    }
  }

  @media (max-width: 800px) {
    .vital-tile {
      padding: 14px 16px;
      min-width: 0;
      overflow: hidden;
    }

    .vital-header {
      flex-wrap: wrap;
      gap: 8px;
    }

    .delta-header-row {
      flex-wrap: wrap;
      gap: 8px;
    }

    .delta-dirs-row {
      flex-wrap: wrap;
      gap: 6px;
    }

    .advanced-options-grid {
      grid-template-columns: 1fr;
      gap: 12px;
    }

    .card-header-row {
      flex-direction: column;
      align-items: flex-start;
      gap: 12px;
    }

    .eject-action-group {
      align-items: flex-start;
      width: 100%;
    }
  }

  @media (max-width: 640px) {
    .overview-dashboard {
      padding: 12px 10px 28px;
    }

    .hero-title,
    .external-hero-title {
      font-size: 20px;
    }

    .drive-name {
      font-size: 17px;
    }

    .drive-icon-large,
    .external-drive-icon {
      width: 48px;
      height: 48px;
    }

    .drive-paths {
      flex-direction: column;
      gap: 4px;
      word-break: break-all;
    }

    .btn-test-speed,
    .btn-toggle-advanced,
    .btn-primary-hero,
    .btn-secondary-hero {
      width: 100%;
      min-width: 0;
    }

    .delta-card-left {
      gap: 12px;
    }
  }

  .ftue-hints-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
    gap: 14px;
  }
  .ftue-hint-card {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 14px 16px;
    border-radius: 12px;
    background: var(--fp-bg-card);
    border: 1px solid var(--fp-border);
    box-shadow: var(--fp-shadow-card);
  }
  .ftue-hint-icon {
    width: 34px;
    height: 34px;
    border-radius: 9px;
    background: var(--fp-accent-soft);
    color: var(--fp-accent-text);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }
  .ftue-hint-title {
    font-size: 13px;
    font-weight: 700;
    color: var(--fp-text-primary);
    margin-bottom: 4px;
  }
  .ftue-hint-desc {
    font-size: 12px;
    line-height: 1.5;
    color: var(--fp-text-muted);
    margin: 0;
  }
  .ftue-hint-perm {
    display: flex;
    align-items: stretch;
  }
  @media (max-width: 768px) {
    .hero-right, .system-stats-box { width: 100%; min-width: 0; max-width: 100%; }
    .hero-left { min-width: 0; }
  }
</style>
