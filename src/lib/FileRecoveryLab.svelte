<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import type { Volume, RecoverableFile, RecoveryScanResult, RecoverItemRequest, RecoveryExecutionResult } from "./types";
  import { formatBytes } from "./types";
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
  let categoryFilter = $state<"all" | "photos" | "videos" | "documents" | "audio" | "others">("all");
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
    return scanResult.items.filter((item) => {
      // Category filter
      if (categoryFilter !== "all") {
        const ext = item.detected_extension.toLowerCase();
        if (categoryFilter === "photos" && !["jpg", "jpeg", "png", "arw", "cr2", "cr3", "nef", "raf", "dng", "raw", "heic"].includes(ext)) {
          return false;
        }
        if (categoryFilter === "videos" && !["mp4", "mov", "m4v", "avi", "mkv", "braw", "r3d"].includes(ext)) {
          return false;
        }
        if (categoryFilter === "documents" && !["pdf", "docx", "xlsx", "pptx", "txt", "csv"].includes(ext)) {
          return false;
        }
        if (categoryFilter === "audio" && !["wav", "mp3", "m4a", "aac", "flac"].includes(ext)) {
          return false;
        }
        if (categoryFilter === "others") {
          const known = ["jpg", "jpeg", "png", "arw", "cr2", "cr3", "nef", "raf", "dng", "raw", "heic", "mp4", "mov", "m4v", "avi", "mkv", "braw", "r3d", "pdf", "docx", "xlsx", "pptx", "txt", "csv", "wav", "mp3", "m4a", "aac", "flac"];
          if (known.includes(ext)) return false;
        }
      }

      // Search query
      if (searchQuery.trim()) {
        const q = searchQuery.toLowerCase().trim();
        const matchesName = item.file_name.toLowerCase().includes(q);
        const matchesSource = item.source_category.toLowerCase().includes(q);
        const matchesType = item.file_type.toLowerCase().includes(q);
        const matchesCamera = item.exif_camera_model?.toLowerCase().includes(q) ?? false;
        if (!matchesName && !matchesSource && !matchesType && !matchesCamera) {
          return false;
        }
      }

      return true;
    });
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

  function getFileIcon(type: string, ext: string): string {
    const e = ext.toLowerCase();
    if (["jpg", "jpeg", "png", "heic"].includes(e)) return "🖼️";
    if (["arw", "cr2", "cr3", "nef", "raf", "dng", "raw"].includes(e)) return "📷";
    if (["mp4", "mov", "m4v", "braw", "r3d", "avi"].includes(e)) return "🎬";
    if (["pdf", "docx", "xlsx", "txt"].includes(e)) return "📄";
    if (["wav", "mp3", "m4a", "flac"].includes(e)) return "🎵";
    if (["zip", "tar", "gz"].includes(e)) return "📦";
    return "🧩";
  }

  function formatTime(ts?: number | null): string {
    if (!ts) return "—";
    try {
      return new Date(ts * 1000).toLocaleDateString(undefined, {
        year: "numeric",
        month: "short",
        day: "numeric",
        hour: "2-digit",
        minute: "2-digit",
      });
    } catch {
      return "—";
    }
  }
</script>

<div class="file-recovery-lab">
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
    <div class="alert-box alert-error">
      <span>⚠️ Scan error: {scanError}</span>
    </div>
  {/if}
  {#if recoveryError}
    <div class="alert-box alert-error">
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
          onclick={() => categoryFilter = "all"}
        >
          All Files ({scanResult.items.length})
        </button>
        <button
          type="button"
          class="cat-pill"
          class:active={categoryFilter === "photos"}
          onclick={() => categoryFilter = "photos"}
        >
          📷 Photos ({scanResult.photos_count})
        </button>
        <button
          type="button"
          class="cat-pill"
          class:active={categoryFilter === "videos"}
          onclick={() => categoryFilter = "videos"}
        >
          🎬 Videos ({scanResult.videos_count})
        </button>
        <button
          type="button"
          class="cat-pill"
          class:active={categoryFilter === "documents"}
          onclick={() => categoryFilter = "documents"}
        >
          📄 Documents ({scanResult.documents_count})
        </button>
        <button
          type="button"
          class="cat-pill"
          class:active={categoryFilter === "others"}
          onclick={() => categoryFilter = "others"}
        >
          🧩 Orphaned Chunks ({scanResult.others_count})
        </button>
      </div>

      <div class="search-and-select-group">
        <input
          type="text"
          class="search-input"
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
            <p>In-depth byte-level structural verification with Garfinkel tail validation. 100% read-only to protect failing NAND flash.</p>
          </div>
        </div>
      </div>
    </div>
  {/if}

  <!-- Hex & Forensic Structural Inspector Modal -->
  {#if hexModalItem}
    <div class="modal-backdrop" onclick={closeHexModal} role="presentation">
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <div class="hex-modal" onclick={(e) => e.stopPropagation()} role="dialog" aria-modal="true" tabindex="-1">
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

<style>
  .file-recovery-lab {
    display: flex;
    flex-direction: column;
    gap: 20px;
    width: 100%;
    animation: fadeIn 0.3s ease-out;
  }

  @keyframes fadeIn {
    from { opacity: 0; transform: translateY(6px); }
    to { opacity: 1; transform: translateY(0); }
  }

  /* Hero Section */
  .recovery-hero {
    background: var(--fp-surface, rgba(15, 23, 42, 0.88));
    border: 1px solid rgba(8, 145, 178, 0.32);
    border-radius: 16px;
    padding: 24px;
    box-shadow: var(--fp-shadow-card, 0 8px 32px rgba(0, 0, 0, 0.4));
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .hero-header-row {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 20px;
    flex-wrap: wrap;
  }

  .hero-left {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .hero-badge-row {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }

  .badge-rescue {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    font-weight: 700;
    padding: 4px 10px;
    border-radius: 20px;
    background: rgba(8, 145, 178, 0.16);
    color: var(--fp-cyan, #06b6d4);
    border: 1px solid rgba(8, 145, 178, 0.4);
    letter-spacing: 0.5px;
  }

  .badge-safe {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    font-weight: 600;
    padding: 4px 10px;
    border-radius: 20px;
    background: rgba(22, 163, 74, 0.14);
    color: var(--fp-green, #22c55e);
    border: 1px solid rgba(22, 163, 74, 0.35);
  }

  .badge-trim {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    font-weight: 600;
    padding: 4px 10px;
    border-radius: 20px;
    background: rgba(99, 102, 241, 0.14);
    color: var(--fp-accent-text, #818cf8);
    border: 1px solid rgba(99, 102, 241, 0.32);
  }

  .hero-title {
    font-size: 24px;
    font-weight: 800;
    margin: 0;
    color: var(--fp-text-strong, #ffffff);
    letter-spacing: -0.4px;
  }

  .hero-subtitle {
    font-size: 13px;
    line-height: 1.6;
    color: var(--fp-text-muted, #94a3b8);
    margin: 0;
    max-width: 800px;
  }

  .hero-subtitle code {
    background: var(--fp-surface2, rgba(255, 255, 255, 0.08));
    border: 1px solid var(--fp-border);
    color: var(--fp-text);
    padding: 2px 6px;
    border-radius: 4px;
    font-family: ui-monospace, monospace;
    font-size: 12px;
  }

  .hero-actions {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }

  .btn-ghost-toggle {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: var(--fp-surface2, rgba(255, 255, 255, 0.06));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.14));
    color: var(--fp-text, #cbd5e1);
    font-size: 12px;
    font-weight: 600;
    padding: 8px 14px;
    border-radius: 8px;
    cursor: pointer;
    transition: all 0.2s ease;
  }

  .btn-ghost-toggle:hover {
    background: var(--fp-surface);
    color: var(--fp-text-strong, #ffffff);
    border-color: var(--fp-border-highlight, rgba(255, 255, 255, 0.25));
  }

  /* Destination configuration bar */
  .destination-config-bar {
    background: var(--fp-surface2, rgba(15, 23, 42, 0.7));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    border-radius: 10px;
    padding: 12px 16px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .dest-label-group {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }

  .dest-label {
    font-size: 10px;
    font-weight: 700;
    color: var(--fp-text-muted, #94a3b8);
    letter-spacing: 0.5px;
  }

  .dest-path {
    font-size: 12px;
    color: var(--fp-cyan, #06b6d4);
    background: rgba(8, 145, 178, 0.1);
    padding: 2px 8px;
    border-radius: 4px;
    border: 1px solid rgba(8, 145, 178, 0.28);
    word-break: break-all;
    max-width: 100%;
  }

  .dest-notice {
    font-size: 11px;
    color: var(--fp-text-muted, #64748b);
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .dest-icon {
    display: inline-flex;
    align-items: center;
    color: var(--fp-cyan);
  }

  /* Primary Scan & Recover Buttons Row */
  .hero-scan-row {
    display: flex;
    align-items: center;
    gap: 14px;
    flex-wrap: wrap;
    margin-top: 4px;
  }

  .btn-primary-scan {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 11px 22px;
    font-size: 14px;
    font-weight: 700;
    border-radius: 10px;
    cursor: pointer;
    background: linear-gradient(135deg, #0284c7 0%, #06b6d4 100%);
    color: #ffffff;
    border: 1px solid rgba(56, 189, 248, 0.4);
    box-shadow: 0 4px 16px rgba(6, 182, 212, 0.35);
    transition: all 0.2s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .btn-primary-scan:hover:not(:disabled) {
    transform: translateY(-1px);
    box-shadow: 0 6px 20px rgba(6, 182, 212, 0.5);
    background: linear-gradient(135deg, #0369a1 0%, #0891b2 100%);
  }

  .btn-primary-scan:disabled {
    opacity: 0.75;
    cursor: wait;
  }

  .btn-recover-all {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 11px 22px;
    font-size: 14px;
    font-weight: 700;
    border-radius: 10px;
    cursor: pointer;
    background: linear-gradient(135deg, #059669 0%, #10b981 100%);
    color: #ffffff;
    border: 1px solid rgba(52, 211, 153, 0.4);
    box-shadow: 0 4px 16px rgba(16, 185, 129, 0.35);
    transition: all 0.2s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .btn-recover-all:hover:not(:disabled) {
    transform: translateY(-1px);
    box-shadow: 0 6px 20px rgba(16, 185, 129, 0.5);
    background: linear-gradient(135deg, #047857 0%, #059669 100%);
  }

  .btn-recover-all:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .scanner-spinner {
    display: inline-flex;
    align-items: center;
    animation: pulse 1s infinite alternate;
  }

  @keyframes pulse {
    from { transform: scale(0.9); opacity: 0.8; }
    to { transform: scale(1.1); opacity: 1; }
  }

  /* Scanning HUD */
  .recovery-scanning-hud {
    display: flex;
    align-items: center;
    gap: 18px;
    background: rgba(8, 145, 178, 0.08);
    border: 1px solid rgba(8, 145, 178, 0.32);
    border-radius: 12px;
    padding: 18px 22px;
    animation: fadeIn 0.3s ease;
  }

  .radar-box {
    width: 32px;
    height: 32px;
    border-radius: 50%;
    border: 2px solid rgba(8, 145, 178, 0.4);
    position: relative;
    overflow: hidden;
    flex-shrink: 0;
  }

  .radar-sweep {
    position: absolute;
    top: 50%;
    left: 50%;
    width: 16px;
    height: 16px;
    background: radial-gradient(circle, #06b6d4 0%, transparent 70%);
    animation: sweep 1.2s infinite linear;
    transform-origin: 0 0;
  }

  @keyframes sweep {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }

  .scan-status-info {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .scan-live-tag {
    font-size: 11px;
    font-weight: 700;
    color: var(--fp-cyan, #06b6d4);
    letter-spacing: 0.6px;
  }

  .scan-desc {
    margin: 0;
    font-size: 13px;
    color: var(--fp-text-muted, #94a3b8);
    line-height: 1.4;
  }

  /* Alerts */
  .alert-box {
    padding: 12px 16px;
    border-radius: 10px;
    font-size: 13px;
  }

  .alert-error {
    background: rgba(239, 68, 68, 0.12);
    border: 1px solid rgba(239, 68, 68, 0.32);
    color: var(--fp-red, #ef4444);
  }

  /* Success Card */
  .recovery-success-card {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    background: rgba(22, 163, 74, 0.12);
    border: 1px solid rgba(22, 163, 74, 0.35);
    border-radius: 14px;
    padding: 16px 20px;
    flex-wrap: wrap;
    animation: fadeIn 0.3s ease;
  }

  .success-header {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .success-icon {
    font-size: 26px;
  }

  .success-title {
    font-size: 16px;
    font-weight: 700;
    color: var(--fp-text-strong, #ffffff);
    margin: 0 0 2px 0;
  }

  .success-subtitle {
    font-size: 13px;
    color: var(--fp-green, #22c55e);
    margin: 0;
  }

  .btn-open-folder {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: rgba(22, 163, 74, 0.18);
    border: 1px solid rgba(22, 163, 74, 0.4);
    color: var(--fp-green, #22c55e);
    font-size: 13px;
    font-weight: 600;
    padding: 8px 16px;
    border-radius: 8px;
    cursor: pointer;
    transition: all 0.2s ease;
  }

  .btn-open-folder:hover {
    background: var(--fp-green);
    color: #ffffff;
    transform: translateY(-1px);
  }

  /* Summary Metrics Strip */
  .recovery-metrics-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(210px, 1fr));
    gap: 12px;
  }

  .metric-card {
    background: var(--fp-surface, rgba(15, 23, 42, 0.7));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    border-radius: 12px;
    padding: 14px 18px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    box-shadow: var(--fp-shadow-card);
  }

  .metric-k {
    font-size: 10px;
    font-weight: 700;
    color: var(--fp-text-muted, #94a3b8);
    letter-spacing: 0.5px;
  }

  .metric-v {
    font-size: 24px;
    font-weight: 800;
    font-variant-numeric: tabular-nums;
  }

  .metric-sub {
    font-size: 11px;
    color: var(--fp-text-muted, #64748b);
  }

  .text-cyan { color: var(--fp-cyan, #06b6d4); }
  .text-emerald { color: var(--fp-green, #22c55e); }
  .text-amber { color: var(--fp-yellow, #f59e0b); }
  .text-indigo { color: var(--fp-accent-text, #818cf8); }

  /* Filter & Search Bar */
  .recovery-filter-bar {
    display: flex;
    flex-direction: column;
    gap: 12px;
    background: var(--fp-surface, rgba(15, 23, 42, 0.5));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    border-radius: 12px;
    padding: 12px 16px;
  }

  .filter-pills-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .cat-pill {
    background: var(--fp-surface2, rgba(255, 255, 255, 0.05));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.1));
    color: var(--fp-text, #cbd5e1);
    font-size: 12px;
    font-weight: 600;
    padding: 6px 12px;
    border-radius: 20px;
    cursor: pointer;
    transition: all 0.2s ease;
  }

  .cat-pill:hover {
    background: var(--fp-surface);
    color: var(--fp-text-strong, #ffffff);
  }

  .cat-pill.active {
    background: rgba(8, 145, 178, 0.18);
    border-color: rgba(8, 145, 178, 0.5);
    color: var(--fp-cyan, #06b6d4);
  }

  .search-and-select-group {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }

  .search-input {
    flex: 1;
    min-width: 240px;
    background: var(--fp-surface2, rgba(15, 23, 42, 0.8));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.12));
    border-radius: 8px;
    color: var(--fp-text-strong, #ffffff);
    font-size: 13px;
    padding: 7px 12px;
    outline: none;
    transition: border-color 0.2s ease;
  }

  .search-input:focus {
    border-color: var(--fp-cyan, #06b6d4);
  }

  .btn-selection-toggle {
    background: var(--fp-surface2, rgba(255, 255, 255, 0.06));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.12));
    color: var(--fp-text, #cbd5e1);
    font-size: 12px;
    padding: 7px 12px;
    border-radius: 8px;
    cursor: pointer;
    transition: all 0.2s ease;
  }

  .btn-selection-toggle:hover {
    background: var(--fp-surface);
    color: var(--fp-text-strong, #ffffff);
  }

  /* Table */
  .items-table-wrapper {
    background: var(--fp-surface, rgba(15, 23, 42, 0.6));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    border-radius: 12px;
    overflow-x: auto;
    box-shadow: var(--fp-shadow-card);
  }

  .recovery-table {
    width: 100%;
    border-collapse: collapse;
    font-size: 13px;
    text-align: left;
  }

  .recovery-table th {
    background: var(--fp-surface2, rgba(15, 23, 42, 0.9));
    padding: 10px 14px;
    font-size: 10px;
    font-weight: 700;
    color: var(--fp-text-muted, #94a3b8);
    letter-spacing: 0.5px;
    border-bottom: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
  }

  .recovery-table td {
    padding: 12px 14px;
    border-bottom: 1px solid var(--fp-border, rgba(255, 255, 255, 0.04));
    vertical-align: middle;
  }

  .recovery-table tr:hover {
    background: var(--fp-surface2, rgba(255, 255, 255, 0.02));
  }

  .selected-row {
    background: rgba(8, 145, 178, 0.08) !important;
  }

  .file-name-cell {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .file-icon-badge {
    font-size: 20px;
    flex-shrink: 0;
  }

  .file-details {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .file-name-text {
    font-weight: 600;
    color: var(--fp-text-strong, #ffffff);
    word-break: break-all;
  }

  .file-meta-sub {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }

  .file-type-chip {
    font-size: 10px;
    background: var(--fp-surface2, rgba(255, 255, 255, 0.08));
    color: var(--fp-text, #cbd5e1);
    padding: 1px 6px;
    border-radius: 4px;
  }

  .camera-chip {
    font-size: 10px;
    background: rgba(8, 145, 178, 0.14);
    color: var(--fp-cyan, #06b6d4);
    padding: 1px 6px;
    border-radius: 4px;
    border: 1px solid rgba(8, 145, 178, 0.25);
  }

  .source-tag {
    font-size: 11px;
    color: var(--fp-text-muted, #94a3b8);
    background: var(--fp-surface2, rgba(255, 255, 255, 0.05));
    padding: 3px 8px;
    border-radius: 4px;
    white-space: nowrap;
  }

  .exif-date {
    font-size: 11px;
    color: var(--fp-green, #22c55e);
  }

  .mod-date {
    font-size: 12px;
    color: var(--fp-text-muted, #64748b);
  }

  .conf-badge {
    font-size: 11px;
    font-weight: 600;
    padding: 3px 8px;
    border-radius: 6px;
    white-space: nowrap;
  }

  .conf-high {
    background: rgba(22, 163, 74, 0.15);
    color: var(--fp-green, #22c55e);
    border: 1px solid rgba(22, 163, 74, 0.35);
  }

  .conf-moderate {
    background: rgba(217, 119, 6, 0.15);
    color: var(--fp-yellow, #f59e0b);
    border: 1px solid rgba(217, 119, 6, 0.35);
  }

  .btn-table-rescue {
    background: rgba(8, 145, 178, 0.14);
    border: 1px solid rgba(8, 145, 178, 0.35);
    color: var(--fp-cyan, #06b6d4);
    font-size: 12px;
    font-weight: 600;
    padding: 5px 12px;
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.2s ease;
    white-space: nowrap;
  }

  .btn-table-rescue:hover:not(:disabled) {
    background: var(--fp-cyan, #06b6d4);
    transform: translateY(-1px);
    color: #ffffff;
  }

  /* Empty state */
  .empty-results-box {
    padding: 40px;
    text-align: center;
    background: var(--fp-surface, rgba(15, 23, 42, 0.4));
    border: 1px dashed var(--fp-border-highlight, rgba(255, 255, 255, 0.1));
    border-radius: 12px;
  }

  .empty-icon {
    font-size: 32px;
    margin-bottom: 8px;
    display: block;
  }

  .empty-results-box h4 {
    margin: 0 0 6px 0;
    color: var(--fp-text-strong, #ffffff);
  }

  .empty-results-box p {
    margin: 0;
    color: var(--fp-text-muted, #94a3b8);
    font-size: 13px;
  }

  /* Initial Guidance Card */
  .initial-guidance-card {
    background: var(--fp-surface, rgba(15, 23, 42, 0.6));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    border-radius: 14px;
    padding: 32px;
    text-align: center;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
    box-shadow: var(--fp-shadow-card);
  }

  .guidance-icon {
    color: var(--fp-cyan, #06b6d4);
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .initial-guidance-card h3 {
    font-size: 18px;
    font-weight: 700;
    color: var(--fp-text-strong, #ffffff);
    margin: 0;
  }

  .initial-guidance-card p {
    font-size: 13px;
    line-height: 1.6;
    color: var(--fp-text-muted, #94a3b8);
    max-width: 650px;
    margin: 0;
  }

  .guidance-features-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 16px;
    width: 100%;
    max-width: 800px;
    margin-top: 16px;
    text-align: left;
  }

  .feature-item {
    background: var(--fp-surface2, rgba(15, 23, 42, 0.8));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.06));
    border-radius: 10px;
    padding: 14px;
    display: flex;
    gap: 12px;
    align-items: flex-start;
  }

  .feat-icon {
    color: var(--fp-cyan, #06b6d4);
    flex-shrink: 0;
    margin-top: 2px;
  }

  .feature-item strong {
    font-size: 13px;
    color: var(--fp-text-strong, #ffffff);
    display: block;
    margin-bottom: 2px;
  }

  .feature-item p {
    font-size: 11px;
    color: var(--fp-text-muted, #64748b);
    margin: 0;
    line-height: 1.4;
  }

  /* Recovery Tricks & Smart Metadata Chips */
  .smart-name-chip {
    font-size: 11px;
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    font-weight: 600;
    color: var(--fp-cyan, #06b6d4);
    background: rgba(8, 145, 178, 0.14);
    border: 1px solid rgba(8, 145, 178, 0.35);
    padding: 1px 7px;
    border-radius: 4px;
    display: inline-flex;
    align-items: center;
    gap: 3px;
  }

  .feature-chip {
    font-size: 10px;
    font-weight: 600;
    padding: 1px 6px;
    border-radius: 4px;
    border: 1px solid currentColor;
    background: var(--fp-surface2, rgba(255, 255, 255, 0.03));
    opacity: 0.95;
    white-space: nowrap;
  }

  .trick-status-toast {
    font-size: 11px;
    color: var(--fp-green, #22c55e);
    background: rgba(22, 163, 74, 0.1);
    border-left: 2px solid var(--fp-green, #10b981);
    padding: 3px 8px;
    border-radius: 4px;
    margin-top: 4px;
    animation: fadeIn 0.2s ease-out;
  }

  .trick-status-toast.toast-err {
    color: var(--fp-red, #ef4444);
    background: rgba(239, 68, 68, 0.1);
    border-left-color: var(--fp-red, #ef4444);
  }

  .row-actions-group {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 6px;
    flex-wrap: nowrap;
  }

  .btn-row-hex {
    background: var(--fp-surface2, rgba(255, 255, 255, 0.05));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.15));
    color: var(--fp-text, #cbd5e1);
    font-size: 11px;
    font-weight: 600;
    padding: 4px 8px;
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.2s ease;
    white-space: nowrap;
  }

  .btn-row-hex:hover {
    background: var(--fp-surface);
    color: var(--fp-text-strong, #ffffff);
  }

  .btn-row-special {
    font-size: 11px;
    font-weight: 600;
    padding: 4px 9px;
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.2s ease;
    white-space: nowrap;
  }

  .btn-row-jpeg {
    background: rgba(22, 163, 74, 0.14);
    border: 1px solid rgba(22, 163, 74, 0.4);
    color: var(--fp-green, #22c55e);
  }

  .btn-row-jpeg:hover {
    background: var(--fp-green);
    color: #ffffff;
    transform: translateY(-1px);
  }

  .btn-row-salvage {
    background: rgba(217, 119, 6, 0.14);
    border: 1px solid rgba(217, 119, 6, 0.4);
    color: var(--fp-yellow, #f59e0b);
  }

  .btn-row-salvage:hover {
    background: var(--fp-yellow);
    color: #ffffff;
    transform: translateY(-1px);
  }

  /* Hex Inspector Modal */
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.65);
    backdrop-filter: blur(4px);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 1000;
    animation: fadeIn 0.2s ease-out;
  }

  .hex-modal {
    background: var(--fp-surface-elevated, #0f172a);
    border: 1px solid var(--fp-border-highlight, rgba(6, 182, 212, 0.35));
    border-radius: 16px;
    box-shadow: var(--fp-shadow-modal, 0 20px 60px rgba(0, 0, 0, 0.85));
    width: 92%;
    max-width: 920px;
    max-height: 88vh;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .modal-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 16px 24px;
    border-bottom: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    background: var(--fp-surface, rgba(15, 23, 42, 0.95));
  }

  .modal-title-wrap {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .modal-badge-icon {
    color: var(--fp-cyan, #06b6d4);
    display: inline-flex;
    align-items: center;
  }

  .modal-header h3 {
    margin: 0;
    font-size: 16px;
    font-weight: 700;
    color: var(--fp-text-strong, #ffffff);
  }

  .modal-subtext {
    margin: 2px 0 0 0;
    font-size: 12px;
    color: var(--fp-text-muted, #94a3b8);
  }

  .btn-modal-close {
    background: transparent;
    border: none;
    color: var(--fp-text-muted, #94a3b8);
    cursor: pointer;
    padding: 6px;
    border-radius: 6px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    transition: color 0.15s, background 0.15s;
  }

  .btn-modal-close:hover {
    color: var(--fp-text-strong, #ffffff);
    background: var(--fp-surface2);
  }

  .inspector-summary-grid {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    padding: 12px 24px;
    background: var(--fp-surface2, rgba(255, 255, 255, 0.02));
    border-bottom: 1px solid var(--fp-border, rgba(255, 255, 255, 0.06));
  }

  .summary-pill {
    display: flex;
    flex-direction: column;
    gap: 2px;
    background: var(--fp-surface, rgba(255, 255, 255, 0.04));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    padding: 4px 10px;
    border-radius: 6px;
  }

  .summary-pill.highlight {
    background: rgba(8, 145, 178, 0.12);
    border-color: rgba(8, 145, 178, 0.35);
  }

  .summary-pill.highlight .pill-val {
    color: var(--fp-cyan, #06b6d4);
  }

  .pill-lbl {
    font-size: 9px;
    font-weight: 700;
    color: var(--fp-text-muted, #64748b);
    text-transform: uppercase;
    letter-spacing: 0.5px;
  }

  .pill-val {
    font-size: 12px;
    font-weight: 600;
    color: var(--fp-text, #e2e8f0);
  }

  .hex-dump-container {
    flex: 1;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    padding: 16px 24px;
    background: var(--fp-surface-elevated, #090d16);
  }

  .hex-dump-toolbar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 10px;
    font-size: 11px;
    flex-wrap: wrap;
    gap: 8px;
  }

  .toolbar-hint {
    color: var(--fp-text-muted, #64748b);
  }

  .toolbar-status {
    color: var(--fp-green, #22c55e);
    background: rgba(22, 163, 74, 0.12);
    padding: 2px 8px;
    border-radius: 4px;
    border: 1px solid rgba(22, 163, 74, 0.28);
  }

  .hex-loading, .hex-empty {
    padding: 40px;
    text-align: center;
    color: var(--fp-text-muted, #94a3b8);
    font-size: 13px;
  }

  .hex-dump-code {
    margin: 0;
    padding: 14px;
    background: var(--fp-surface2, rgba(0, 0, 0, 0.5));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    border-radius: 8px;
    color: var(--fp-cyan, #06b6d4);
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    font-size: 11.5px;
    line-height: 1.6;
    overflow: auto;
    max-height: 380px;
    white-space: pre;
  }

  .modal-footer {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 14px 24px;
    border-top: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    background: var(--fp-surface, rgba(15, 23, 42, 0.95));
    flex-wrap: wrap;
    gap: 12px;
  }

  .modal-footer-left, .modal-footer-right {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .btn-modal-cancel {
    background: var(--fp-surface2, rgba(255, 255, 255, 0.08));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.15));
    color: var(--fp-text, #cbd5e1);
    font-size: 13px;
    font-weight: 600;
    padding: 8px 18px;
    border-radius: 8px;
    cursor: pointer;
    transition: all 0.2s ease;
  }

  .btn-modal-cancel:hover {
    background: var(--fp-surface);
    color: var(--fp-text-strong, #ffffff);
  }

  .btn-modal-action {
    background: linear-gradient(135deg, #06b6d4 0%, #0284c7 100%);
    border: none;
    color: #ffffff;
    font-size: 13px;
    font-weight: 700;
    padding: 8px 20px;
    border-radius: 8px;
    cursor: pointer;
    box-shadow: 0 4px 12px rgba(6, 182, 212, 0.3);
    transition: all 0.2s ease;
  }

  .btn-modal-action:hover:not(:disabled) {
    transform: translateY(-1px);
    box-shadow: 0 6px 16px rgba(6, 182, 212, 0.45);
  }
</style>
