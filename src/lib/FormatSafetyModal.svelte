<script lang="ts">
  import { capabilities } from "./capabilities";
  import { onMount, onDestroy } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import type { Volume, FormatStageEvent, FormatResult } from "./types";
  import { formatBytes } from "./types";
  import Icon from "./ui/Icon.svelte";
  import PermissionExplainer from "./ui/PermissionExplainer.svelte";

  import { CAMERA_PRESETS, STAGES, sanitizeLabel, guessDeviceNode, matchesConfirmation, getScoreboardEvolution } from "./format-safety-modal/helpers";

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
  const scoreboardEvolution = $derived(getScoreboardEvolution(
    formatResult, preFormatClusterKb, preFormatWriteMbS, preFormatReadMbS,
  ));

  // Retain active volume so momentary unmounts during reformat do not dismiss the modal
  let activeVolume = $state<Volume | null>(null);
  $effect(() => {
    if (volume) {
      activeVolume = volume;
    }
  });

  const displayVolume = $derived(volume || activeVolume);
  const verifiedDeviceNode = $derived(guessDeviceNode(displayVolume));
  const targetName = $derived(displayVolume?.name || "EXTERNAL DRIVE");
  const isMatch = $derived(matchesConfirmation(typedConfirm, targetName));
  // Mandatory Triple-Check Confirmation + Verified /dev/diskXsY Partition Node
  const canFormat = $derived(
    verifiedDeviceNode !== null &&
    acknowledgeWipe &&
    acknowledgePermanent &&
    isMatch &&
    countdown === 0
  );
  const canConfirm = $derived(canFormat);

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
                <div class="error-msg-body" role="alert">{formatError || "An unexpected error occurred during formatting."}</div>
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

<style lang="postcss">
  @import "./format-safety-modal/formatSafetyModal.css";
</style>
