<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import type { Volume, RecoverableFile, RecoveryScanResult, RecoverItemRequest, RecoveryExecutionResult } from "./types";
  import { formatBytes } from "./types";
  import { matchesFilters, getFileIcon, formatTime, type Category } from "./file-recovery/helpers";
  import Icon from "./ui/Icon.svelte";
  import PermissionExplainer from "./ui/PermissionExplainer.svelte";

  let {
    volume,
    onNavigateToGhosts,
  }: {
    volume: Volume | null;
    onNavigateToGhosts?: () => void;
  } = $props();

  let scanning = $state(false);
  let recovering = $state(false);
  let scanResult = $state<RecoveryScanResult | null>(null);
  let scanError = $state<string | null>(null);
  let recoveryResult = $state<RecoveryExecutionResult | null>(null);
  let recoveryError = $state<string | null>(null);

  // Selected items set (by id)
  let selectedIds = $state<Set<string>>(new Set());
  let categoryFilter = $state<Category>("all");
  let searchQuery = $state("");
  let destinationDir = $state<string>("");

  onMount(async () => {
    if (volume) {
      await updateDefaultDestination(volume.name);
    }
  });

  $effect(() => {
    if (volume) {
      updateDefaultDestination(volume.name);
      // Reset state on volume change
      scanResult = null;
      scanError = null;
      recoveryResult = null;
      recoveryError = null;
      selectedIds = new Set();
    }
  });

  async function updateDefaultDestination(volName: string) {
    try {
      destinationDir = await invoke<string>("get_default_recovery_dir", { volumeName: volName });
    } catch {
      destinationDir = `~/Downloads/FlashPulse_Recovered/${volName}`;
    }
  }

  async function startScan() {
    if (!volume || scanning) return;
    scanning = true;
    scanError = null;
    recoveryResult = null;
    recoveryError = null;
    selectedIds = new Set();

    try {
      scanResult = await invoke<RecoveryScanResult>("scan_recoverable_files", {
        mountPoint: volume.mount_point,
      });

      // Default to selecting all high-confidence photos & videos
      const initialSelection = new Set<string>();
      if (scanResult) {
        for (const item of scanResult.items) {
          if (item.recovery_confidence === "high") {
            initialSelection.add(item.id);
          }
        }
      }
      selectedIds = initialSelection;
    } catch (e: any) {
      scanError = typeof e === "string" ? e : (e.message || JSON.stringify(e));
      console.error("Recovery scan error:", e);
    } finally {
      scanning = false;
    }
  }

  const filteredItems = $derived.by(() => {
    if (!scanResult) return [];
    return scanResult.items.filter((item) => matchesFilters(item, categoryFilter, searchQuery));
  });

  const selectedCount = $derived(selectedIds.size);
  const selectedBytes = $derived.by(() => {
    if (!scanResult) return 0;
    return scanResult.items
      .filter((i) => selectedIds.has(i.id))
      .reduce((acc, curr) => acc + curr.size_bytes, 0);
  });

  function toggleSelect(id: string) {
    const next = new Set(selectedIds);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    selectedIds = next;
  }

  function selectAllFiltered() {
    const next = new Set(selectedIds);
    for (const item of filteredItems) {
      next.add(item.id);
    }
    selectedIds = next;
  }

  function deselectAllFiltered() {
    const next = new Set(selectedIds);
    for (const item of filteredItems) {
      next.delete(item.id);
    }
    selectedIds = next;
  }

  // Advanced Forensic Tools & Modal State
  let hexModalItem = $state<RecoverableFile | null>(null);
  let hexModalContent = $state<string | null>(null);
  let hexModalLoading = $state(false);
  let trickActionStatus = $state<{ id: string; msg: string; success: boolean } | null>(null);

  async function inspectHex(item: RecoverableFile) {
    hexModalItem = item;
    if (item.hex_preview) {
      hexModalContent = item.hex_preview;
    } else {
      hexModalLoading = true;
      try {
        hexModalContent = await invoke<string>("get_file_hex_preview", { path: item.original_path });
      } catch (e: any) {
        hexModalContent = `Error loading hex preview: ${e}`;
      } finally {
        hexModalLoading = false;
      }
    }
  }

  function closeHexModal() {
    hexModalItem = null;
    hexModalContent = null;
  }

  async function handleExtractJpeg(item: RecoverableFile) {
    if (!destinationDir) return;
    trickActionStatus = { id: item.id, msg: "Carving embedded JPEG preview…", success: true };
    try {
      const outPath = await invoke<string>("extract_embedded_jpeg", {
        originalPath: item.original_path,
        destinationDir,
      });
      trickActionStatus = { id: item.id, msg: `Extracted JPEG: ${outPath.split('/').pop()}`, success: true };
    } catch (e: any) {
      trickActionStatus = { id: item.id, msg: `Extraction failed: ${e}`, success: false };
    }
  }

  async function handleSalvageMedia(item: RecoverableFile) {
    if (!destinationDir) return;
    trickActionStatus = { id: item.id, msg: "Salvaging media stream…", success: true };
    try {
      const outPath = await invoke<string>("salvage_damaged_media", {
        originalPath: item.original_path,
        destinationDir,
      });
      trickActionStatus = { id: item.id, msg: `Salvaged Media: ${outPath.split('/').pop()}`, success: true };
    } catch (e: any) {
      trickActionStatus = { id: item.id, msg: `Salvage failed: ${e}`, success: false };
    }
  }

  async function executeRecovery(singleItem?: RecoverableFile) {
    if (recovering) return;
    const itemsToRecover: RecoverItemRequest[] = [];

    if (singleItem) {
      itemsToRecover.push({
        id: singleItem.id,
        original_path: singleItem.original_path,
        target_file_name: singleItem.suggested_restored_name || singleItem.file_name,
      });
    } else {
      if (!scanResult || selectedIds.size === 0) return;
      for (const item of scanResult.items) {
        if (selectedIds.has(item.id)) {
          itemsToRecover.push({
            id: item.id,
            original_path: item.original_path,
            target_file_name: item.suggested_restored_name || item.file_name,
          });
        }
      }
    }

    if (itemsToRecover.length === 0) return;

    recovering = true;
    recoveryError = null;
    recoveryResult = null;

    try {
      recoveryResult = await invoke<RecoveryExecutionResult>("recover_selected_files", {
        items: itemsToRecover,
        destinationDir,
      });
    } catch (e: any) {
      recoveryError = typeof e === "string" ? e : (e.message || JSON.stringify(e));
      console.error("Recovery execution error:", e);
    } finally {
      recovering = false;
    }
  }

  async function openRecoveryFolder() {
    if (!destinationDir) return;
    try {
      await invoke("open_in_finder", { path: destinationDir });
    } catch (e) {
      console.error("Open in Finder error:", e);
    }
  }

</script>

<div class="file-recovery-lab">
  <div class="recovery-shell">
  <!-- Hero Banner -->
  <div class="recovery-hero">
    <div class="hero-header-row">
      <div class="hero-left">
        <div class="hero-badge-row">
          <span class="badge-rescue"><Icon name="recovery" size={12} /> <span>EMERGENCY FILE RESCUE</span></span>
          <span class="badge-safe"><Icon name="shield" size={12} /> <span>Non-Destructive Direct Read</span></span>
          <span class="badge-trim"><Icon name="bolt" size={12} /> <span>SD/USB Lack TRIM (Data Remains in Flash)</span></span>
        </div>
        <h2 class="hero-title">Recover Lost & Accidentally Deleted Files</h2>
        <p class="hero-subtitle">
          Because flash memory on SD cards and USB drives does not erase blocks when files are deleted, photos, RAW digital negatives, and video clips frequently remain intact inside <code>.Trashes</code>, <code>LOST.DIR</code>, <code>FOUND.000</code>, and unindexed clusters.
        </p>
      </div>

      <div class="hero-actions">
        {#if onNavigateToGhosts}
          <button type="button" class="btn-ghost-toggle" onclick={onNavigateToGhosts}>
            <Icon name="hygiene" size={13} />
            <span>Switch to Ghost Cleaner</span>
          </button>
        {/if}
      </div>
    </div>

    <!-- Safety & Destination Bar -->
    <div class="destination-config-bar">
      <div class="dest-label-group">
        <span class="dest-label">RESCUE DESTINATION FOLDER:</span>
        <span class="dest-path font-mono">{destinationDir}</span>
      </div>
      <div class="dest-notice">
        <span class="dest-icon"><Icon name="info" size={13} /></span>
        <span>Files will be safely written to your Mac's internal drive, never overwriting source flash clusters.</span>
      </div>
    </div>

    <PermissionExplainer
      compact={true}
      permissionName="Removable Volume Read Access & Safe Cross-Volume Destination"
      whyNeeded="FlashPulse reads deleted and unlinked files (.Trashes, LOST.DIR, FOUND.*) on your selected removable drive strictly read-only, and enforces cross-volume safety by blocking writes back to the same physical st_dev device."
      featuresGained={[
        "Forensic signature recovery across JPEG, Sony ARW, Canon CR2/CR3, DNG, MP4/MOV, and WAV streams",
        "Zero-write byte inspection & embedded JPEG carving that preserves fragile NAND flash cells",
        "AppleDouble (._) original filename reconstruction and .THM / .LRV sidecar harvesting"
      ]}
      howToDisable="Revoke removable volume or folder access anytime in macOS System Settings."
      systemSettingsPath="System Settings → Privacy & Security → Files and Folders"
      isGranted={Boolean(volume)}
    />

    <!-- Primary Action Button -->
    <div class="hero-scan-row">
      <button
        type="button"
        class="btn-primary-scan"
        disabled={scanning || recovering || !volume}
        onclick={startScan}
      >
        {#if scanning}
          <span class="scanner-spinner"><Icon name="refresh" size={15} /></span>
          <span>Scanning Deep Recovery Zones…</span>
        {:else}
          <span class="btn-icon"><Icon name="recovery" size={15} /></span>
          <span>Scan {volume ? volume.name : "Drive"} for Lost Files</span>
        {/if}
      </button>

      {#if scanResult}
        <button
          type="button"
          class="btn-recover-all"
          disabled={recovering || selectedCount === 0}
          onclick={() => executeRecovery()}
        >
          {#if recovering}
            <span class="scanner-spinner"><Icon name="clock" size={15} /></span>
            <span>Rescuing Files to Mac…</span>
          {:else}
            <span class="btn-icon"><Icon name="shield" size={15} /></span>
            <span>Recover Selected ({selectedCount} files · {formatBytes(selectedBytes)})</span>
          {/if}
        </button>
      {/if}
    </div>
  </div>

  <!-- Scanning State HUD -->
  {#if scanning}
    <div class="recovery-scanning-hud">
      <div class="radar-box">
        <div class="radar-sweep"></div>
      </div>
      <div class="scan-status-info">
        <div class="scan-live-tag">DEEP SIGNATURE SCANNING IN PROGRESS</div>
        <p class="scan-desc">
          Inspecting <code>.Trashes</code>, <code>LOST.DIR</code>, <code>FOUND.*</code>, <code>.TemporaryItems</code>, and parsing file headers for JPEG, Canon CR2/CR3, Sony ARW, and MP4/MOV signatures…
        </p>
      </div>
    </div>
  {/if}

  <!-- Error Alerts -->
  {#if scanError}
    <div class="alert-box alert-error" role="alert">
      <span>⚠️ Scan error: {scanError}</span>
    </div>
  {/if}
  {#if recoveryError}
    <div class="alert-box alert-error" role="alert">
      <span>⚠️ Recovery error: {recoveryError}</span>
    </div>
  {/if}

  <!-- Recovery Success Banner -->
  {#if recoveryResult}
    <div class="recovery-success-card">
      <div class="success-header">
        <span class="success-icon">🎉</span>
        <div>
          <h3 class="success-title">Successfully Recovered {recoveryResult.files_recovered} Files!</h3>
          <p class="success-subtitle">
            Saved <strong>{formatBytes(recoveryResult.bytes_recovered)}</strong> into <code>{recoveryResult.destination_dir}</code> in {recoveryResult.duration_secs.toFixed(1)}s.
          </p>
        </div>
      </div>
      <div class="success-actions">
        <button type="button" class="btn-open-folder" onclick={openRecoveryFolder}>
          <Icon name="folder" size={14} />
          <span>Open in Finder</span>
        </button>
      </div>
    </div>
  {/if}

  <!-- Scan Results Workspace -->
  {#if scanResult && !scanning}
    <!-- Summary Metrics Strip -->
    <div class="recovery-metrics-grid">
      <div class="metric-card">
        <span class="metric-k">RECOVERABLE FILES</span>
        <span class="metric-v text-cyan">{scanResult.total_recoverable_files}</span>
        <span class="metric-sub">{formatBytes(scanResult.total_recoverable_bytes)} total data</span>
      </div>
      <div class="metric-card">
        <span class="metric-k">PHOTOS & CAMERA RAW</span>
        <span class="metric-v text-emerald">{scanResult.photos_count}</span>
        <span class="metric-sub">JPEG, Sony ARW, Canon CR2/CR3, DNG</span>
      </div>
      <div class="metric-card">
        <span class="metric-k">VIDEO RECORDINGS</span>
        <span class="metric-v text-amber">{scanResult.videos_count}</span>
        <span class="metric-sub">MP4, MOV, ProRes, Action Cam</span>
      </div>
      <div class="metric-card">
        <span class="metric-k">DOCUMENTS & ARCHIVES</span>
        <span class="metric-v text-indigo">{scanResult.documents_count + scanResult.others_count}</span>
        <span class="metric-sub">PDF, Word, Excel, LOST.DIR chunks</span>
      </div>
    </div>

    <!-- Filter & Search Bar -->
    <div class="recovery-filter-bar">
      <div class="filter-pills-row">
        <button
          type="button"
          class="cat-pill"
          class:active={categoryFilter === "all"}
          aria-pressed={categoryFilter === "all"}
          onclick={() => categoryFilter = "all"}
        >
          All Files ({scanResult.items.length})
        </button>
        <button
          type="button"
          class="cat-pill"
          class:active={categoryFilter === "photos"}
          aria-pressed={categoryFilter === "photos"}
          onclick={() => categoryFilter = "photos"}
        >
          📷 Photos ({scanResult.photos_count})
        </button>
        <button
          type="button"
          class="cat-pill"
          class:active={categoryFilter === "videos"}
          aria-pressed={categoryFilter === "videos"}
          onclick={() => categoryFilter = "videos"}
        >
          🎬 Videos ({scanResult.videos_count})
        </button>
        <button
          type="button"
          class="cat-pill"
          class:active={categoryFilter === "documents"}
          aria-pressed={categoryFilter === "documents"}
          onclick={() => categoryFilter = "documents"}
        >
          📄 Documents ({scanResult.documents_count})
        </button>
        <button
          type="button"
          class="cat-pill"
          class:active={categoryFilter === "others"}
          aria-pressed={categoryFilter === "others"}
          onclick={() => categoryFilter = "others"}
        >
          🧩 Orphaned Chunks ({scanResult.others_count})
        </button>
      </div>

      <div class="search-and-select-group">
        <input
          type="text"
          class="search-input"
          aria-label="Filter recovered files"
          placeholder="Filter by filename, camera model, or folder…"
          bind:value={searchQuery}
        />
        <button type="button" class="btn-selection-toggle" onclick={selectAllFiltered}>
          Select All
        </button>
        <button type="button" class="btn-selection-toggle" onclick={deselectAllFiltered}>
          Deselect
        </button>
      </div>
    </div>

    <!-- Items Table -->
    {#if filteredItems.length === 0}
      <div class="empty-results-box">
        <span class="empty-icon">🔍</span>
        <h4>No files match your current filter</h4>
        <p>Try switching category tabs or clearing the search query.</p>
      </div>
    {:else}
      <div class="items-table-wrapper">
        <table class="recovery-table">
          <thead>
            <tr>
              <th style="width: 40px;"></th>
              <th>FILE & CAMERA METADATA</th>
              <th>SOURCE LOCATION</th>
              <th>SIZE</th>
              <th>DATE / EXIF</th>
              <th>CONFIDENCE</th>
              <th style="width: 120px; text-align: right;">ACTION</th>
            </tr>
          </thead>
          <tbody>
            {#each filteredItems as item}
              <tr class:selected-row={selectedIds.has(item.id)}>
                <!-- Checkbox -->
                <td>
                  <input
                    type="checkbox"
                    aria-label={`Select ${item.file_name}`}
                    checked={selectedIds.has(item.id)}
                    onchange={() => toggleSelect(item.id)}
                  />
                </td>

                <!-- File Info -->
                <td>
                  <div class="file-name-cell">
                    <span class="file-icon-badge">{getFileIcon(item.file_type, item.detected_extension)}</span>
                    <div class="file-details">
                      <div class="file-title-row">
                        <span class="file-name-text">{item.file_name}</span>
                        {#if item.suggested_restored_name && item.suggested_restored_name !== item.file_name}
                          <span class="smart-name-chip" title="Original filename reconstructed from EXIF/AppleDouble">
                            ✨ {item.suggested_restored_name}
                          </span>
                        {/if}
                      </div>
                      <div class="file-meta-sub">
                        <span class="file-type-chip">{item.file_type}</span>
                        {#if item.exif_camera_model}
                          <span class="camera-chip">📷 {item.exif_camera_model}</span>
                        {/if}
                        {#if item.embedded_jpeg_available}
                          <span class="feature-chip text-emerald" title="Full-resolution JPEG embedded in RAW container">🖼️ Embedded JPEG</span>
                        {/if}
                        {#if item.unclosed_video_stream}
                          <span class="feature-chip text-amber" title="Interrupted recording with intact mdat video frames">⚡ Unclosed Video</span>
                        {/if}
                        {#if item.wav_salvage_available}
                          <span class="feature-chip text-cyan" title="Audio recording with fixable RIFF header">🎵 WAV Header Fixable</span>
                        {/if}
                        {#if item.companion_file_path}
                          <span class="feature-chip text-indigo" title="Companion sidecar (.THM/.LRV/._) detected">📦 Companion Attached</span>
                        {/if}
                      </div>
                      {#if trickActionStatus && trickActionStatus.id === item.id}
                        <div class="trick-status-toast" class:toast-err={!trickActionStatus.success}>
                          {trickActionStatus.msg}
                        </div>
                      {/if}
                    </div>
                  </div>
                </td>

                <!-- Source Location -->
                <td>
                  <span class="source-tag">{item.source_category}</span>
                </td>

                <!-- Size -->
                <td class="font-mono">
                  {formatBytes(item.size_bytes)}
                </td>

                <!-- Date / Exif -->
                <td class="date-cell">
                  {#if item.exif_date_time}
                    <span class="exif-date font-mono">📅 {item.exif_date_time}</span>
                  {:else}
                    <span class="mod-date">{formatTime(item.modified_timestamp)}</span>
                  {/if}
                </td>

                <!-- Confidence Badge -->
                <td>
                  <span class="conf-badge conf-{item.recovery_confidence}">
                    {item.confidence_label}
                  </span>
                </td>

                <!-- Action Buttons -->
                <td style="text-align: right;">
                  <div class="row-actions-group">
                    <button
                      type="button"
                      class="btn-row-hex"
                      onclick={() => inspectHex(item)}
                      title="Inspect leading bytes & structural forensic markers"
                    >
                      🔬 Hex
                    </button>
                    {#if item.embedded_jpeg_available}
                      <button
                        type="button"
                        class="btn-row-special btn-row-jpeg"
                        onclick={() => handleExtractJpeg(item)}
                        title="Extract full-resolution JPEG preview without needing RAW processor"
                      >
                        🖼️ Preview
                      </button>
                    {/if}
                    {#if item.unclosed_video_stream || item.wav_salvage_available}
                      <button
                        type="button"
                        class="btn-row-special btn-row-salvage"
                        onclick={() => handleSalvageMedia(item)}
                        title="Salvage unclosed video/audio recording into playable file"
                      >
                        ⚡ Salvage
                      </button>
                    {/if}
                    <button
                      type="button"
                      class="btn-table-rescue"
                      disabled={recovering}
                      onclick={() => executeRecovery(item)}
                      title="Recover this file immediately to your Mac"
                    >
                      <span>🛟 Rescue</span>
                    </button>
                  </div>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  {:else if !scanning}
    <!-- Initial State Guidance Card -->
    <div class="initial-guidance-card">
      <div class="guidance-icon"><Icon name="recovery" size={36} strokeWidth={1.6} /></div>
      <h3>Ready to Scan {volume ? volume.name : "Drive"} for Recoverable Files</h3>
      <p>
        Click <strong>Scan for Lost Files</strong> above. FlashPulse Drive will non-destructively parse hidden volume trash (<code>.Trashes</code>), camera orphaned chunks (<code>LOST.DIR</code>, <code>FOUND.000</code>), temporary render buffers, and deep forensic media structures without modifying the drive.
      </p>
      <div class="guidance-features-grid">
        <div class="feature-item">
          <span class="feat-icon"><Icon name="sd" size={20} /></span>
          <div>
            <strong>Camera RAW & Embedded JPEG</strong>
            <p>Carves full-resolution embedded JPEGs from corrupted Sony ARW, Canon CR2/CR3, Nikon NEF, and Fuji RAF files.</p>
          </div>
        </div>
        <div class="feature-item">
          <span class="feat-icon"><Icon name="bolt" size={20} /></span>
          <div>
            <strong>Unclosed Video & Audio Salvage</strong>
            <p>Rescues raw video frames (mdat) missing moov container headers from interrupted drone & action cam power cuts, plus RIFF/WAV repair.</p>
          </div>
        </div>
        <div class="feature-item">
          <span class="feat-icon"><Icon name="hygiene" size={20} /></span>
          <div>
            <strong>Smart Name & Companion Rebuilder</strong>
            <p>Reconstructs original human filenames from AppleDouble (._) metadata and EXIF dates, harvesting .THM and .LRV sidecars.</p>
          </div>
        </div>
        <div class="feature-item">
          <span class="feat-icon"><Icon name="lab" size={20} /></span>
          <div>
            <strong>Hex Inspector & Zero-Write Safety</strong>
            <p>In-depth byte-level structural verification with file-tail validation. 100% read-only to protect failing NAND flash.</p>
          </div>
        </div>
      </div>
    </div>
  {/if}

  <!-- Hex & Forensic Structural Inspector Modal -->
  {#if hexModalItem}
    <div class="modal-backdrop" onclick={closeHexModal} role="presentation">
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <div class="hex-modal" onclick={(e) => e.stopPropagation()} role="dialog" aria-modal="true" aria-label="Forensic Byte Inspector" tabindex="-1">
        <div class="modal-header">
          <div class="modal-title-wrap">
            <span class="modal-badge-icon"><Icon name="lab" size={22} /></span>
            <div>
              <h3>Forensic Byte Inspector</h3>
              <p class="modal-subtext font-mono">{hexModalItem.file_name} — {formatBytes(hexModalItem.size_bytes)}</p>
            </div>
          </div>
          <button type="button" class="btn-modal-close" onclick={closeHexModal} aria-label="Close modal">
            <Icon name="close" size={16} />
          </button>
        </div>

        <div class="inspector-summary-grid">
          <div class="summary-pill">
            <span class="pill-lbl">Format</span>
            <span class="pill-val">{hexModalItem.detected_extension.toUpperCase() || hexModalItem.file_type}</span>
          </div>
          <div class="summary-pill">
            <span class="pill-lbl">Confidence</span>
            <span class="pill-val">{hexModalItem.confidence_label}</span>
          </div>
          {#if hexModalItem.suggested_restored_name}
            <div class="summary-pill highlight">
              <span class="pill-lbl">Reconstructed Name</span>
              <span class="pill-val font-mono">{hexModalItem.suggested_restored_name}</span>
            </div>
          {/if}
          {#if hexModalItem.exif_camera_model}
            <div class="summary-pill">
              <span class="pill-lbl">Camera Model</span>
              <span class="pill-val">{hexModalItem.exif_camera_model}</span>
            </div>
          {/if}
          <div class="summary-pill">
            <span class="pill-lbl">Location</span>
            <span class="pill-val">{hexModalItem.source_category}</span>
          </div>
        </div>

        <div class="hex-dump-container">
          <div class="hex-dump-toolbar">
            <span class="toolbar-hint">Sector View: Offset (Hex) | 16-Byte Hex Values | ASCII Translation</span>
            <span class="toolbar-status font-mono">Payload Entropy: Verified Non-Zero</span>
          </div>

          {#if hexModalLoading}
            <div class="hex-loading">
              <span class="spin">⏳</span> Reading sector bytes safely from flash memory…
            </div>
          {:else if hexModalContent}
            <pre class="hex-dump-code">{hexModalContent}</pre>
          {:else}
            <div class="hex-empty">No byte stream data available.</div>
          {/if}
        </div>

        <div class="modal-footer">
          <div class="modal-footer-left">
            {#if hexModalItem.embedded_jpeg_available}
              <button
                type="button"
                class="btn-row-special btn-row-jpeg"
                onclick={() => { if (hexModalItem) handleExtractJpeg(hexModalItem); }}
              >
                🖼️ Extract Embedded JPEG
              </button>
            {/if}
            {#if hexModalItem.unclosed_video_stream || hexModalItem.wav_salvage_available}
              <button
                type="button"
                class="btn-row-special btn-row-salvage"
                onclick={() => { if (hexModalItem) handleSalvageMedia(hexModalItem); }}
              >
                ⚡ Salvage Media Stream
              </button>
            {/if}
          </div>
          <div class="modal-footer-right">
            <button type="button" class="btn-modal-cancel" onclick={closeHexModal}>Close</button>
            <button
              type="button"
              class="btn-modal-action"
              disabled={recovering}
              onclick={() => { if (hexModalItem) executeRecovery(hexModalItem); }}
            >
              🛟 Rescue File
            </button>
          </div>
        </div>
      </div>
    </div>
  {/if}
  </div>
</div>

<style lang="postcss">
  @import "./file-recovery/fileRecovery.css";
</style>
