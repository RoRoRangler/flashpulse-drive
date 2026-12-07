<script lang="ts">
  import { capabilities } from "./capabilities";
  import { onMount, onDestroy } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import type { Volume, FormatStageEvent, FormatResult } from "./types";
  import { formatBytes } from "./types";
  import Icon from "./ui/Icon.svelte";
  import PermissionExplainer from "./ui/PermissionExplainer.svelte";

  const PARTITION_NODE_RE = /^\/dev\/disk\d+s\d+$/;

  let {
    open = false,
    volume,
    clusterSizes = [],
    targetClusterKb = null,
    probeSizeMb = 512,
    customTitle = "",
    customDescription = "",
    confirmButtonText = "",
    fdaGranted = false,
    initialVolumeLabel = "",
    preFormatClusterKb = null,
    preFormatWriteMbS = null,
    preFormatReadMbS = null,
    onConfirm,
    onClose,
    onFormatComplete,
    onRunBenchmark,
  }: {
    open?: boolean;
    volume: Volume | null;
    clusterSizes?: number[];
    targetClusterKb?: number | null;
    probeSizeMb?: number;
    customTitle?: string;
    customDescription?: string;
    confirmButtonText?: string;
    fdaGranted?: boolean;
    initialVolumeLabel?: string;
    preFormatClusterKb?: number | null;
    preFormatWriteMbS?: number | null;
    preFormatReadMbS?: number | null;
    onConfirm: (label: string) => void;
    onClose: () => void;
    onFormatComplete?: (result: FormatResult) => void;
    onRunBenchmark?: () => void;
  } = $props();

  // Modal Lifecycle States: 'confirm' | 'formatting' | 'success' | 'error'
  let modalPhase = $state<'confirm' | 'formatting' | 'success' | 'error'>('confirm');

  // Label configuration & presets
  let customLabel = $state("");
  const CAMERA_PRESETS = [
    { name: "SONY_FX3", label: "Sony FX" },
    { name: "CANON_RAW", label: "Canon RAW" },
    { name: "BMPCC_4K", label: "Blackmagic" },
    { name: "STEAM_DECK", label: "Steam Deck" },
    { name: "CAMERA_SD", label: "Camera SD" },
    { name: "AUDIO_REC", label: "Audio Rec" },
    { name: "FLASHPULSE", label: "FlashPulse" },
  ];

  function sanitizeLabel(val: string): string {
    return val
      .toUpperCase()
      .replace(/[^A-Z0-9_-]/g, "")
      .slice(0, 11);
  }

  function handleLabelInput(e: Event) {
    const target = e.target as HTMLInputElement;
    customLabel = sanitizeLabel(target.value);
  }

  function applyPreset(presetName: string) {
    customLabel = presetName;
  }

  // Safety confirmation states (Triple-Check Protection)
  let acknowledgeWipe = $state(false);
  let typedConfirm = $state("");
  let acknowledgePermanent = $state(false);
  let countdown = $state(3);
  let countdownTimer: ReturnType<typeof setInterval> | null = null;

  // Live formatting feedback states
  let currentStageEvent = $state<FormatStageEvent | null>(null);
  let currentPercentage = $state(0);
  let terminalLogs = $state<string[]>([]);
  let formatResult = $state<FormatResult | null>(null);
  let formatError = $state<string | null>(null);
  let elapsedSeconds = $state(0);
  let elapsedTimer: ReturnType<typeof setInterval> | null = null;
  let logTerminalEl = $state<HTMLDivElement | null>(null);
  let unlistenProgress: UnlistenFn | null = null;

  // Scoreboard Evolution (Did the change make a difference?)
  const scoreboardEvolution = $derived.by(() => {
    if (!formatResult || formatResult.verified_write_mb_s == null) return null;
    const afterKb = formatResult.cluster_size_kb;
    const afterLabel = afterKb >= 1024 ? `${afterKb / 1024} MB` : `${afterKb} KB`;
    const beforeKb = preFormatClusterKb ?? 4;
    const beforeLabel = beforeKb >= 1024 ? `${beforeKb / 1024} MB` : `${beforeKb} KB`;

    const beforeWrite = preFormatWriteMbS;
    const beforeRead = preFormatReadMbS;
    const afterWrite = formatResult.verified_write_mb_s;
    const afterRead = formatResult.verified_read_mb_s ?? 0;

    const deltaWriteMb = beforeWrite != null ? afterWrite - beforeWrite : null;
    const deltaWritePct = beforeWrite != null && beforeWrite > 0 ? ((afterWrite - beforeWrite) / beforeWrite) * 100 : null;
    const deltaReadMb = beforeRead != null ? afterRead - beforeRead : null;
    const deltaReadPct = beforeRead != null && beforeRead > 0 ? ((afterRead - beforeRead) / beforeRead) * 100 : null;
    const multiplier = beforeWrite != null && beforeWrite > 0 ? afterWrite / beforeWrite : null;

    return {
      beforeKb,
      beforeLabel,
      beforeWrite,
      beforeRead,
      afterKb,
      afterLabel,
      afterWrite,
      afterRead,
      deltaWriteMb,
      deltaWritePct,
      deltaReadMb,
      deltaReadPct,
      multiplier,
    };
  });

  // Retain active volume so momentary unmounts during reformat do not dismiss the modal
  let activeVolume = $state<Volume | null>(null);
  $effect(() => {
    if (volume) {
      activeVolume = volume;
    }
  });

  function guessDeviceNode(vol: Volume | null | undefined): string | null {
    const candidate = vol?.device_name?.trim();
    if (candidate && PARTITION_NODE_RE.test(candidate)) {
      return candidate;
    }
    return null;
  }

  const displayVolume = $derived(volume || activeVolume);
  const verifiedDeviceNode = $derived(guessDeviceNode(displayVolume));
  const targetName = $derived(displayVolume?.name || "EXTERNAL DRIVE");
  const isMatch = $derived(
    typedConfirm.trim().toLowerCase() === targetName.toLowerCase() ||
    typedConfirm.trim().toLowerCase() === "erase"
  );
  // Mandatory Triple-Check Confirmation + Verified /dev/diskXsY Partition Node
  const canFormat = $derived(
    verifiedDeviceNode !== null &&
    acknowledgeWipe &&
    acknowledgePermanent &&
    isMatch &&
    countdown === 0
  );
  const canConfirm = $derived(canFormat);

  const STAGES = [
    { id: "validating", index: 1, name: "Removable Safety Lock & Container Isolation" },
    { id: "unmounting", index: 2, name: "Clean Filesystem Unmount (diskutil)" },
    { id: "writing_geometry", index: 3, name: "NAND Geometry & ExFAT Synthesis" },
    { id: "remounting", index: 4, name: "Kernel Remount & Finder Registration" },
    { id: "verifying", index: 5, name: "Direct-I/O Verification & Health Probe" },
  ];

  let wasOpen = false;

  $effect(() => {
    if (open && !wasOpen) {
      wasOpen = true;
      modalPhase = 'confirm';
      acknowledgeWipe = false;
      acknowledgePermanent = false;
      typedConfirm = "";
      countdown = targetClusterKb ? 3 : 5;
      currentStageEvent = null;
      currentPercentage = 0;
      terminalLogs = [];
      formatResult = null;
      formatError = null;
      elapsedSeconds = 0;

      // Initialize label
      if (initialVolumeLabel) {
        customLabel = sanitizeLabel(initialVolumeLabel);
      } else if (displayVolume?.name) {
        customLabel = sanitizeLabel(displayVolume.name);
      } else {
        customLabel = "DUSTER_SD";
      }

      if (countdownTimer) clearInterval(countdownTimer);
      countdownTimer = setInterval(() => {
        if (countdown > 0) {
          countdown--;
        } else if (countdownTimer) {
          clearInterval(countdownTimer);
        }
      }, 1000);
    } else if (!open && wasOpen) {
      wasOpen = false;
      if (countdownTimer) clearInterval(countdownTimer);
      if (elapsedTimer) clearInterval(elapsedTimer);
      if (unlistenProgress) {
        unlistenProgress();
        unlistenProgress = null;
      }
    }
  });

  onDestroy(() => {
    if (countdownTimer) clearInterval(countdownTimer);
    if (elapsedTimer) clearInterval(elapsedTimer);
    if (unlistenProgress) {
      unlistenProgress();
      unlistenProgress = null;
    }
  });

  let dialog: HTMLElement | undefined;
  function manageFocus(node: HTMLElement) {
    const previous = document.activeElement;
    dialog = node;
    node.focus();
    return { destroy() {
      dialog = undefined;
      if (previous instanceof HTMLElement && previous.isConnected) previous.focus();
    }};
  }

  function handleKeyDown(e: KeyboardEvent) {
    if (!open || !dialog) return;
    if (e.key === "Tab") {
      const controls = Array.from(dialog.querySelectorAll<HTMLElement>(
        'button, input, select, textarea, a[href], [tabindex]'
      )).filter(el => el.tabIndex >= 0 && !el.matches(':disabled') && el.getClientRects().length);
      const index = controls.indexOf(document.activeElement as HTMLElement);
      if (index < 0 || (e.shiftKey ? index === 0 : index === controls.length - 1)) {
        e.preventDefault();
        (controls[e.shiftKey ? controls.length - 1 : 0] ?? dialog).focus();
      }
    }
    // Prevent accidental dismiss while disk is actively formatting
    if (e.key === "Escape" && modalPhase !== 'formatting') {
      e.preventDefault();
      onClose();
    }
  }

  onMount(() => {
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  });

  async function startFormattingExecution() {
    const activeVol = displayVolume;
    if (!activeVol) return;

    const dev = guessDeviceNode(activeVol);
    if (!dev) {
      formatError = "Exact partition identifier (/dev/diskXsY) could not be verified — formatting is blocked for safety.";
      modalPhase = 'error';
      return;
    }

    // If multi-cluster destructive sweep, call onConfirm and close modal to show sweep view
    if (!targetClusterKb) {
      onConfirm(customLabel || activeVol.name || "DUSTER_SD");
      onClose();
      return;
    }

    // Single format mode: manage the entire interactive format lifecycle right inside this modal!
    modalPhase = 'formatting';
    terminalLogs = [
      `[${new Date().toLocaleTimeString()}] Initiating ExFAT cluster optimization for ${activeVol.name} (${dev})...`,
      `[${new Date().toLocaleTimeString()}] Target Cluster Size: ${targetClusterKb >= 1024 ? `${targetClusterKb / 1024} MB` : `${targetClusterKb} KB`}`,
      `[${new Date().toLocaleTimeString()}] Target Volume Label: ${customLabel || "UNTITLED"}`
    ];
    elapsedSeconds = 0;
    if (elapsedTimer) clearInterval(elapsedTimer);
    const startTs = Date.now();
    elapsedTimer = setInterval(() => {
      elapsedSeconds = (Date.now() - startTs) / 1000;
    }, 100);

    try {
      // Setup live progress listener
      if (unlistenProgress) unlistenProgress();
      unlistenProgress = await listen<FormatStageEvent>("format-stage-progress", (evt) => {
        currentStageEvent = evt.payload;
        currentPercentage = evt.payload.percentage;
        if (evt.payload.log_line) {
          const timestamp = new Date().toLocaleTimeString();
          terminalLogs = [...terminalLogs, `[${timestamp}] ${evt.payload.log_line}`];
          if (logTerminalEl) {
            setTimeout(() => {
              if (logTerminalEl) logTerminalEl.scrollTop = logTerminalEl.scrollHeight;
            }, 20);
          }
        }
      });

      const scope = {
        mountPoint: activeVol.mount_point,
        volumeLabel: customLabel || activeVol.name || "UNTITLED",
        clusterSizeKb: targetClusterKb,
      };
      const approvalToken = await invoke<string>("issue_format_approval", {deviceNode: dev, mountPoint: scope.mountPoint, operation: "format", scope});
      const res = await invoke<FormatResult>("apply_cluster_format", {deviceNode: dev, ...scope, approvalToken});

      if (elapsedTimer) clearInterval(elapsedTimer);
      formatResult = res;
      modalPhase = 'success';
      onFormatComplete?.(res);
    } catch (err: unknown) {
      if (elapsedTimer) clearInterval(elapsedTimer);
      formatError = typeof err === "string"
        ? err
        : err instanceof Error
          ? err.message
          : "Format failed";
      terminalLogs = [...terminalLogs, `[${new Date().toLocaleTimeString()}] ERROR: ${formatError}`];
      modalPhase = 'error';
    }
  }

  async function handleRevealInFinder() {
    if (!formatResult?.new_mount_point) return;
    try {
      await invoke("open_in_finder", { path: formatResult.new_mount_point });
    } catch (e) {
      console.error("Reveal in finder failed:", e);
    }
  }

  function handleRunBenchmark() {
    onClose();
    onRunBenchmark?.();
  }
</script>

{#if open && displayVolume}
  <div class="modal-backdrop">
    <button
      type="button"
      class="backdrop-scrim"
      tabindex="-1"
      disabled={modalPhase === "formatting"}
      aria-label="Close Format Safety modal"
      onclick={() => { if (modalPhase !== 'formatting') onClose(); }}
    ></button>

    <div
      class="modal-card"
      class:formatting={modalPhase === 'formatting'}
      class:success={modalPhase === 'success'}
      class:error={modalPhase === 'error'}
      use:manageFocus
      role="dialog"
      aria-modal="true"
      aria-labelledby="format-engine-title"
      tabindex="-1"
    >
      
      <!-- Modal Header -->
      <div class="modal-header">
        <div class="shield-pulse">
          {#if modalPhase === 'formatting'}
            <div class="header-spinner"></div>
          {:else if modalPhase === 'success'}
            <Icon name="check" size={20} />
          {:else if modalPhase === 'error'}
            <Icon name="close" size={20} />
          {:else}
            <Icon name="warning" size={22} />
          {/if}
        </div>
        <div class="header-text">
          <div class="danger-tag">
            {#if modalPhase === 'formatting'}
              SILICON OPTIMIZATION ENGINE • IN PROGRESS
            {:else if modalPhase === 'success'}
              OPTIMIZATION COMPLETE • HARDWARE VERIFIED
            {:else if modalPhase === 'error'}
              FORMAT DIAGNOSTIC REPORT
            {:else}
              {targetClusterKb ? "EXPERIMENTAL • CONFIRM VOLUME REFORMAT" : "EXPERIMENTAL • DESTRUCTIVE SILICON BENCHMARK"}
            {/if}
          </div>
          <h2 id="format-engine-title" class="title">
            {#if modalPhase === 'formatting'}
              Applying {targetClusterKb ? (targetClusterKb >= 1024 ? `${targetClusterKb/1024} MB` : `${targetClusterKb} KB`) : ""} ExFAT Alignment...
            {:else if modalPhase === 'success'}
              Volume Successfully Formatted &amp; Aligned!
            {:else if modalPhase === 'error'}
              Format Operation Failed
            {:else}
              {customTitle || "Configure & Format Removable Drive"}
            {/if}
          </h2>
        </div>
        {#if modalPhase !== 'formatting'}
          <button type="button" class="close-btn" onclick={onClose} aria-label="Cancel">
            <Icon name="close" size={16} />
          </button>
        {/if}
      </div>

      <div class="modal-body">
        
        <!-- PHASE 1: CONFIGURATION & CONFIRMATION -->
        {#if modalPhase === 'confirm'}
          {#if !verifiedDeviceNode}
            <div class="device-blocked-alert" role="alert">
              <Icon name="warning" size={18} />
              <div>
                <strong>Formatting Blocked for Safety</strong>
                <p>Exact partition identifier (/dev/diskXsY) could not be verified — formatting is blocked for safety.</p>
              </div>
            </div>
          {/if}

          <!-- Target Drive Summary Card -->
          <div class="target-drive-card">
            <div class="drive-row">
              <span class="drive-label">Target Volume:</span>
              <span class="drive-val-bold">{displayVolume.name}</span>
            </div>
            <div class="drive-grid">
              <div>
                <span class="drive-label">Verified Partition:</span>
                <span class="drive-val-code" class:unverified={!verifiedDeviceNode}>
                  {verifiedDeviceNode ?? "Unverified (Blocked)"}
                </span>
              </div>
              <div>
                <span class="drive-label">Capacity:</span>
                <span class="drive-val">{formatBytes(displayVolume.total_space)}</span>
              </div>
              <div>
                <span class="drive-label">Current Mount:</span>
                <span class="drive-val-code">{displayVolume.mount_point}</span>
              </div>
              <div>
                <span class="drive-label">Target Geometry:</span>
                <span class="drive-val-highlight">
                  {targetClusterKb ? (targetClusterKb >= 1024 ? `${targetClusterKb/1024} MB Cluster` : `${targetClusterKb} KB Cluster`) : `${clusterSizes.length} Sweep Cluster Sizes`}
                </span>
              </div>
            </div>
          </div>

          <!-- Volume Label Customizer & Camera Presets -->
          <div class="label-customizer-card">
            <div class="label-header-row">
              <label for="vol-label-input" class="label-title">
                <Icon name="sd" size={14} />
                <span>Volume Label</span>
                <span class="label-compat-tag">(ExFAT 11-Char Standard)</span>
              </label>
              <span class="char-count" class:limit-reached={customLabel.length >= 11}>
                {customLabel.length} / 11
              </span>
            </div>

            <div class="input-with-preview">
              <input
                id="vol-label-input"
                type="text"
                class="volume-label-input"
                value={customLabel}
                oninput={handleLabelInput}
                placeholder="SONY_FX3"
                maxlength="11"
                spellcheck="false"
                autocomplete="off"
              />
              <div class="mount-preview">
                Will mount at: <code>/Volumes/{customLabel || "UNTITLED"}</code>
              </div>
            </div>

            <!-- Camera & Application Presets -->
            <div class="presets-row">
              <span class="preset-label">Quick Camera Presets:</span>
              <div class="preset-chips">
                {#each CAMERA_PRESETS as preset}
                  <button
                    type="button"
                    class="preset-chip"
                    class:active={customLabel === preset.name}
                    onclick={() => applyPreset(preset.name)}
                  >
                    <span>{preset.name}</span>
                  </button>
                {/each}
              </div>
            </div>
          </div>

          <!-- Streamlined 3-Fact Warning Callout -->
          <div class="warning-callout">
            <div class="warning-icon">
              <Icon name="warning" size={20} />
            </div>
            <div class="warning-desc">
              {#if customDescription}
                <p class="warning-lead">{customDescription}</p>
              {:else}
                <p class="warning-lead">
                  Reformats across <strong>{clusterSizes.length} cluster sizes</strong> ({probeSizeMb} MB direct I/O probe per stage).
                </p>
              {/if}
              <ul class="safety-facts-list">
                <li><strong>Volume:</strong> {displayVolume.name} ({formatBytes(displayVolume.total_space)})</li>
                <li><strong>Partition Node:</strong> <code>{verifiedDeviceNode ?? "Unverified — Blocked"}</code></li>
                <li class="loss-alert-item"><strong>Permanent Erasure:</strong> All existing files, photos, and recordings on this removable volume will be permanently erased.</li>
              </ul>
            </div>
          </div>

          {#if $capabilities?.is_app_sandboxed === false && !fdaGranted}
            <div class="modal-fda-tip">
              <Icon name="info" size={15} />
              <span><strong>Tip:</strong> Grant Full Disk Access in macOS System Settings for seamless direct format and kernel remount.</span>
            </div>
          {/if}

          <!-- Transparent Permission Explainer directly above admin verification -->
          <PermissionExplainer
            permissionName="Single-Use macOS Administrator Elevation (osascript → newfs_exfat)"
            whyNeeded="Writing a hardware-aligned ExFAT boot sector (newfs_exfat) to an unmounted removable partition requires macOS root privilege for that single command."
            featuresGained={[
              "Custom cluster/allocation-unit alignment (16 KB – 4 MB) tuned for 4K/8K camera streams",
              "Reduced NAND write amplification and lower controller thermal stress",
            ]}
            howToDisable="Single-use only — macOS never stores or persists this password or privilege after the format command finishes. FlashPulse Drive never installs a background root daemon and never weakens /dev/disk* permissions."
            isGranted={false}
          />

          <!-- Dedicated Triple-Check Safety Container -->
          <div class="triple-check-container">
            <div class="triple-check-header">
              <span class="triple-check-badge">MANDATORY TRIPLE-CHECK VERIFICATION</span>
              <span class="triple-check-sub">All 3 checkpoints required to unlock destructive formatting</span>
            </div>

            <!-- Check 1: Explicit Checkbox Acknowledgment -->
            <label class="triple-check-item" class:passed={acknowledgeWipe}>
              <div class="step-badge" class:badge-active={acknowledgeWipe}>STEP 1</div>
              <input type="checkbox" bind:checked={acknowledgeWipe} />
              <div class="step-content">
                <span class="step-text">
                  I understand that all files, partitions, and data on this drive will be permanently erased.
                </span>
                <span class="step-subtext">Authorizes FlashPulse Drive low-level partition wipe</span>
              </div>
            </label>

            <!-- Check 2: Typed Volume Name Verification -->
            <div class="triple-check-item verify-step" class:passed={isMatch}>
              <div class="step-badge" class:badge-active={isMatch}>STEP 2</div>
              <div class="step-content">
                <label for="confirm-drive-input" class="step-text verify-prompt">
                  Type <strong class="target-name-highlight">{targetName}</strong> or <strong>ERASE</strong> to verify target drive:
                </label>
                <input
                  id="confirm-drive-input"
                  type="text"
                  class="verify-input"
                  placeholder={`Type "${targetName}" or "ERASE"`}
                  bind:value={typedConfirm}
                  autocomplete="off"
                  spellcheck="false"
                />
              </div>
            </div>

            <!-- Check 3: Explicit Irreversible Data Loss Warning Toggle / Checkbox -->
            <label class="triple-check-item" class:passed={acknowledgePermanent}>
              <div class="step-badge" class:badge-active={acknowledgePermanent}>STEP 3</div>
              <input type="checkbox" bind:checked={acknowledgePermanent} />
              <div class="step-content">
                <span class="step-text">
                  I confirm I have backed up any critical photos, videos, or documents before proceeding.
                </span>
                <span class="step-subtext">Confirms personal backups are secure prior to execution</span>
              </div>
            </label>
          </div>

        <!-- PHASE 2: LIVE FORMATTING IN PROGRESS -->
        {:else if modalPhase === 'formatting'}
          <div class="formatting-live-panel">
            
            <!-- Real-Time Progress Bar -->
            <div class="progress-bar-card">
              <div class="progress-stats-row">
                <span class="progress-stage-name">
                  {currentStageEvent?.message || "Executing low-level format pipeline..."}
                </span>
                <span class="progress-pct-bold">{currentPercentage}%</span>
              </div>
              <div class="meter-track">
                <div class="meter-fill" style="width: {currentPercentage}%">
                  <div class="shimmer-effect"></div>
                </div>
              </div>
              <div class="timer-row">
                <span>Phase {currentStageEvent?.stage_index || 1} of 5</span>
                <span class="elapsed-time">Elapsed: <strong>{elapsedSeconds.toFixed(1)}s</strong></span>
              </div>
            </div>

            <!-- Stepper List -->
            <div class="stages-stepper">
              {#each STAGES as s}
                {@const isDone = currentStageEvent && (currentStageEvent.stage_index > s.index || currentStageEvent.stage === 'complete')}
                {@const isCurrent = currentStageEvent && currentStageEvent.stage_index === s.index && currentStageEvent.stage !== 'complete'}
                <div class="stage-step" class:step-done={isDone} class:step-current={isCurrent}>
                  <div class="step-icon-wrap">
                    {#if isDone}
                      <Icon name="check" size={12} />
                    {:else if isCurrent}
                      <div class="step-spinner"></div>
                    {:else}
                      <span class="step-pending">{s.index}</span>
                    {/if}
                  </div>
                  <div class="step-info">
                    <span class="step-title">{s.name}</span>
                    {#if isCurrent}
                      <span class="step-live-msg">{currentStageEvent?.message}</span>
                    {/if}
                  </div>
                </div>
              {/each}
            </div>

            <!-- Terminal Audit Feed -->
            <div class="terminal-log-card">
              <div class="terminal-header">
                <div class="terminal-dots">
                  <span class="dot dot-red"></span>
                  <span class="dot dot-yellow"></span>
                  <span class="dot dot-green"></span>
                </div>
                <span class="terminal-title">format_lab.rs • Kernel &amp; Filesystem Telemetry</span>
                <span class="live-dot-pulse">● LIVE</span>
              </div>
              <div class="terminal-content" bind:this={logTerminalEl}>
                {#each terminalLogs as log}
                  <div class="terminal-row">{log}</div>
                {/each}
              </div>
            </div>

          </div>

        <!-- PHASE 3: SUCCESS CELEBRATION -->
        {:else if modalPhase === 'success' && formatResult}
          <div class="success-panel">
            <div class="success-celebration-badge">
              <div class="celebration-circle">
                <Icon name="check" size={26} />
              </div>
              <h3 class="success-headline">ExFAT Cluster Optimization Complete!</h3>
              <p class="success-sub">
                The storage partition has been formatted with optimal NAND block alignment and remounted cleanly by macOS.
              </p>
            </div>

            <!-- Final Real-World Speed Test Verification Card with Evolution Scoreboard -->
            {#if formatResult.verified_write_mb_s != null && formatResult.verified_read_mb_s != null}
              {@const evo = scoreboardEvolution}
              <div class="verified-speed-hero-card">
                <div class="verified-speed-badge-top">
                  <span class="verified-pulse">●</span>
                  <span>FINAL SPEED TEST VERIFIED (DIRECT-I/O • F_NOCACHE)</span>
                  {#if evo?.deltaWritePct != null && evo.deltaWritePct >= 15}
                    <span class="evo-header-tag-pill">+{evo.deltaWritePct.toFixed(0)}% SPEEDUP</span>
                  {:else if evo?.deltaWritePct != null && evo.deltaWritePct >= 5}
                    <span class="evo-header-tag-pill">+{evo.deltaWritePct.toFixed(0)}% GAIN</span>
                  {/if}
                </div>

                <div class="evo-modal-title-row">
                  <h4 class="evo-modal-title">Post-Format Direct-I/O Impact</h4>
                </div>

                <!-- Side-by-side Evolution Grid -->
                <div class="modal-evo-grid">
                  <div class="modal-evo-col before">
                    <span class="modal-evo-tag">BEFORE FORMAT</span>
                    <span class="modal-evo-cluster">{evo?.beforeLabel ?? '4 KB'} Clusters</span>
                    <div class="modal-evo-stat">
                      <span class="modal-evo-lbl">Seq Write:</span>
                      <span class="modal-evo-val">{evo?.beforeWrite != null ? `${evo.beforeWrite.toFixed(1)} MB/s` : 'Standard 4KB'}</span>
                    </div>
                    <div class="modal-evo-stat">
                      <span class="modal-evo-lbl">Seq Read:</span>
                      <span class="modal-evo-val">{evo?.beforeRead != null ? `${evo.beforeRead.toFixed(1)} MB/s` : '—'}</span>
                    </div>
                  </div>

                  <div class="modal-evo-arrow-col">
                    <span class="modal-evo-glyph">➔</span>
                    <div class="modal-evo-net-badge {evo?.deltaWritePct && evo.deltaWritePct > 0 ? 'gain' : 'neutral'}">
                      {#if evo?.deltaWritePct && evo.deltaWritePct > 0}
                        <span class="net-bold">+{evo.deltaWritePct.toFixed(0)}%</span>
                        <small>Write Speed</small>
                      {:else}
                        <span class="net-bold">Verified</span>
                        <small>Silicon Peak</small>
                      {/if}
                    </div>
                  </div>

                  <div class="modal-evo-col after">
                    <span class="modal-evo-tag text-emerald">AFTER REFORMAT (NOW)</span>
                    <span class="modal-evo-cluster text-emerald">{evo?.afterLabel} Clusters</span>
                    <div class="modal-evo-stat">
                      <span class="modal-evo-lbl">Seq Write:</span>
                      <span class="modal-evo-val text-emerald font-bold">{evo?.afterWrite.toFixed(1)} MB/s</span>
                    </div>
                    <div class="modal-evo-stat">
                      <span class="modal-evo-lbl">Seq Read:</span>
                      <span class="modal-evo-val text-sky font-bold">{evo?.afterRead.toFixed(1)} MB/s</span>
                    </div>
                  </div>
                </div>
                
                <div class="verified-speed-stats-grid">
                  <div class="speed-gauge-card read-gauge">
                    <div class="gauge-label">
                      <Icon name="drive" size={13} />
                      <span>Verified Sequential Read</span>
                    </div>
                    <div class="gauge-value text-sky">
                      {formatResult.verified_read_mb_s.toFixed(1)} <small>MB/s</small>
                    </div>
                    <div class="gauge-sub">Sustained uncached read throughput</div>
                  </div>

                  <div class="speed-gauge-card write-gauge">
                    <div class="gauge-label">
                      <Icon name="bolt" size={13} />
                      <span>Verified Sequential Write</span>
                    </div>
                    <div class="gauge-value text-emerald">
                      {formatResult.verified_write_mb_s.toFixed(1)} <small>MB/s</small>
                    </div>
                    <div class="gauge-sub">Sustained direct silicon throughput</div>
                  </div>
                </div>

                {#if formatResult.verified_random_iops != null || formatResult.verified_latency_ms != null}
                  <div class="verified-submetrics-row">
                    {#if formatResult.verified_random_iops != null}
                      <span class="submetric-item">
                        <Icon name="bolt" size={12} />
                        <strong>{formatResult.verified_random_iops}</strong> 4K Random IOPS
                      </span>
                    {/if}
                    {#if formatResult.verified_latency_ms != null}
                      <span class="submetric-item">
                        <Icon name="clock" size={12} />
                        <strong>{formatResult.verified_latency_ms.toFixed(2)} ms</strong> Average Access Latency
                      </span>
                    {/if}
                  </div>
                {/if}

                <div class="plain-english-speed-explainer">
                  {#if evo?.deltaWritePct != null && evo.deltaWritePct >= 15}
                    <strong>Impact Check:</strong> Writing directly to flash is now <strong>{evo.multiplier ? `${evo.multiplier.toFixed(1)}× faster` : `+${evo.deltaWritePct.toFixed(0)}% faster`}</strong> ({evo.afterWrite.toFixed(1)} MB/s vs {evo.beforeWrite?.toFixed(1) ?? 'previous baseline'} MB/s).
                  {:else if evo?.deltaWritePct != null && evo.deltaWritePct >= 5}
                    <strong>Impact Check:</strong> Sustained write speed increased to <strong>{formatResult.verified_write_mb_s.toFixed(1)} MB/s</strong> (+{evo.deltaWritePct.toFixed(0)}%); sequential reads stream at <strong>{formatResult.verified_read_mb_s.toFixed(1)} MB/s</strong>.
                  {:else}
                    <strong>Impact Check:</strong> Direct-I/O verification completed at <strong>{formatResult.verified_read_mb_s.toFixed(1)} MB/s</strong> read and <strong>{formatResult.verified_write_mb_s.toFixed(1)} MB/s</strong> write with OS disk caching bypassed.
                  {/if}
                </div>
              </div>
            {/if}

            <!-- Before vs After Summary -->
            <div class="success-specs-grid">
              <div class="spec-card">
                <span class="spec-label">Volume Label</span>
                <span class="spec-val-bold text-cyan">{formatResult.volume_label}</span>
              </div>
              <div class="spec-card">
                <span class="spec-label">Cluster Geometry</span>
                <span class="spec-val-bold text-emerald">
                  {formatResult.cluster_size_kb >= 1024 ? `${formatResult.cluster_size_kb/1024} MB` : `${formatResult.cluster_size_kb} KB`}
                </span>
              </div>
              <div class="spec-card">
                <span class="spec-label">Mount Point</span>
                <span class="spec-val-code">{formatResult.new_mount_point}</span>
              </div>
              <div class="spec-card">
                <span class="spec-label">Optimization Time</span>
                <span class="spec-val">{formatResult.duration_secs.toFixed(2)}s</span>
              </div>
            </div>

            <div class="cinema-recommendation-note">
              <strong>Direct-I/O Ready:</strong> This volume now features hardware-aligned clusters designed to prevent dropped frames in 4K/8K RAW video capture and minimize wear on the flash controller.
            </div>
          </div>

        <!-- PHASE 4: ERROR DIAGNOSTIC REPORT -->
        {:else if modalPhase === 'error'}
          <div class="error-panel">
            <div class="error-callout-box">
              <div class="error-icon-box">
                <Icon name="warning" size={20} />
              </div>
              <div class="error-text-wrap">
                <div class="error-title-bold">Format Failed</div>
                <div class="error-msg-body">{formatError || "An unexpected error occurred during formatting."}</div>
              </div>
            </div>

            <div class="error-troubleshooting-card">
              <div class="troubleshoot-title">Troubleshooting Guidance:</div>
              <ul class="troubleshoot-list">
                <li><strong>Drive Busy:</strong> Close any open Finder windows, Terminal tabs, or applications accessing files on this drive.</li>
                <li><strong>Spotlight Indexing:</strong> macOS may be indexing recent files. Wait a few seconds before retrying.</li>
                {#if $capabilities?.is_app_sandboxed === false}<li><strong>Permissions:</strong> Ensure FlashPulse Drive has Full Disk Access granted in <em>System Settings &gt; Privacy &amp; Security</em>.</li>{/if}
              </ul>
            </div>

            <div class="terminal-log-card">
              <div class="terminal-header">
                <span class="terminal-title">Failure Diagnostic Trace</span>
              </div>
              <div class="terminal-content">
                {#each terminalLogs as log}
                  <div class="terminal-row" class:err-row={log.includes("ERROR") || log.includes("❌")}>{log}</div>
                {/each}
              </div>
            </div>
          </div>
        {/if}

      </div>

      <!-- Modal Footer -->
      <div class="modal-footer">
        {#if modalPhase === 'confirm'}
          <button type="button" class="btn-cancel" onclick={onClose}>Cancel (Keep My Files Safe)</button>
          <button
            type="button"
            class="btn-format-confirm"
            disabled={!canConfirm}
            onclick={startFormattingExecution}
          >
            {#if !verifiedDeviceNode}
              Blocked: Unverified /dev/diskXsY
            {:else if countdown > 0}
              Safety Lockout ({countdown}s)...
            {:else if !acknowledgeWipe}
              Step 1: Check Wipe Acknowledgment
            {:else if !isMatch}
              Step 2: Type "{targetName}" or "ERASE"
            {:else if !acknowledgePermanent}
              Step 3: Confirm Backup Checkpoint
            {:else}
              {confirmButtonText || `Format Drive as ${customLabel || 'UNTITLED'}`}
            {/if}
          </button>
        {:else if modalPhase === 'formatting'}
          <div class="formatting-footer-status">
            <span class="pulse-amber">●</span> Formatting in progress — Do not unplug storage device
          </div>
        {:else if modalPhase === 'success'}
          <button type="button" class="btn-finder" onclick={handleRevealInFinder}>
            <Icon name="folder" size={14} />
            <span>Reveal in Finder</span>
          </button>
          <button type="button" class="btn-benchmark-fast" onclick={handleRunBenchmark}>
            <Icon name="bolt" size={14} />
            <span>Run Fast Silicon Benchmark</span>
          </button>
          <button type="button" class="btn-done" onclick={onClose}>
            Done
          </button>
        {:else if modalPhase === 'error'}
          <button type="button" class="btn-cancel" onclick={onClose}>Close</button>
          <button type="button" class="btn-retry" onclick={() => { modalPhase = 'confirm'; }}>
            <Icon name="refresh" size={14} />
            <span>Retry Format</span>
          </button>
        {/if}
      </div>

    </div>
  </div>
{/if}

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 999999;
    padding: 16px;
  }

  .backdrop-scrim {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.65);
    backdrop-filter: blur(10px);
    -webkit-backdrop-filter: blur(10px);
    border: none;
    padding: 0;
    cursor: default;
  }

  .modal-card {
    position: relative;
    z-index: 1;
    background: var(--fp-surface-elevated, #11141a);
    border: 1px solid var(--fp-format-danger-border);
    border-radius: 14px;
    width: 600px;
    max-width: 94vw;
    box-shadow: var(--fp-shadow-modal, 0 25px 70px rgba(0, 0, 0, 0.85));
    display: flex;
    flex-direction: column;
    overflow: hidden;
    animation: modalScale 0.2s cubic-bezier(0.16, 1, 0.3, 1);
    transition: border-color 0.3s, box-shadow 0.3s;
  }

  .modal-card.formatting {
    border-color: var(--fp-format-progress-border);
  }

  .modal-card.success {
    border-color: var(--fp-format-success-border);
  }

  .modal-card.error {
    border-color: var(--fp-format-danger-border);
  }

  @keyframes modalScale {
    from { opacity: 0; transform: scale(0.96) translateY(8px); }
    to   { opacity: 1; transform: scale(1) translateY(0); }
  }

  .modal-header {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 16px 20px;
    border-bottom: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    background: var(--fp-surface, rgba(15, 23, 42, 0.85));
  }

  .modal-card:not(.formatting):not(.success):not(.error) .modal-header {
    background: rgba(220, 38, 38, 0.08);
    border-bottom-color: var(--fp-format-danger-border);
  }

  .modal-card.formatting .modal-header {
    background: rgba(8, 145, 178, 0.08);
    border-bottom-color: var(--fp-format-progress-border);
  }

  .modal-card.success .modal-header {
    background: rgba(22, 163, 74, 0.08);
    border-bottom-color: var(--fp-format-success-border);
  }

  .shield-pulse {
    width: 40px;
    height: 40px;
    border-radius: 10px;
    background: rgba(220, 38, 38, 0.16);
    border: 1px solid var(--fp-format-danger-border);
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--fp-red, #ef4444);
    flex-shrink: 0;
  }

  .modal-card.formatting .shield-pulse {
    background: rgba(8, 145, 178, 0.15);
    border-color: var(--fp-format-progress-border);
    color: var(--fp-cyan, #38bdf8);
  }

  .modal-card.success .shield-pulse {
    background: rgba(22, 163, 74, 0.18);
    border-color: var(--fp-format-success-border);
    color: var(--fp-green, #10b981);
  }

  .header-spinner {
    width: 18px;
    height: 18px;
    border: 2px solid var(--fp-format-progress-border);
    border-top-color: var(--fp-cyan, #38bdf8);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to { transform: rotate(360deg); }
  }

  .header-text {
    flex: 1;
  }

  .danger-tag {
    font-size: 10px;
    font-weight: 800;
    letter-spacing: 0.08em;
    color: var(--fp-red, #ef4444);
    text-transform: uppercase;
  }

  .modal-card.formatting .danger-tag { color: var(--fp-cyan, #38bdf8); }
  .modal-card.success .danger-tag { color: var(--fp-green, #10b981); }

  .title {
    margin: 2px 0 0 0;
    font-size: 16px;
    font-weight: 700;
    color: var(--fp-text-strong, #f8fafc);
  }

  .close-btn {
    background: none;
    border: none;
    color: var(--fp-text-muted, #94a3b8);
    font-size: 16px;
    cursor: pointer;
    padding: 4px 8px;
    border-radius: 6px;
  }
  .close-btn:hover {
    color: var(--fp-text-strong, #fff);
    background: var(--fp-surface2, rgba(255, 255, 255, 0.1));
  }

  .modal-body {
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 16px;
    max-height: 75vh;
    overflow-y: auto;
  }

  .device-blocked-alert {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    background: rgba(220, 38, 38, 0.12);
    border: 1px solid var(--fp-format-danger-border);
    border-radius: 10px;
    padding: 12px 14px;
    color: var(--fp-text, #fecaca);
    font-size: 12px;
    line-height: 1.45;
  }

  .device-blocked-alert strong {
    display: block;
    color: var(--fp-red, #fca5a5);
    font-size: 12.5px;
    margin-bottom: 2px;
  }

  .device-blocked-alert p {
    margin: 0;
  }

  /* Drive summary card */
  .target-drive-card {
    background: var(--fp-surface, rgba(255, 255, 255, 0.03));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    border-radius: 8px;
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .drive-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-bottom: 6px;
    border-bottom: 1px solid var(--fp-border, rgba(255, 255, 255, 0.06));
  }

  .drive-label {
    font-size: 11px;
    color: var(--fp-text-muted, #94a3b8);
  }

  .drive-val-bold {
    font-size: 14px;
    font-weight: 700;
    color: var(--fp-text-strong, #f8fafc);
  }

  .drive-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }

  .drive-val {
    font-size: 12px;
    color: var(--fp-text, #e2e8f0);
    margin-left: 6px;
  }

  .drive-val-code {
    font-size: 11px;
    font-family: monospace;
    background: var(--fp-surface2, rgba(0, 0, 0, 0.4));
    border: 1px solid var(--fp-border);
    padding: 2px 6px;
    border-radius: 4px;
    color: var(--fp-cyan, #38bdf8);
    margin-left: 6px;
  }

  .drive-val-code.unverified {
    color: var(--fp-red, #fca5a5);
    background: rgba(220, 38, 38, 0.14);
    border: 1px solid var(--fp-format-danger-border);
  }

  .drive-val-highlight {
    font-size: 12px;
    font-weight: 700;
    color: var(--fp-green, #10b981);
    margin-left: 6px;
  }

  /* Volume Label Customizer & Presets */
  .label-customizer-card {
    background: var(--fp-surface2, rgba(30, 41, 59, 0.4));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.1));
    border-radius: 10px;
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .label-header-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .label-title {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    font-weight: 700;
    color: var(--fp-text-strong, #f1f5f9);
  }

  .label-compat-tag {
    font-size: 11px;
    font-weight: 400;
    color: var(--fp-text-muted, #94a3b8);
  }

  .char-count {
    font-size: 11px;
    font-family: monospace;
    color: var(--fp-text-muted, #94a3b8);
    background: var(--fp-surface, rgba(0, 0, 0, 0.3));
    padding: 2px 6px;
    border-radius: 4px;
  }
  .char-count.limit-reached {
    color: var(--fp-yellow, #f59e0b);
  }

  .input-with-preview {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .volume-label-input {
    background: var(--fp-surface, rgba(0, 0, 0, 0.5));
    border: 1px solid var(--fp-format-progress-border);
    border-radius: 6px;
    color: var(--fp-cyan, #38bdf8);
    font-family: monospace;
    font-size: 15px;
    font-weight: 700;
    padding: 8px 12px;
    letter-spacing: 0.05em;
    outline: none;
    text-transform: uppercase;
    transition: all 0.15s;
  }

  .volume-label-input:focus {
    border-color: var(--fp-cyan, #38bdf8);
    box-shadow: 0 0 0 2px rgba(8, 145, 178, 0.25);
  }

  .mount-preview {
    font-size: 11px;
    color: var(--fp-text-muted, #94a3b8);
  }
  .mount-preview code {
    color: var(--fp-text, #cbd5e1);
    background: var(--fp-surface, rgba(0, 0, 0, 0.4));
    padding: 1px 4px;
    border-radius: 3px;
  }

  .presets-row {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-top: 4px;
  }

  .preset-label {
    font-size: 11px;
    color: var(--fp-text-muted, #94a3b8);
    font-weight: 600;
  }

  .preset-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .preset-chip {
    background: var(--fp-surface, rgba(255, 255, 255, 0.05));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.1));
    color: var(--fp-text, #e2e8f0);
    padding: 4px 8px;
    border-radius: 6px;
    font-size: 11px;
    font-weight: 600;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    cursor: pointer;
    transition: all 0.15s;
  }

  .preset-chip:hover {
    background: rgba(8, 145, 178, 0.14);
    border-color: var(--fp-format-progress-border);
    color: var(--fp-text-strong, #fff);
  }

  .preset-chip.active {
    background: rgba(8, 145, 178, 0.2);
    border-color: var(--fp-cyan, #38bdf8);
    color: var(--fp-cyan, #38bdf8);
  }

  /* Warning callout */
  .warning-callout {
    display: flex;
    gap: 12px;
    background: rgba(220, 38, 38, 0.09);
    border: 1px solid var(--fp-format-danger-border);
    border-radius: 8px;
    padding: 12px 14px;
    align-items: flex-start;
  }

  .warning-icon {
    color: var(--fp-red, #f87171);
    flex-shrink: 0;
    margin-top: 1px;
  }

  .warning-desc {
    font-size: 12px;
    line-height: 1.45;
    color: var(--fp-text, #fca5a5);
  }

  .warning-lead {
    margin: 0 0 6px;
    color: var(--fp-red);
  }

  .safety-facts-list {
    margin: 0;
    padding-left: 16px;
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 11.5px;
    color: var(--fp-text, #fecaca);
  }

  .safety-facts-list code {
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    background: var(--fp-surface2, rgba(0, 0, 0, 0.4));
    padding: 1px 5px;
    border-radius: 4px;
    color: var(--fp-cyan, #38bdf8);
  }

  .loss-alert-item {
    color: var(--fp-red, #fca5a5);
  }

  .modal-fda-tip {
    display: flex;
    align-items: center;
    gap: 8px;
    background: rgba(8, 145, 178, 0.09);
    border: 1px solid var(--fp-format-progress-border);
    border-radius: 8px;
    padding: 10px 12px;
    font-size: 11px;
    color: var(--fp-text, #bae6fd);
    line-height: 1.4;
  }

  /* Dedicated Triple-Check Safety Container */
  .triple-check-container {
    display: flex;
    flex-direction: column;
    gap: 10px;
    background: var(--fp-surface, rgba(15, 23, 42, 0.45));
    border: 1px solid var(--fp-format-danger-border);
    border-radius: 10px;
    padding: 14px;
    position: relative;
  }

  .triple-check-header {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin-bottom: 2px;
  }

  .triple-check-badge {
    font-size: 10px;
    font-weight: 800;
    letter-spacing: 0.08em;
    color: var(--fp-red, #ef4444);
    text-transform: uppercase;
  }

  .triple-check-sub {
    font-size: 11px;
    color: var(--fp-text-muted, #94a3b8);
  }

  .triple-check-item {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    background: var(--fp-surface2, rgba(0, 0, 0, 0.35));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.07));
    border-radius: 8px;
    padding: 11px 12px;
    cursor: pointer;
    transition: all 0.2s ease;
  }

  .triple-check-item:hover {
    border-color: var(--fp-border-highlight, rgba(255, 255, 255, 0.15));
    background: var(--fp-surface);
  }

  .triple-check-item.passed {
    border-color: var(--fp-format-success-border);
    background: rgba(22, 163, 74, 0.07);
  }

  .triple-check-item.verify-step {
    cursor: default;
  }

  .triple-check-item input[type="checkbox"] {
    margin-top: 3px;
    width: 16px;
    height: 16px;
    cursor: pointer;
    accent-color: #ef4444;
    flex-shrink: 0;
  }

  .step-badge {
    font-size: 10px;
    font-weight: 800;
    letter-spacing: 0.05em;
    padding: 2px 7px;
    border-radius: 4px;
    background: var(--fp-surface, rgba(255, 255, 255, 0.08));
    color: var(--fp-text-muted, #94a3b8);
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.12));
    flex-shrink: 0;
    margin-top: 1px;
    transition: all 0.2s;
  }

  .step-badge.badge-active {
    background: rgba(22, 163, 74, 0.18);
    color: var(--fp-green, #34d399);
    border-color: var(--fp-format-success-border);
  }

  .step-content {
    display: flex;
    flex-direction: column;
    gap: 3px;
    flex: 1;
    min-width: 0;
  }

  .step-text {
    font-size: 12px;
    line-height: 1.45;
    color: var(--fp-text, #e2e8f0);
  }

  .step-subtext {
    font-size: 10px;
    color: var(--fp-text-muted, #64748b);
  }

  .verify-prompt {
    font-size: 12px;
    color: var(--fp-text, #cbd5e1);
    margin-bottom: 2px;
  }

  .target-name-highlight {
    color: var(--fp-cyan, #38bdf8);
    background: rgba(8, 145, 178, 0.12);
    padding: 1px 5px;
    border-radius: 3px;
    font-family: monospace;
  }

  .verify-input {
    background: var(--fp-surface, rgba(0, 0, 0, 0.55));
    border: 1px solid var(--fp-border-highlight, rgba(255, 255, 255, 0.14));
    border-radius: 6px;
    color: var(--fp-text-strong, #fff);
    padding: 7px 10px;
    font-size: 12px;
    font-weight: 600;
    outline: none;
    transition: all 0.15s;
    width: 100%;
    box-sizing: border-box;
    margin-top: 4px;
  }

  .verify-input:focus {
    border-color: var(--fp-red, #ef4444);
    box-shadow: 0 0 0 2px rgba(220, 38, 38, 0.2);
  }

  /* PHASE 2: Live Formatting Styles */
  .formatting-live-panel {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .progress-bar-card {
    background: var(--fp-surface, rgba(15, 23, 42, 0.6));
    border: 1px solid var(--fp-format-progress-border);
    border-radius: 10px;
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .progress-stats-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .progress-stage-name {
    font-size: 13px;
    font-weight: 700;
    color: var(--fp-text-strong, #e2e8f0);
  }

  .progress-pct-bold {
    font-size: 15px;
    font-weight: 800;
    color: var(--fp-cyan, #38bdf8);
    font-family: monospace;
  }

  .meter-track {
    width: 100%;
    height: 10px;
    background: var(--fp-surface2, rgba(0, 0, 0, 0.4));
    border-radius: 5px;
    overflow: hidden;
    position: relative;
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.05));
  }

  .meter-fill {
    height: 100%;
    background: linear-gradient(90deg, #0284c7, #38bdf8);
    border-radius: 5px;
    transition: width 0.3s cubic-bezier(0.4, 0, 0.2, 1);
    position: relative;
    overflow: hidden;
  }

  .shimmer-effect {
    position: absolute;
    top: 0; left: 0; right: 0; bottom: 0;
    background: linear-gradient(90deg, transparent, rgba(255, 255, 255, 0.3), transparent);
    animation: shimmer 1.5s infinite;
  }

  @keyframes shimmer {
    0% { transform: translateX(-100%); }
    100% { transform: translateX(100%); }
  }

  .timer-row {
    display: flex;
    justify-content: space-between;
    font-size: 11px;
    color: var(--fp-text-muted, #94a3b8);
  }

  .elapsed-time strong {
    color: var(--fp-cyan, #38bdf8);
    font-family: monospace;
  }

  .stages-stepper {
    display: flex;
    flex-direction: column;
    gap: 6px;
    background: var(--fp-surface, rgba(0, 0, 0, 0.25));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.05));
    border-radius: 8px;
    padding: 10px 12px;
  }

  .stage-step {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 8px;
    border-radius: 6px;
    opacity: 0.45;
    transition: all 0.2s;
  }

  .stage-step.step-done {
    opacity: 0.9;
  }

  .stage-step.step-current {
    opacity: 1;
    background: rgba(8, 145, 178, 0.1);
  }

  .step-icon-wrap {
    width: 22px;
    height: 22px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 50%;
    background: var(--fp-surface2, rgba(255, 255, 255, 0.05));
    font-size: 11px;
    font-weight: 700;
  }

  .step-done .step-icon-wrap {
    background: rgba(22, 163, 74, 0.18);
    color: var(--fp-green, #10b981);
  }

  .step-current .step-icon-wrap {
    background: rgba(8, 145, 178, 0.18);
    color: var(--fp-cyan, #38bdf8);
  }

  .step-spinner {
    width: 12px;
    height: 12px;
    border: 2px solid var(--fp-format-progress-border);
    border-top-color: var(--fp-cyan, #38bdf8);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  .step-info {
    display: flex;
    flex-direction: column;
  }

  .step-title {
    font-size: 12px;
    font-weight: 600;
    color: var(--fp-text-strong, #e2e8f0);
  }

  .step-live-msg {
    font-size: 10px;
    color: var(--fp-cyan, #38bdf8);
  }

  /* Terminal Card */
  .terminal-log-card {
    background: var(--fp-surface2, #080b10);
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.1));
    border-radius: 8px;
    overflow: hidden;
    display: flex;
    flex-direction: column;
  }

  .terminal-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 6px 10px;
    background: var(--fp-surface, rgba(255, 255, 255, 0.04));
    border-bottom: 1px solid var(--fp-border, rgba(255, 255, 255, 0.06));
  }

  .terminal-dots {
    display: flex;
    gap: 4px;
  }

  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
  }
  .dot-red { background: #ef4444; }
  .dot-yellow { background: #f59e0b; }
  .dot-green { background: #10b981; }

  .terminal-title {
    font-size: 10px;
    color: var(--fp-text-muted, #94a3b8);
    font-family: monospace;
  }

  .live-dot-pulse {
    font-size: 9px;
    font-weight: 800;
    color: var(--fp-green, #10b981);
    animation: pulse 1s infinite alternate;
  }

  @keyframes pulse {
    0% { opacity: 0.5; }
    100% { opacity: 1; }
  }

  .terminal-content {
    padding: 8px 10px;
    height: 110px;
    overflow-y: auto;
    font-family: monospace;
    font-size: 11px;
    color: var(--fp-text, #cbd5e1);
    display: flex;
    flex-direction: column;
    gap: 3px;
    line-height: 1.4;
  }

  .terminal-row {
    word-break: break-all;
    white-space: pre-wrap;
  }

  .terminal-row.err-row {
    color: var(--fp-red, #f87171);
  }

  /* PHASE 3: Success Styles */
  .success-panel {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .success-celebration-badge {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    padding: 10px 0 6px 0;
  }

  .celebration-circle {
    width: 50px;
    height: 50px;
    border-radius: 50%;
    background: rgba(22, 163, 74, 0.16);
    border: 2px solid var(--fp-green, #10b981);
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--fp-green, #10b981);
    box-shadow: 0 0 24px rgba(22, 163, 74, 0.28);
    margin-bottom: 10px;
  }

  .success-headline {
    margin: 0;
    font-size: 17px;
    font-weight: 800;
    color: var(--fp-text-strong, #f8fafc);
  }

  .success-sub {
    margin: 4px 0 0 0;
    font-size: 12px;
    color: var(--fp-text-muted, #94a3b8);
    max-width: 440px;
  }

  .success-specs-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }

  .spec-card {
    background: var(--fp-surface, rgba(255, 255, 255, 0.03));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    border-radius: 8px;
    padding: 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .spec-label {
    font-size: 11px;
    color: var(--fp-text-muted, #94a3b8);
  }

  .spec-val-bold {
    font-size: 14px;
    font-weight: 700;
    font-family: monospace;
  }

  .text-cyan { color: var(--fp-cyan, #38bdf8); }
  .text-emerald { color: var(--fp-green, #10b981); }

  .spec-val-code {
    font-size: 11px;
    font-family: monospace;
    color: var(--fp-text, #e2e8f0);
    word-break: break-all;
  }

  .spec-val {
    font-size: 13px;
    color: var(--fp-text, #e2e8f0);
  }

  .cinema-recommendation-note {
    background: rgba(22, 163, 74, 0.1);
    border: 1px solid var(--fp-format-success-border);
    border-radius: 8px;
    padding: 10px 12px;
    font-size: 12px;
    color: var(--fp-green, #a7f3d0);
    line-height: 1.45;
  }

  /* PHASE 4: Error Styles */
  .error-panel {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .error-callout-box {
    display: flex;
    gap: 12px;
    background: rgba(220, 38, 38, 0.1);
    border: 1px solid var(--fp-format-danger-border);
    border-radius: 8px;
    padding: 12px;
    align-items: flex-start;
  }

  .error-icon-box {
    font-size: 20px;
    flex-shrink: 0;
  }

  .error-text-wrap {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .error-title-bold {
    font-size: 13px;
    font-weight: 700;
    color: var(--fp-red, #fca5a5);
  }

  .error-msg-body {
    font-size: 12px;
    color: var(--fp-text, #fee2e2);
    line-height: 1.4;
  }

  .error-troubleshooting-card {
    background: var(--fp-surface, rgba(255, 255, 255, 0.03));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    border-radius: 8px;
    padding: 12px;
    font-size: 12px;
    color: var(--fp-text, #cbd5e1);
  }

  .troubleshoot-title {
    font-weight: 700;
    color: var(--fp-text-strong, #f1f5f9);
    margin-bottom: 6px;
  }

  .troubleshoot-list {
    margin: 0;
    padding-left: 18px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 11px;
    color: var(--fp-text-muted, #94a3b8);
  }
  .troubleshoot-list strong {
    color: var(--fp-text-strong, #e2e8f0);
  }

  /* Modal Footer */
  .modal-footer {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 10px;
    padding: 14px 20px;
    border-top: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    background: var(--fp-surface2, rgba(0, 0, 0, 0.35));
  }

  .btn-cancel {
    background: var(--fp-surface, rgba(255, 255, 255, 0.07));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.12));
    color: var(--fp-text, #cbd5e1);
    font-size: 13px;
    font-weight: 600;
    padding: 8px 16px;
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.15s;
  }
  .btn-cancel:hover {
    background: var(--fp-surface2, rgba(255, 255, 255, 0.12));
    color: var(--fp-text-strong, #fff);
  }

  .btn-format-confirm {
    background: #ef4444;
    border: none;
    color: #fff;
    font-size: 13px;
    font-weight: 700;
    padding: 8px 18px;
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.15s;
    box-shadow: 0 2px 10px rgba(239, 68, 68, 0.3);
  }
  .btn-format-confirm:hover:not(:disabled) {
    background: #dc2626;
    box-shadow: 0 4px 14px rgba(239, 68, 68, 0.4);
  }
  .btn-format-confirm:disabled {
    background: rgba(239, 68, 68, 0.25);
    color: rgba(255, 255, 255, 0.5);
    cursor: not-allowed;
    box-shadow: none;
  }

  .formatting-footer-status {
    font-size: 12px;
    color: var(--fp-yellow, #f59e0b);
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .pulse-amber {
    animation: pulse 0.8s infinite alternate;
  }

  .btn-finder {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: rgba(8, 145, 178, 0.14);
    border: 1px solid var(--fp-format-progress-border);
    color: var(--fp-cyan, #38bdf8);
    font-size: 13px;
    font-weight: 600;
    padding: 8px 14px;
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.15s;
  }
  .btn-finder:hover {
    background: var(--fp-cyan, #0891b2);
    color: #fff;
  }

  .btn-benchmark-fast {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: linear-gradient(135deg, #059669, #10b981);
    border: none;
    color: #fff;
    font-size: 13px;
    font-weight: 700;
    padding: 8px 16px;
    border-radius: 6px;
    cursor: pointer;
    box-shadow: 0 2px 10px rgba(16, 185, 129, 0.3);
    transition: all 0.15s;
  }
  .btn-benchmark-fast:hover {
    box-shadow: 0 4px 14px rgba(16, 185, 129, 0.45);
    transform: translateY(-1px);
  }

  .btn-done {
    background: var(--fp-surface, rgba(255, 255, 255, 0.1));
    border: 1px solid var(--fp-border-highlight, rgba(255, 255, 255, 0.18));
    color: var(--fp-text-strong, #f8fafc);
    font-size: 13px;
    font-weight: 600;
    padding: 8px 16px;
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.15s;
  }
  .btn-done:hover {
    background: var(--fp-surface2, rgba(255, 255, 255, 0.2));
  }

  .btn-retry {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: #ef4444;
    border: none;
    color: #fff;
    font-size: 13px;
    font-weight: 700;
    padding: 8px 16px;
    border-radius: 6px;
    cursor: pointer;
  }

  /* Verified Speed Hero Card */
  .verified-speed-hero-card {
    background: var(--fp-surface, rgba(15, 23, 42, 0.9));
    border: 1px solid var(--fp-format-success-border);
    border-radius: 12px;
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    box-shadow: var(--fp-shadow-card);
  }

  .verified-speed-badge-top {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11px;
    font-weight: 800;
    letter-spacing: 0.06em;
    color: var(--fp-green, #34d399);
  }

  .verified-pulse {
    color: var(--fp-green, #10b981);
    font-size: 14px;
    animation: pulse 1s infinite alternate;
  }

  .verified-speed-stats-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }

  .speed-gauge-card {
    background: var(--fp-surface2, rgba(0, 0, 0, 0.3));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    border-radius: 10px;
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .speed-gauge-card.read-gauge {
    border-left: 3px solid var(--fp-cyan, #38bdf8);
  }

  .speed-gauge-card.write-gauge {
    border-left: 3px solid var(--fp-green, #34d399);
  }

  .gauge-label {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    color: var(--fp-text-muted, #94a3b8);
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .gauge-value {
    font-size: 24px;
    font-weight: 800;
    letter-spacing: -0.02em;
    font-variant-numeric: tabular-nums;
  }

  .gauge-value small {
    font-size: 13px;
    font-weight: 600;
    color: var(--fp-text-muted, #94a3b8);
  }

  .gauge-sub {
    font-size: 10.5px;
    color: var(--fp-text, #cbd5e1);
    line-height: 1.3;
  }

  .verified-submetrics-row {
    display: flex;
    gap: 16px;
    flex-wrap: wrap;
    background: var(--fp-surface2, rgba(0, 0, 0, 0.2));
    padding: 6px 12px;
    border-radius: 6px;
    font-size: 11px;
    color: var(--fp-text, #cbd5e1);
  }

  .submetric-item strong {
    color: var(--fp-text-strong, #f1f5f9);
  }

  .plain-english-speed-explainer {
    font-size: 11.5px;
    color: var(--fp-text, #cbd5e1);
    background: rgba(8, 145, 178, 0.08);
    border-left: 3px solid var(--fp-cyan, #38bdf8);
    padding: 8px 10px;
    border-radius: 0 6px 6px 0;
    line-height: 1.45;
  }

  .evo-header-tag-pill {
    font-size: 10px;
    font-weight: 800;
    color: var(--fp-green, #10b981);
    background: rgba(22, 163, 74, 0.16);
    border: 1px solid var(--fp-format-success-border);
    padding: 2px 8px;
    border-radius: 4px;
    margin-left: auto;
  }

  .evo-modal-title-row {
    padding-bottom: 4px;
  }

  .evo-modal-title {
    font-size: 13.5px;
    font-weight: 800;
    color: var(--fp-text-strong, #f8fafc);
    margin: 0;
  }

  .modal-evo-grid {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    gap: 10px;
    background: var(--fp-surface2, rgba(0, 0, 0, 0.4));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    border-radius: 8px;
    padding: 10px 12px;
    align-items: center;
  }

  .modal-evo-col {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .modal-evo-tag {
    font-size: 9.5px;
    font-weight: 700;
    color: var(--fp-text-muted, #94a3b8);
    letter-spacing: 0.04em;
    text-transform: uppercase;
  }

  .modal-evo-cluster {
    font-size: 14px;
    font-weight: 800;
    color: var(--fp-text-strong, #f1f5f9);
  }

  .modal-evo-stat {
    display: flex;
    justify-content: space-between;
    font-size: 11px;
    color: var(--fp-text, #cbd5e1);
  }

  .modal-evo-lbl {
    color: var(--fp-text-muted, #94a3b8);
  }

  .modal-evo-val {
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }

  .modal-evo-arrow-col {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 4px;
    padding: 0 4px;
  }

  .modal-evo-glyph {
    font-size: 18px;
    color: var(--fp-cyan, #38bdf8);
  }

  .modal-evo-net-badge {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 3px 8px;
    border-radius: 6px;
    text-align: center;
  }

  .modal-evo-net-badge.gain {
    background: rgba(22, 163, 74, 0.18);
    border: 1px solid var(--fp-format-success-border);
    color: var(--fp-green, #34d399);
  }

  .modal-evo-net-badge.neutral {
    background: rgba(8, 145, 178, 0.14);
    border: 1px solid var(--fp-format-progress-border);
    color: var(--fp-cyan, #38bdf8);
  }

  .net-bold {
    font-size: 13px;
    font-weight: 800;
    line-height: 1.1;
  }

  .modal-evo-net-badge small {
    font-size: 8.5px;
    text-transform: uppercase;
    letter-spacing: 0.03em;
    opacity: 0.85;
  }
</style>
