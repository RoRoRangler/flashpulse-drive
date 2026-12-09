<script lang="ts">
  import { capabilities } from "./capabilities";
  import { onMount, onDestroy } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import type {
    Volume,
    LargeFile,
    DuplicateGroup,
    CacheEntry,
    SnapshotInfo,
    GhostCleanResult,
    FlashIntegrityResult,
    FileContainerGroup,
    SafetyTier,
  } from "./types";
  import {
    formatBytes,
    formatDate,
    FILE_COLORS,
    CATEGORY_INFO,
    groupFilesByContainer,
    extractContainerInfo,
    evaluateFileSafety,
    evaluateContainerSafety,
  } from "./types";
  import { cachePermission, snapshotPermission, groupModes, CACHE_DESCRIPTIONS, countSafetyTiers, filterLargeFiles, groupByCategory, getAvailableTools, type Tool } from "./hygiene-tools/helpers";
  import ConfirmModal from "./ConfirmModal.svelte";
  import FileRecoveryLab from "./FileRecoveryLab.svelte";
  import PermissionExplainer from "./ui/PermissionExplainer.svelte";
  import Icon from "./ui/Icon.svelte";

  let {
    volume,
    requestedTool = null,
  }: {
    volume: Volume | null;
    requestedTool?: Tool | null;
  } = $props();

  let activeTool = $state<Tool>("large");
  let cameraSubTab = $state<"cleaner" | "recovery">("cleaner");

  $effect(() => {
    if (requestedTool) {
      activeTool = requestedTool;
      if (requestedTool === "camera_ghost") {
        cameraSubTab = "cleaner";
      }
    }
  });

  let largeFiles = $state<LargeFile[]>([]);
  let loadingLarge = $state(false);
  let minSizeMb = $state(100);

  // Grouping & container navigation state for Large Files
  let largeFileGroupMode = $state<"container" | "category" | "flat">("container");
  let safetyFilter = $state<"all" | "safe_to_purge" | "review_contents" | "high_caution">("all");
  let collapsedContainers = $state<Record<string, boolean>>({});
  let collapsedCategories = $state<Record<string, boolean>>({});
  let duplicates = $state<DuplicateGroup[]>([]);
  let loadingDupes = $state(false);
  let caches = $state<CacheEntry[]>([]);
  let loadingCaches = $state(false);
  let snapshots = $state<SnapshotInfo[]>([]);
  let loadingSnaps = $state(false);
  let oldDownloads = $state<LargeFile[]>([]);
  let loadingDownloads = $state(false);
  let olderThanDays = $state(90);
  let ghostResult = $state<GhostCleanResult | null>(null);
  let cleaningGhosts = $state(false);
  let ghostError = $state<string | null>(null);
  let flashResult = $state<FlashIntegrityResult | null>(null);
  let verifyingFlash = $state(false);
  let flashTestMb = $state<number>(32);
  let flashError = $state<string | null>(null);

  // Derived cluster & safety models for Large Files
  const totalLargeFilesBytes = $derived(largeFiles.reduce((s, f) => s + f.size, 0));

  const safetyCounts = $derived(countSafetyTiers(largeFiles));

  const filteredLargeFiles = $derived(filterLargeFiles(largeFiles, safetyFilter));

  const containerGroups = $derived(groupFilesByContainer(filteredLargeFiles));

  const categoryGroups = $derived(groupByCategory(filteredLargeFiles));

  function toggleContainer(id: string) {
    collapsedContainers = {
      ...collapsedContainers,
      [id]: !collapsedContainers[id],
    };
  }

  function toggleCategory(cat: string) {
    collapsedCategories = {
      ...collapsedCategories,
      [cat]: !collapsedCategories[cat],
    };
  }

  function trashContainerFiles(group: FileContainerGroup) {
    const cSafety = evaluateContainerSafety(group);
    const title = cSafety.dominantTier === "safe_to_purge"
      ? `Clean ${group.name}?`
      : `Move files in "${group.name}" to Trash?`;
    const message = `Move ${group.files.length} large files (${formatBytes(group.totalSize)}) in "${group.name}" to Trash?\n\nFolder: ${group.path}`;

    requestConfirm(
      title,
      message,
      async () => {
        for (const file of group.files) {
          try {
            await invoke("trash_path", { path: file.path });
          } catch (e) {
            console.warn("Failed to trash file in container:", file.path, e);
          }
        }
        const setOfTrashed = new Set(group.files.map((f) => f.path));
        largeFiles = largeFiles.filter((f) => !setOfTrashed.has(f.path));
      },
      {
        safetyTier: cSafety.dominantTier,
        headline: cSafety.badgeLabel,
        explanation: cSafety.explanation,
        preview: group.files.map((f) => {
          const s = evaluateFileSafety(f.path, f.category);
          return {
            name: f.path.split("/").pop() || f.path,
            size: formatBytes(f.size),
            badge: s.badgeLabel,
          };
        }),
      }
    );
  }

  function trashCategoryFiles(catName: string, files: LargeFile[], totalBytes: number) {
    const isArchive = catName.toLowerCase().includes("archive") || catName.toLowerCase().includes("installer");
    const title = isArchive ? `Trash ${files.length} Archives & Installers?` : `Trash all ${files.length} ${catName} files?`;
    const message = `Move all ${files.length} files categorized as "${catName}" to Trash (${formatBytes(totalBytes)})?`;

    requestConfirm(
      title,
      message,
      async () => {
        for (const file of files) {
          try {
            await invoke("trash_path", { path: file.path });
          } catch (e) {
            console.warn("Failed to trash category file:", file.path, e);
          }
        }
        const setOfTrashed = new Set(files.map((f) => f.path));
        largeFiles = largeFiles.filter((f) => !setOfTrashed.has(f.path));
      },
      {
        safetyTier: isArchive ? "safe_to_purge" : "review_contents",
        headline: isArchive ? "Installer Disk Images & Archives" : `${catName} Files`,
        explanation: isArchive
          ? "Installer packages and disk images (.dmg/.pkg) are safe to move to Trash once installed into Applications."
          : `Moving ${files.length} ${catName} files to macOS Trash.`,
        preview: files.slice(0, 6).map((f) => ({
          name: f.path.split("/").pop() || f.path,
          size: formatBytes(f.size),
          badge: evaluateFileSafety(f.path, f.category).badgeLabel,
        })),
      }
    );
  }

  // ConfirmModal state
  let confirmOpen = $state(false);
  let confirmTitle = $state("");
  let confirmMessage = $state("");
  let confirmSafetyTier = $state<SafetyTier | null>(null);
  let confirmSafetyHeadline = $state("");
  let confirmSafetyExplanation = $state("");
  let confirmItemsPreview = $state<Array<{ name: string; size?: string; badge?: string }>>([]);
  let confirmPending = $state<(() => Promise<void>) | null>(null);
  let confirmError = $state<string | null>(null);

  function requestConfirm(
    title: string,
    message: string,
    action: () => Promise<void>,
    options?: {
      safetyTier?: SafetyTier;
      headline?: string;
      explanation?: string;
      preview?: Array<{ name: string; size?: string; badge?: string }>;
    }
  ) {
    confirmTitle = title;
    confirmMessage = message;
    confirmSafetyTier = options?.safetyTier ?? null;
    confirmSafetyHeadline = options?.headline ?? "";
    confirmSafetyExplanation = options?.explanation ?? "";
    confirmItemsPreview = options?.preview ?? [];
    confirmPending = action;
    confirmError = null;
    confirmOpen = true;
  }

  async function executeConfirm() {
    if (!confirmPending) return;
    const fn = confirmPending;
    try {
      await fn();
      confirmOpen = false;
      confirmPending = null;
    } catch (e: any) {
      confirmError = typeof e === "string" ? e : (e.message || JSON.stringify(e));
    }
  }

  async function cleanCameraGhosts() {
    if (!volume || cleaningGhosts) return;
    cleaningGhosts = true; ghostError = null;
    try { ghostResult = await invoke<GhostCleanResult>("clean_camera_ghost_files", { mountPoint: volume.mount_point }); }
    catch (e: any) { ghostError = typeof e === "string" ? e : (e.message || JSON.stringify(e)); }
    finally { cleaningGhosts = false; }
  }

  async function testFlashIntegrity() {
    if (!volume || verifyingFlash) return;
    verifyingFlash = true; flashError = null; flashResult = null;
    try { flashResult = await invoke<FlashIntegrityResult>("verify_flash_integrity", { mountPoint: volume.mount_point, testSizeMb: flashTestMb }); }
    catch (e: any) { flashError = typeof e === "string" ? e : (e.message || JSON.stringify(e)); }
    finally { verifyingFlash = false; }
  }

  async function loadLargeFiles() {
    if (!volume || loadingLarge) return;
    loadingLarge = true;
    try { largeFiles = await invoke<LargeFile[]>("find_large_files", { path: volume.mount_point, minSizeMb, maxResults: 500 }); }
    finally { loadingLarge = false; }
  }

  async function loadDuplicates() {
    if (!volume || loadingDupes) return;
    loadingDupes = true;
    try { duplicates = await invoke<DuplicateGroup[]>("find_duplicates", { path: volume.mount_point, minSizeKb: 100 }); }
    finally { loadingDupes = false; }
  }

  async function loadCaches() {
    if (loadingCaches) return;
    loadingCaches = true;
    try { caches = await invoke<CacheEntry[]>("scan_caches"); }
    finally { loadingCaches = false; }
  }

  async function loadSnapshots() {
    if (loadingSnaps) return;
    loadingSnaps = true;
    try { snapshots = await invoke<SnapshotInfo[]>("list_time_machine_snapshots"); }
    finally { loadingSnaps = false; }
  }

  async function loadDownloads() {
    if (loadingDownloads) return;
    loadingDownloads = true;
    try { oldDownloads = await invoke<LargeFile[]>("find_old_downloads", { olderThanDays }); }
    finally { loadingDownloads = false; }
  }


  function trashPath(path: string) {
    const filename = path.split("/").pop() ?? path;
    const isCache = path.includes("Library/Caches");
    const msg = isCache
      ? `This application cache will be moved to Trash. This frees disk space used by temporary buffers and cached media. The application will automatically rebuild fresh temporary data when next opened without losing any personal files or library tracks.\n\n${path}`
      : `"${filename}" will be moved to your Trash. You can recover it from there if needed.\n\n${path}`;

    requestConfirm("Move to Trash?",
      msg,
      async () => {
        await invoke("trash_path", { path });
        largeFiles = largeFiles.filter(f => f.path !== path);
        oldDownloads = oldDownloads.filter(f => f.path !== path);
        caches = caches.filter(c => c.path !== path);
      });
  }

  function trashAll(paths: string[]) {
    requestConfirm(`Move ${paths.length} files to Trash?`,
      `${paths.length} duplicate files will be moved to your Trash. Each group keeps one original — only extras are removed. You can restore from Trash if needed.`,
      async () => {
        for (const p of paths) { try { await invoke("trash_path", { path: p }); } catch {} }
        await loadDuplicates();
      });
  }

  function deleteSnapshot(name: string) {
    requestConfirm("Delete Time Machine Snapshot?",
      `Snapshot "${name}" will be permanently deleted. This frees disk space Time Machine was reserving. This cannot be undone.`,
      async () => {
        await invoke("delete_time_machine_snapshot", { name });
        snapshots = snapshots.filter(s => s.name !== name);
      });
  }

  async function openInFinder(path: string) { await invoke("open_in_finder", { path }); }

  const isInternalBoot = $derived(!volume || volume.mount_point === "/");

  const availableTools = $derived(getAvailableTools(isInternalBoot, volume, isInternalBoot && $capabilities?.supports_tm_snapshots));

  let currentVolumeMount = $state<string | null>(null);

  let fdaGranted = $state<boolean>(true);

  async function refreshFdaStatus() {
    try {
      if ($capabilities?.is_app_sandboxed !== false) return;
      fdaGranted = await invoke<boolean>("check_full_disk_access");
    } catch {
      fdaGranted = true;
    }
  }

  onMount(() => {
    refreshFdaStatus();
    window.addEventListener("focus", refreshFdaStatus);
  });

  onDestroy(() => {
    window.removeEventListener("focus", refreshFdaStatus);
  });

  $effect(() => {
    const mount = volume?.mount_point ?? null;
    if (mount !== currentVolumeMount) {
      currentVolumeMount = mount;
      largeFiles = []; duplicates = [];
      ghostResult = null; ghostError = null;
      flashResult = null; flashError = null;
      if (volume) {
        if (!isInternalBoot && (activeTool === "caches" || activeTool === "snapshots" || activeTool === "downloads"))
          activeTool = (volume.kind === "sd_card" || volume.kind === "usb") ? "camera_ghost" : "large";
        if (activeTool === "large" && !loadingLarge) loadLargeFiles();
        else if (activeTool === "duplicates" && !loadingDupes) loadDuplicates();
      }
    }
  });

  $effect(() => {
    if (!volume) return;
    switch (activeTool) {
      case "large":     if (largeFiles.length === 0 && !loadingLarge) loadLargeFiles(); break;
      case "duplicates":if (duplicates.length === 0 && !loadingDupes) loadDuplicates(); break;
      case "caches":    if (isInternalBoot && caches.length === 0 && !loadingCaches) loadCaches(); break;
      case "snapshots": if (isInternalBoot && snapshots.length === 0 && !loadingSnaps) loadSnapshots(); break;
      case "downloads": if (isInternalBoot && oldDownloads.length === 0 && !loadingDownloads) loadDownloads(); break;
    }
  });
</script>

<div class="hygiene-tools">
  <div class="tool-tabs">
    {#each availableTools as t}
      <button class="tool-tab" class:active={activeTool === t.id} aria-pressed={activeTool === t.id} onclick={() => activeTool = t.id} title={t.desc}>
        <span class="tool-tab-icon"><Icon name={t.icon} size={15} /></span>
        <span class="tool-tab-stack">
          <span class="tool-tab-label">{t.label}</span>
          <span class="tool-tab-desc">{t.desc}</span>
        </span>
      </button>
    {/each}
  </div>

  {#if !isInternalBoot}
    <div class="system-tools-hint">
      <Icon name="info" size={13} />
      <span>Cleaning only <strong>{volume?.name}</strong>. System Caches, Time Machine Snapshots, and Downloads live on Macintosh HD.</span>
    </div>
  {/if}

  <div class="tool-panel">

    {#if activeTool === "large"}
      <div class="tool-header">
        <div>
          <h3>Large Files & Storage Containers</h3>
          <p>Files larger than <input type="number" aria-label="Minimum size in MB" bind:value={minSizeMb} min="10" max="10000" style="width:60px;background:var(--flashpulse-surface2);border:1px solid var(--flashpulse-border);color:var(--flashpulse-text);border-radius:4px;padding:2px 6px;"> MB on <strong>{volume?.name ?? "—"}</strong></p>
        </div>
        <button class="btn-primary" onclick={loadLargeFiles} disabled={loadingLarge || !volume}>{loadingLarge ? "Scanning…" : "Scan Large Files"}</button>
      </div>
      {#if largeFiles.length > 0}
        <!-- Cluster and Group Navigation Switcher -->
        <div class="cluster-nav-toolbar">
          <div class="cluster-nav-left">
            <span class="cluster-summary-pill">
              <strong>{filteredLargeFiles.length}</strong> {filteredLargeFiles.length === 1 ? 'large file' : 'large files'} · <strong>{formatBytes(filteredLargeFiles.reduce((s, f) => s + f.size, 0))}</strong>
            </span>
            <span class="cluster-summary-sub">
              in <strong>{containerGroups.length}</strong> containing folders
            </span>
          </div>

          <div class="group-mode-segmented">
            {#each groupModes as mode}
              <button
                class="seg-btn"
                class:active={largeFileGroupMode === mode.id}
                aria-pressed={largeFileGroupMode === mode.id}
                onclick={() => largeFileGroupMode = mode.id}
                title={mode.title}
              >
                <span class="seg-icon"><Icon name={mode.icon} size={12} /></span>
                <span>{mode.label}</span>
                <span class="seg-count">{{ container: containerGroups.length, category: categoryGroups.length, flat: filteredLargeFiles.length }[mode.id]}</span>
              </button>
            {/each}
          </div>
        </div>

        <!-- Safety Assessment Filter Ribbon -->
        <div class="safety-filter-ribbon">
          <span class="safety-filter-label">Safety Filter:</span>
          <div class="safety-chips-track">
            <button
              class="safety-chip"
              class:active={safetyFilter === "all"} aria-pressed={safetyFilter === "all"}
              onclick={() => safetyFilter = "all"}
            >
              <span>All ({largeFiles.length})</span>
            </button>
            <button
              class="safety-chip safe"
              class:active={safetyFilter === "safe_to_purge"} aria-pressed={safetyFilter === "safe_to_purge"}
              onclick={() => safetyFilter = "safe_to_purge"}
              title="Installer disk images (.dmg/.pkg) and build caches safe to delete"
            >
              <span>🟢 Safe to Purge</span>
              <span class="safety-chip-badge">{safetyCounts.safe}</span>
            </button>
            <button
              class="safety-chip review"
              class:active={safetyFilter === "review_contents"} aria-pressed={safetyFilter === "review_contents"}
              onclick={() => safetyFilter = "review_contents"}
              title="Personal archives, video, audio and documents that should be reviewed before deleting"
            >
              <span>🟡 Review First</span>
              <span class="safety-chip-badge">{safetyCounts.review}</span>
            </button>
            {#if safetyCounts.caution > 0}
              <button
                class="safety-chip caution"
                class:active={safetyFilter === "high_caution"} aria-pressed={safetyFilter === "high_caution"}
                onclick={() => safetyFilter = "high_caution"}
                title="Active virtual disks and database files that require caution"
              >
                <span>🔴 High Caution</span>
                <span class="safety-chip-badge">{safetyCounts.caution}</span>
              </button>
            {/if}
          </div>
        </div>

        {#if largeFileGroupMode === "container"}
          <!-- Container Clusters View -->
          <div class="containers-list">
            {#each containerGroups as group (group.id)}
              {@const isCollapsed = collapsedContainers[group.id]}
              {@const pctOfTotal = totalLargeFilesBytes > 0 ? (group.totalSize / totalLargeFilesBytes) * 100 : 0}
              {@const cSafety = evaluateContainerSafety(group)}

              <div class="container-cluster-card">
                <!-- Container Card Header -->
                <div class="container-header">
                  <div class="container-identity">
                    <button
                      class="btn-toggle-collapse" aria-expanded={!isCollapsed}
                      onclick={() => toggleContainer(group.id)}
                      title={isCollapsed ? "Expand container" : "Collapse container"}
                    >
                      {isCollapsed ? "▸" : "▾"}
                    </button>
                    <span class="container-icon-box">{group.icon}</span>
                    <div class="container-titles">
                      <div class="container-title-row">
                        <span class="container-name">{group.name}</span>
                        <span class="container-count-badge">{group.files.length} {group.files.length === 1 ? 'file' : 'files'}</span>
                        {#if group.dominantCategory}
                          <span
                            class="container-cat-badge"
                            style="background: {FILE_COLORS[group.dominantCategory]}18; color: {FILE_COLORS[group.dominantCategory]}; border-color: {FILE_COLORS[group.dominantCategory]}44;"
                          >
                            {CATEGORY_INFO[group.dominantCategory]?.shortLabel ?? group.dominantCategory}
                          </span>
                        {/if}
                        <span class="container-safety-pill {cSafety.dominantTier}">
                          {cSafety.badgeIcon} {cSafety.badgeLabel}
                        </span>
                      </div>
                      <div class="container-path-row" title={group.path}>
                        <span class="container-path-text">{group.path}</span>
                      </div>
                    </div>
                  </div>

                  <div class="container-metrics-actions">
                    <div class="container-size-block">
                      <span class="container-size-val">{formatBytes(group.totalSize)}</span>
                      <span class="container-pct-label">{pctOfTotal.toFixed(1)}% of large files</span>
                    </div>
                    <div class="container-action-buttons">
                      <button class="btn-action-ghost" onclick={() => openInFinder(group.path)} title="Reveal container folder in macOS Finder">
                        🔍 Finder
                      </button>
                      <button
                        class={cSafety.dominantTier === "safe_to_purge" ? "btn-action-safe" : "btn-action-danger"}
                        onclick={() => trashContainerFiles(group)}
                        title="Move all files in this container to macOS Trash"
                      >
                        {cSafety.actionLabel} ({group.files.length})
                      </button>
                    </div>
                  </div>
                </div>

                <!-- Proportional Capacity Bar across container -->
                <div class="container-bar-track" title="{pctOfTotal.toFixed(1)}% of all large files">
                  <div
                    class="container-bar-fill"
                    style="width: {Math.max(pctOfTotal, 2)}%; background: linear-gradient(90deg, #6366f1, {FILE_COLORS[group.dominantCategory] ?? '#38bdf8'});"
                  ></div>
                </div>

                <!-- Sub-items list if expanded -->
                {#if !isCollapsed}
                  <div class="container-files-list">
                    {#each group.files as file}
                      {@const filePctOfContainer = group.totalSize > 0 ? (file.size / group.totalSize) * 100 : 0}
                      {@const catMeta = CATEGORY_INFO[file.category]}
                      {@const catColor = FILE_COLORS[file.category] ?? "#94a3b8"}
                      {@const fileName = file.path.split("/").pop()}
                      {@const relPath = file.path.startsWith(group.path) ? file.path.slice(group.path.length).replace(/^\//, '') : file.path}
                      {@const fSafety = evaluateFileSafety(file.path, file.category)}

                      <div class="nested-file-row">
                        <div class="nested-file-icon" style="color: {catColor};">
                          {catMeta?.icon ?? "📄"}
                        </div>
                        <div class="nested-file-info">
                          <div class="nested-file-name" title={file.path}>
                            <span>{fileName}</span>
                            <span class="cat-micro-pill" style="color: {catColor}; background: {catColor}15; border-color: {catColor}33;">
                              {catMeta?.shortLabel ?? file.category}
                            </span>
                            <span class="safety-micro-pill {fSafety.tier}">
                              {fSafety.badgeIcon} {fSafety.badgeLabel}
                            </span>
                          </div>
                          {#if relPath && relPath !== fileName}
                            <div class="nested-file-relpath" title={file.path}>
                              {relPath}
                            </div>
                          {/if}
                          {#if file.last_accessed}
                            <div class="nested-file-meta">Last accessed: {formatDate(file.last_accessed)}</div>
                          {/if}
                        </div>

                        <div class="nested-file-size-block">
                          <span class="nested-file-size">{formatBytes(file.size)}</span>
                          <div class="mini-proportion-track" title="{filePctOfContainer.toFixed(1)}% of container">
                            <div class="mini-proportion-fill" style="width: {Math.max(filePctOfContainer, 4)}%; background: {catColor};"></div>
                          </div>
                        </div>

                        <div class="nested-file-actions">
                          <button class="btn-ghost" onclick={() => openInFinder(file.path)} title="Reveal file in Finder" aria-label="Reveal in Finder">🔍</button>
                          <button class="btn-danger" onclick={() => trashPath(file.path)} title="Move file to Trash" aria-label="Move file to Trash">🗑</button>
                        </div>
                      </div>
                    {/each}
                  </div>
                {/if}
              </div>
            {/each}
          </div>

        {:else if largeFileGroupMode === "category"}
          <!-- Category Groups View -->
          <div class="containers-list">
            {#each categoryGroups as cg (cg.category)}
              {@const isCollapsed = collapsedCategories[cg.category]}
              {@const pctOfTotal = totalLargeFilesBytes > 0 ? (cg.totalSize / totalLargeFilesBytes) * 100 : 0}
              {@const catColor = FILE_COLORS[cg.category] ?? "#94a3b8"}

              <div class="container-cluster-card" style="border-left: 3px solid {catColor};">
                <div class="container-header">
                  <div class="container-identity">
                    <button class="btn-toggle-collapse" aria-expanded={!isCollapsed} onclick={() => toggleCategory(cg.category)} title={isCollapsed ? "Expand category" : "Collapse category"}>
                      {isCollapsed ? "▸" : "▾"}
                    </button>
                    <span class="container-icon-box" style="background: {catColor}20; color: {catColor};">{cg.meta?.icon ?? "📁"}</span>
                    <div class="container-titles">
                      <div class="container-title-row">
                        <span class="container-name">{cg.meta?.label ?? cg.category}</span>
                        <span class="container-count-badge">{cg.files.length} {cg.files.length === 1 ? 'file' : 'files'}</span>
                      </div>
                      <div class="container-path-row">
                        <span class="container-path-text">{cg.meta?.description ?? ""}</span>
                      </div>
                    </div>
                  </div>

                  <div class="container-metrics-actions">
                    <div class="container-size-block">
                      <span class="container-size-val" style="color: {catColor};">{formatBytes(cg.totalSize)}</span>
                      <span class="container-pct-label">{pctOfTotal.toFixed(1)}% of large files</span>
                    </div>
                    <div class="container-action-buttons">
                      <button class="btn-action-danger" onclick={() => trashCategoryFiles(cg.meta?.label ?? cg.category, cg.files, cg.totalSize)} title="Move all files in this category to Trash">
                        🗑️ Trash All ({cg.files.length})
                      </button>
                    </div>
                  </div>
                </div>

                <div class="container-bar-track" title="{pctOfTotal.toFixed(1)}% of all large files">
                  <div
                    class="container-bar-fill"
                    style="width: {Math.max(pctOfTotal, 2)}%; background: {catColor};"
                  ></div>
                </div>

                {#if !isCollapsed}
                  {#if cg.category === "archive"}
                    <div class="archive-explainer-banner">
                      <span class="banner-icon">📦</span>
                      <div class="banner-body">
                        <strong>Compressed Archives & Leftover Installers:</strong>
                        <span>Apple Disk Images (.dmg) and packages (.pkg) are software installers. If you have already installed these applications to your Mac, these installer disk images are redundant and safe to trash. Personal zip archives (.zip, .tar.gz) should be reviewed.</span>
                      </div>
                    </div>
                  {/if}

                  <div class="container-files-list">
                    {#each cg.files as file}
                      {@const fileContainer = extractContainerInfo(file.path)}
                      {@const fileName = file.path.split("/").pop()}
                      {@const fSafety = evaluateFileSafety(file.path, file.category)}

                      <div class="nested-file-row">
                        <div class="nested-file-icon" style="color: {catColor};">
                          {cg.meta?.icon ?? "📄"}
                        </div>
                        <div class="nested-file-info">
                          <div class="nested-file-name" title={file.path}>
                            <span>{fileName}</span>
                            <button
                              class="container-folder-pill"
                              onclick={() => openInFinder(fileContainer.path)}
                              title="Open enclosing folder in Finder: {fileContainer.path}"
                            >
                              {fileContainer.icon} {fileContainer.name}
                            </button>
                            <span class="safety-micro-pill {fSafety.tier}">
                              {fSafety.badgeIcon} {fSafety.badgeLabel}
                            </span>
                          </div>
                          <div class="nested-file-relpath" title={file.path}>
                            {file.path}
                          </div>
                          {#if file.last_accessed}
                            <div class="nested-file-meta">Last accessed: {formatDate(file.last_accessed)}</div>
                          {/if}
                        </div>

                        <div class="nested-file-size-block">
                          <span class="nested-file-size">{formatBytes(file.size)}</span>
                        </div>

                        <div class="nested-file-actions">
                          <button class="btn-ghost" onclick={() => openInFinder(file.path)} title="Reveal file in Finder" aria-label="Reveal in Finder">🔍</button>
                          <button class="btn-danger" onclick={() => trashPath(file.path)} title="Move file to Trash" aria-label="Move file to Trash">🗑</button>
                        </div>
                      </div>
                    {/each}
                  </div>
                {/if}
              </div>
            {/each}
          </div>

        {:else}
          <!-- Flat List with Enclosing Folder Pills -->
          <div class="file-list">
            {#each filteredLargeFiles as file}
              {@const containerInfo = extractContainerInfo(file.path)}
              {@const catMeta = CATEGORY_INFO[file.category]}
              {@const catColor = FILE_COLORS[file.category] ?? "#94a3b8"}
              {@const fSafety = evaluateFileSafety(file.path, file.category)}
              <div class="file-row">
                <div class="file-info">
                  <div class="file-name" title={file.path}>
                    <span>{file.path.split("/").pop()}</span>
                    <button
                      class="container-folder-pill"
                      onclick={() => openInFinder(containerInfo.path)}
                      title="Open container in Finder: {containerInfo.path}"
                    >
                      {containerInfo.icon} {containerInfo.name}
                    </button>
                    {#if catMeta}
                      <span class="cat-micro-pill" style="color: {catColor}; background: {catColor}15; border-color: {catColor}33;">
                        {catMeta.shortLabel}
                      </span>
                    {/if}
                    <span class="safety-micro-pill {fSafety.tier}">
                      {fSafety.badgeIcon} {fSafety.badgeLabel}
                    </span>
                  </div>
                  <div class="file-path">{file.path}</div>
                  {#if file.last_accessed}<div class="file-meta">Last accessed: {formatDate(file.last_accessed)}</div>{/if}
                </div>
                <div class="file-actions">
                  <span class="file-size">{formatBytes(file.size)}</span>
                  <button class="btn-ghost" onclick={() => openInFinder(file.path)} title="Reveal in Finder" aria-label="Reveal in Finder">🔍</button>
                  <button class="btn-danger" onclick={() => trashPath(file.path)} title="Move to Trash" aria-label="Move file to Trash">🗑</button>
                </div>
              </div>
            {/each}
          </div>
        {/if}
      {:else if !loadingLarge}
        <div class="empty-tool">
          <div class="empty-icon">📦</div>
          <div class="empty-title">No large files scanned yet</div>
          <div class="empty-sub">Click <strong>Scan Large Files</strong> to discover space hogs on {volume?.name ?? "this drive"} categorized by enclosing folders and apps.</div>
        </div>
      {/if}

    {:else if activeTool === "duplicates"}
      <div class="tool-header">
        <div>
          <h3>Duplicate Files</h3>
          <p>Finds files with identical content using fast xxHash fingerprinting and SHA-256 confirmation.</p>
        </div>
        <button class="btn-primary" onclick={loadDuplicates} disabled={loadingDupes || !volume}>{loadingDupes ? "Scanning…" : "Find Duplicates"}</button>
      </div>
      {#if duplicates.length > 0}
        <div class="file-count">{duplicates.length} duplicate groups · {formatBytes(duplicates.reduce((s, g) => s + g.wasted_space, 0))} wasted</div>
        <div class="file-list">
          {#each duplicates as group}
            <div class="dup-group">
              <div class="dup-header">
                <span>{formatBytes(group.size)} each · {group.files.length} copies</span>
                <span class="waste-badge">{formatBytes(group.wasted_space)} wasted</span>
                <button class="btn-danger" style="font-size:11px;padding:3px 8px;" onclick={() => trashAll(group.files.slice(1))}>Keep 1, trash {group.files.length - 1}</button>
              </div>
              {#each group.files as file, i}
                <div class="dup-file" class:recommended={i === 0}>
                  <span class="dup-label">{i === 0 ? "✅ keep" : `copy ${i}`}</span>
                  <span class="dup-path" title={file}>{file}</span>
                  {#if i > 0}<button onclick={() => trashPath(file)} aria-label="Move file to Trash">🗑</button>{/if}
                </div>
              {/each}
            </div>
          {/each}
        </div>
      {:else if !loadingDupes}
        <div class="empty-tool">
          <div class="empty-icon">👥</div>
          <div class="empty-title">No duplicates scanned yet</div>
          <div class="empty-sub">Click <strong>Find Duplicates</strong> to scan {volume?.name ?? "this drive"} for exact file copies.</div>
        </div>
      {/if}

    {:else if activeTool === "caches"}
      <div class="tool-header">
        <div><h3>App Caches</h3><p>Temp data in <code>~/Library/Caches</code> — apps rebuild these automatically when cleared.</p></div>
        <button class="btn-primary" onclick={loadCaches} disabled={loadingCaches}>{loadingCaches ? "Scanning…" : "Scan Caches"}</button>
      </div>
      <div style="margin-bottom: 12px;">
        {#if $capabilities?.is_app_sandboxed === false}
        <PermissionExplainer compact={true} {...cachePermission} isGranted={fdaGranted} />
{/if}
      </div>
      {#if volume && volume.mount_point !== "/"}
        <div class="host-notice-box">ℹ️ <strong>System & App Caches</strong> are in <code>~/Library/Caches</code> on <strong>Macintosh HD</strong>. Selected volume: <strong>{volume.name}</strong>.</div>
      {/if}
      {#if caches.length > 0}
        <div class="file-count">{caches.length} cache dirs · {formatBytes(caches.reduce((s,c)=>s+c.size,0))} total · {formatBytes(caches.filter(c=>c.is_safe_to_delete).reduce((s,c)=>s+c.size,0))} safe to clear</div>
        <div class="file-list">
          {#each caches as entry}
            <div class="file-row">
              <div class="file-info">
                <div class="file-name">
                  {entry.app_name}
                  {#if entry.is_safe_to_delete}
                    <span class="safe-badge">safe to clear</span>
                  {:else}
                    <span class="caution-badge">review</span>
                  {/if}
                </div>
                {#if CACHE_DESCRIPTIONS[entry.app_name]}
                  <div class="file-desc-sub">{CACHE_DESCRIPTIONS[entry.app_name]}</div>
                {/if}
                <div class="file-path">{entry.path}</div>
              </div>
              <div class="file-actions">
                <span class="file-size">{formatBytes(entry.size)}</span>
                <button class="btn-ghost" onclick={() => openInFinder(entry.path)} title="Reveal cache folder in Finder" aria-label="Reveal in Finder">🔍</button>
                {#if entry.is_safe_to_delete}
                  <button class="btn-danger" onclick={() => trashPath(entry.path)} title="Move cache to Trash to reclaim space">Clear</button>
                {/if}
              </div>
            </div>
          {/each}
        </div>
      {:else if !loadingCaches}
        <div class="empty-tool">
          <div class="empty-icon">🗂️</div>
          <div class="empty-title">No caches scanned yet</div>
          <div class="empty-sub">Click <strong>Scan Caches</strong> to find app temp data you can safely delete.</div>
        </div>
      {/if}

    {:else if activeTool === "snapshots"}
      <div class="tool-header">
        <div><h3>Time Machine Snapshots</h3><p>Local APFS snapshots macOS keeps for quick recovery. Deleting them frees space immediately — Time Machine creates new ones automatically.</p></div>
        <button class="btn-primary" onclick={loadSnapshots} disabled={loadingSnaps}>{loadingSnaps ? "Loading…" : "Refresh"}</button>
      </div>
      <div style="margin-bottom: 12px;">
        {#if $capabilities?.is_app_sandboxed === false}
        <PermissionExplainer compact={true} {...snapshotPermission} isGranted={fdaGranted} />
{/if}
      </div>
      {#if volume && volume.mount_point !== "/"}
        <div class="host-notice-box">ℹ️ <strong>Time Machine APFS Snapshots</strong> are on the local system container (<strong>Macintosh HD</strong>). Selected: <strong>{volume.name}</strong>.</div>
      {/if}
      {#if snapshots.length > 0}
        <div class="file-list">
          {#each snapshots as snap}
            <div class="file-row">
              <div class="file-info">
                <div class="file-name">⏰ {snap.date}</div>
                <div class="file-path" style="font-family:monospace;font-size:11px;">{snap.name}</div>
              </div>
              <div class="file-actions"><button class="btn-danger" onclick={() => deleteSnapshot(snap.name)}>Delete</button></div>
            </div>
          {/each}
        </div>
      {:else if !loadingSnaps}
        <div class="empty-tool">
          <div class="empty-icon">⏰</div>
          <div class="empty-title">No local snapshots found</div>
          <div class="empty-sub">Time Machine isn't keeping local snapshots right now — nothing to free up here.</div>
        </div>
      {/if}

    {:else if activeTool === "downloads"}
      <div class="tool-header">
        <div><h3>Old Downloads</h3><p>Files in <code>~/Downloads</code> not opened in <input type="number" aria-label="Minimum age in days" bind:value={olderThanDays} min="7" max="365" style="width:50px;background:var(--flashpulse-surface2);border:1px solid var(--flashpulse-border);color:var(--flashpulse-text);border-radius:4px;padding:2px 6px;"> days.</p></div>
        <button class="btn-primary" onclick={loadDownloads} disabled={loadingDownloads}>{loadingDownloads ? "Scanning…" : "Scan"}</button>
      </div>
      {#if volume && volume.mount_point !== "/"}
        <div class="host-notice-box">ℹ️ <strong>Downloads folder</strong> is at <code>~/Downloads</code> on <strong>Macintosh HD</strong>.</div>
      {/if}
      {#if oldDownloads.length > 0}
        <div class="file-count">{oldDownloads.length} files · {formatBytes(oldDownloads.reduce((s,f)=>s+f.size,0))} total</div>
        <div class="file-list">
          {#each oldDownloads as file}
            <div class="file-row">
              <div class="file-info">
                <div class="file-name">{file.path.split("/").pop()}</div>
                <div class="file-meta">Last accessed: {formatDate(file.last_accessed)}</div>
              </div>
              <div class="file-actions">
                <span class="file-size">{formatBytes(file.size)}</span>
                <button class="btn-ghost" onclick={() => openInFinder(file.path)} aria-label="Reveal in Finder">🔍</button>
                <button class="btn-danger" onclick={() => trashPath(file.path)} aria-label="Move file to Trash">🗑</button>
              </div>
            </div>
          {/each}
        </div>
      {:else if !loadingDownloads}
        <div class="empty-tool">
          <div class="empty-icon">📥</div>
          <div class="empty-title">No old downloads scanned yet</div>
          <div class="empty-sub">Click <strong>Scan</strong> to find downloads you haven't opened in {olderThanDays} days.</div>
        </div>
      {/if}

    {:else if activeTool === "camera_ghost"}
      <!-- Camera Ghost & Recovery Subtab Switcher -->
      <div class="camera-section-tabs">
        <button
          type="button"
          class="camera-tab-pill"
          class:active={cameraSubTab === "cleaner"} aria-pressed={cameraSubTab === "cleaner"}
          onclick={() => cameraSubTab = "cleaner"}
        >
          <Icon name="hygiene" size={14} />
          <span>Ghost Metadata Cleaner</span>
        </button>
        <button
          type="button"
          class="camera-tab-pill"
          class:active={cameraSubTab === "recovery"} aria-pressed={cameraSubTab === "recovery"}
          onclick={() => cameraSubTab = "recovery"}
        >
          <Icon name="recovery" size={14} />
          <span>Lost File Recovery & Rescue</span>
        </button>
      </div>

      {#if cameraSubTab === "recovery"}
        <FileRecoveryLab {volume} onNavigateToGhosts={() => cameraSubTab = "cleaner"} />
      {:else}
        <div class="tool-header">
          <div>
            <h3>Camera & Drone Ghost File Cleaner</h3>
            <p>Removes invisible macOS files that confuse cameras — <code>._*</code> resource forks, <code>.DS_Store</code>, <code>.Spotlight-V100</code>, <code>.fseventsd</code> (index directories at the volume root only). Safe to remove without touching photos or videos.</p>
          </div>
          <button class="btn-primary" onclick={cleanCameraGhosts} disabled={cleaningGhosts || !volume}>{cleaningGhosts ? "Cleaning…" : "Clean Media Ghosts"}</button>
        </div>
        {#if cleaningGhosts}
          <div style="padding:24px;text-align:center;color:var(--fp-accent);">
            <div class="spinner" style="margin:0 auto 12px;width:28px;height:28px;"></div>
            <div>Scanning and purging hidden AppleDouble and Spotlight metadata files...</div>
          </div>
        {:else if ghostError}
          <div role="alert" style="padding:12px;background:rgba(239,68,68,0.1);border:1px solid rgba(239,68,68,0.3);border-radius:8px;color:var(--fp-red);font-size:13px;">Clean error: {ghostError}</div>
        {:else if ghostResult}
          <div class="result-banner-card">
            <div class="banner-stat-row">
              <div class="banner-stat"><span class="stat-label">Files Removed</span><span class="banner-val" style="color:var(--fp-green);">{ghostResult.files_removed}</span></div>
              <div class="banner-stat"><span class="stat-label">Space Recovered</span><span class="banner-val">{formatBytes(ghostResult.bytes_freed)}</span></div>
            </div>
            <div style="font-size:13px;color:var(--fp-green);margin-top:8px;">{ghostResult.files_removed} files and {ghostResult.directories_removed} directories removed. {ghostResult.failed_removals} removals failed.</div>
            {#if ghostResult.cleaned_paths.length > 0}
              <div style="margin-top:12px;font-size:11px;color:var(--fp-text-muted);">Sample purged paths: <ul style="margin:4px 0 0 16px;font-family:monospace;">{#each ghostResult.cleaned_paths.slice(0,10) as p}<li>{p}</li>{/each}</ul></div>
            {/if}
          </div>
        {:else}
          <div class="empty-tool">
            <div class="empty-icon"><Icon name="sd" size={34} strokeWidth={1.5} /></div>
            <div class="empty-title">Ready to clean hidden macOS files</div>
            <div class="empty-sub">Click <strong>Clean Media Ghosts</strong> to strip invisible junk from {volume ? volume.name : "the selected drive"} that confuses cameras.</div>
          </div>
        {/if}
      {/if}

    {:else if activeTool === "flash_verify"}
      <div class="tool-header">
        <div>
          <h3>Flash Memory Integrity & Counterfeit Check</h3>
          <p>Writes random test data directly to hardware (bypassing macOS disk cache) and reads it back byte-for-byte. Detects fake capacity, dying cells, and controller looping.</p>
        </div>
        <div style="display:flex;gap:8px;align-items:center;">
          <select aria-label="Integrity test size in MB" bind:value={flashTestMb} style="background:var(--fp-surface2);border:1px solid var(--fp-border);color:var(--fp-text);border-radius:6px;padding:4px 8px;font-size:12px;">
            <option value={16}>Quick Check (16 MB)</option>
            <option value={32}>Standard Check (32 MB)</option>
            <option value={64}>Deep Check (64 MB)</option>
            <option value={128}>Thorough Check (128 MB)</option>
          </select>
          <button class="btn-primary" onclick={testFlashIntegrity} disabled={verifyingFlash || !volume}>{verifyingFlash ? "Verifying Flash…" : "Start Integrity Test"}</button>
        </div>
      </div>
      {#if verifyingFlash}
        <div style="padding:24px;text-align:center;color:var(--fp-accent);">
          <div class="spinner" style="margin:0 auto 12px;width:28px;height:28px;"></div>
          <div>Writing deterministic pseudorandom test stream and verifying bit-for-bit...</div>
        </div>
      {:else if flashError}
        <div role="alert" style="padding:12px;background:rgba(239,68,68,0.1);border:1px solid rgba(239,68,68,0.3);border-radius:8px;color:var(--fp-red);font-size:13px;">Verification error: {flashError}</div>
      {:else if flashResult}
        <div class="result-banner-card" style="border-color:{flashResult.passed?'rgba(34,197,94,0.3)':'rgba(239,68,68,0.4)'};background:{flashResult.passed?'rgba(34,197,94,0.05)':'rgba(239,68,68,0.08)'};">
          <div style="display:flex;align-items:center;gap:10px;margin-bottom:8px;">
            <Icon name={flashResult.passed ? "check" : "warning"} size={20} />
            <span style="font-size:16px;font-weight:700;color:{flashResult.passed?'var(--fp-green)':'var(--fp-red)'};">{flashResult.passed ? 'Flash Integrity Passed' : 'Flash Degradation / Counterfeit Detected'}</span>
          </div>
          <div style="font-size:13px;line-height:1.5;">{flashResult.message}</div>
          <div style="margin-top:10px;display:flex;gap:16px;font-size:12px;color:var(--fp-text-muted);">
            <span>Tested: <strong>{flashResult.tested_mb} MB</strong></span>
            <span>Corrupted: <strong style="color:{flashResult.corrupted_mb>0?'var(--fp-red)':'var(--fp-green)'}">{flashResult.corrupted_mb} MB</strong></span>
          </div>
        </div>
      {:else}
        <div class="empty-tool">
          <div class="empty-icon"><Icon name="shield" size={34} strokeWidth={1.5} /></div>
          <div class="empty-title">Flash integrity test ready</div>
          <div class="empty-sub">Select a test size and click <strong>Start Integrity Test</strong> to verify the physical memory cells of {volume ? volume.name : "the selected drive"}.</div>
        </div>
      {/if}
    {/if}
  </div>
</div>

<ConfirmModal
  open={confirmOpen}
  title={confirmTitle}
  message={confirmMessage}
  confirmLabel={confirmSafetyTier === "safe_to_purge" ? "Move to Trash" : "Move to Trash"}
  safetyTier={confirmSafetyTier}
  safetyHeadline={confirmSafetyHeadline}
  safetyExplanation={confirmSafetyExplanation}
  itemsPreview={confirmItemsPreview}
  dangerous={confirmSafetyTier === "high_caution"}
  onConfirm={executeConfirm}
  onClose={() => { confirmOpen = false; confirmPending = null; confirmError = null; }}
/>

<style lang="postcss">
  @import "./hygiene-tools/hygieneTools.css";
</style>
