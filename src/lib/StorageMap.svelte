<script lang="ts">
  import { chartOptions } from "./storage-map/chartOptions";
  import { findNodeInTree, isLightTheme, volumeIconName } from "./storage-map/helpers";
  import { STORAGE_GROUPS, type StorageGroup, type StorageGroupStat } from "./storage-map/groups";
  import { capabilities } from "./capabilities";
  import { onMount, onDestroy } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import * as echarts from "./charts";
  import type {
    Volume,
    FileNode,
    FileCategory,
    ScanProgress,
    CachedScan,
    CachedScanSummary,
    CategorySummary,
    CategoryItem,
    HeavyweightContainer,
  } from "./types";
  import {
    formatBytes,
    formatDate,
    FILE_COLORS,
    CATEGORY_INFO,
    findHeavyweightContainers,
    extractContainerInfo,
    evaluateFileSafety,
    evaluateHeavyweightSafety,
  } from "./types";
  import ScanLearningTicker from "./ScanLearningTicker.svelte";
  import ConfirmModal from "./ConfirmModal.svelte";
  import CategoryExplorer from "./CategoryExplorer.svelte";
  import PermissionExplainer from "./ui/PermissionExplainer.svelte";
  import Icon from "./ui/Icon.svelte";

  let {
    volume,
    scanningMount = $bindable(null),
    onOpenResearchLibrary,
  }: {
    volume: Volume | null;
    scanningMount?: string | null;
    onOpenResearchLibrary?: () => void;
  } = $props();

  interface VolumeCache {
    rootNode: FileNode;
    currentNode: FileNode;
    breadcrumbs: FileNode[];
    timestamp?: number;
  }
  const volumeCache = new Map<string, VolumeCache>();

  let chartContainer = $state<HTMLDivElement>();
  let chart: echarts.ECharts | null = null;
  let scanning = $state(false);
  let progress = $state<ScanProgress | null>(null);
  let rootNode = $state<FileNode | null>(null);
  let breadcrumbs = $state<FileNode[]>([]);
  let currentNode = $state<FileNode | null>(null);
  let hoveredNode = $state<FileNode | null>(null);
  let persistentSummary = $state<CachedScanSummary | null>(null);
  let cachedTimestamp = $state<number | null>(null);
  let tooltip = $state({ x: 0, y: 0, visible: false });
  let contextMenu = $state<{ x: number; y: number; node: FileNode | null; visible: boolean }>({
    x: 0, y: 0, node: null, visible: false
  });

  // Storage Map View Mode: Treemap Canvas vs Heavyweight Containers
  let mapViewMode = $state<"treemap" | "containers">("treemap");

  // Heavyweight Containers derived from rootNode
  const heavyweightContainers = $derived.by<HeavyweightContainer[]>(() => {
    if (!rootNode) return [];
    return findHeavyweightContainers(rootNode);
  });

  // Category Filtering & Inspector state
  let selectedCategory = $state<FileCategory | null>(null);
  let isCategoryExplorerOpen = $state(false);
  let rustCategorySummaries = $state<CategorySummary[] | null>(null);

  function setMapViewMode(mode: "treemap" | "containers") {
    mapViewMode = mode;
    // Auto-close any drawer/modal in front to reveal the view behind immediately
    isCategoryExplorerOpen = false;
    selectedCategory = null;
    selectedGroup = null;
    if (mode === "treemap") {
      setTimeout(() => chart?.resize(), 60);
    }
  }

  async function jumpToContainerInTreemap(path: string) {
    setMapViewMode("treemap");
    await drillDown(path, "forward");
  }

  async function loadCategorySummary(mount: string) {
    try {
      rustCategorySummaries = await invoke<CategorySummary[]>("get_category_summary", { mountPoint: mount });
    } catch (err) {
      console.debug("get_category_summary fallback to tree traversal:", err);
      rustCategorySummaries = null;
    }
  }

  $effect(() => {
    const mount = volume?.mount_point;
    if (mount) {
      loadCategorySummary(mount);
    } else {
      rustCategorySummaries = null;
    }
  });

  // Compute category totals across the current scanned drive (prefers 100% Rust cache, falls back to tree traversal)
  const categoryTotals = $derived.by<Map<FileCategory, { count: number; totalSize: number }>>(() => {
    const totals = new Map<FileCategory, { count: number; totalSize: number }>();
    if (rustCategorySummaries && rustCategorySummaries.length > 0) {
      for (const item of rustCategorySummaries) {
        totals.set(item.category, { count: item.file_count, totalSize: item.total_bytes });
      }
      return totals;
    }
    if (!rootNode) return totals;

    function traverse(n: FileNode) {
      const cur = totals.get(n.file_type) ?? { count: 0, totalSize: 0 };
      cur.count += 1;
      cur.totalSize += n.size;
      totals.set(n.file_type, cur);

      if (n.children && n.children.length > 0) {
        for (const child of n.children) {
          traverse(child);
        }
      }
    }
    traverse(rootNode);
    return totals;
  });

  let selectedGroup = $state<StorageGroup | null>(null);

  const storageGroupStats = $derived.by<StorageGroupStat[]>(() => {
    let totalIndexedBytes = 0;
    for (const [_, val] of categoryTotals.entries()) {
      totalIndexedBytes += val.totalSize;
    }
    const denominator = totalIndexedBytes > 0 ? totalIndexedBytes : (rootNode?.size ?? 0);

    return STORAGE_GROUPS.map((group) => {
      let groupBytes = 0;
      let groupCount = 0;
      for (const cat of group.categories) {
        const item = categoryTotals.get(cat);
        if (item) {
          groupBytes += item.totalSize;
          groupCount += item.count;
        }
      }
      const pct = denominator > 0 ? (groupBytes / denominator) * 100 : 0;
      return {
        ...group,
        bytes: groupBytes,
        pct,
        count: groupCount,
      };
    });
  });

  function toggleGroupFilter(group: StorageGroup) {
    if (selectedGroup?.id === group.id) {
      selectedGroup = null;
      selectedCategory = null;
    } else {
      selectedGroup = group;
      selectedCategory = group.categories[0] ?? null;
    }
    if (currentNode) {
      updateChart(currentNode);
    }
  }

  function clearGroupFilter() {
    selectedGroup = null;
    selectedCategory = null;
    isCategoryExplorerOpen = false;
    if (currentNode) {
      updateChart(currentNode);
    }
  }

  // Error modal state — replaces blocking alert() calls
  let errorModal = $state<{ open: boolean; title: string; message: string }>({
    open: false, title: "", message: ""
  });
  function showError(title: string, message: string) {
    errorModal = { open: true, title, message };
  }

  // Directional drill-down and navigation transition state
  let transitionDirection = $state<"forward" | "backward" | null>(null);
  let isTransitioning = $state(false);
  let rippleCoord = $state<{ x: number; y: number; id: number } | null>(null);
  let rippleCounter = 0;

  // Immediate subdirectories of current node for quick-jump chips
  const subdirectories = $derived<FileNode[]>(
    (currentNode?.children ?? [])
      .filter(child => child.kind === "directory")
      .sort((a, b) => b.size - a.size)
      .slice(0, 8)
  );

  let unlisten: (() => void) | null = null;
  let resizeObserver: ResizeObserver | null = null;

  function handleThemeChanged() {
    if (currentNode) {
      updateChart(currentNode);
    }
  }

  function handleWindowResize() {
    chart?.resize();
  }

  function initChart() {
    if (!chartContainer || chart) return;
    chart = echarts.init(chartContainer, isLightTheme() ? undefined : "dark", { renderer: "canvas" });
    chart.on("click", handleTreemapClick);
    chart.on("mousemove", (params: any) => {
      if (params.data) {
        hoveredNode = {
          name: params.data.name,
          path: params.data.path,
          size: params.data.value,
          kind: params.data.kind,
          file_type: params.data.fileType,
          child_count: params.data.childCount,
          last_modified: params.data.lastModified,
          last_accessed: null,
          children: null,
          is_symlink: false,
        };
        const mouseEvt = params.event?.event;
        if (mouseEvt) {
          const x = mouseEvt.clientX + 14;
          const y = mouseEvt.clientY + 14;
          tooltip = {
            x: Math.min(x, window.innerWidth - 280),
            y: Math.min(y, window.innerHeight - 100),
            visible: true,
          };
        }
      } else {
        hoveredNode = null;
        tooltip.visible = false;
      }
    });
    chart.on("mouseout", () => {
      hoveredNode = null;
      tooltip.visible = false;
    });
    chart.on("contextmenu", handleContextMenu);

    window.addEventListener("resize", handleWindowResize);

    if (typeof ResizeObserver !== "undefined") {
      resizeObserver = new ResizeObserver(() => {
        chart?.resize();
      });
      resizeObserver.observe(chartContainer);
    }
  }

  function handleTreemapClick(params: any) {
    if (!params || !params.data) return;
    // Load children if directory with smooth optical zoom
    if (params.data.kind === "directory" && params.data.path) {
      const mouseEvt = params.event?.event;
      let clickCoords: { x: number; y: number } | null = null;
      if (mouseEvt && chartContainer) {
        const rect = chartContainer.getBoundingClientRect();
        clickCoords = {
          x: mouseEvt.clientX - rect.left,
          y: mouseEvt.clientY - rect.top,
        };
      }
      drillDown(params.data.path, "forward", clickCoords);
    }
  }

  function handleContextMenu(params: any) {
    if (!params || !params.data || !params.data.path) return;
    const mouseEvt = params.event?.event;
    contextMenu = {
      x: mouseEvt?.clientX ?? 200,
      y: mouseEvt?.clientY ?? 200,
      node: {
        name: params.data.name || "Unknown",
        path: params.data.path,
        size: params.data.value || 0,
        kind: params.data.kind || "file",
        file_type: params.data.fileType,
        child_count: 0,
        children: null,
        last_modified: null,
        last_accessed: null,
        is_symlink: false,
      },
      visible: true,
    };
  }

  function updateChart(node: FileNode) {
    if (!chart) return;
    const option = chartOptions(node, isLightTheme(), selectedGroup, selectedCategory);
    chart.setOption(option, { notMerge: false, replaceMerge: ["series"], lazyUpdate: false });
  }

  let currentMountPoint = $state<string | null>(null);

  async function stopScan() {
    try {
      await invoke("cancel_scan");
    } catch (e) {
      console.warn("Cancel scan error:", e);
    }
    scanning = false;
    scanningMount = null;
    unlisten?.();
    unlisten = null;
  }

  async function startScan() {
    if (!volume) return;
    const targetMount = volume.mount_point;

    // If already scanning another volume or re-scanning, cancel the previous job first
    if (scanning) {
      await stopScan();
    }

    scanning = true;
    scanningMount = targetMount;
    progress = null;

    // High performance UX: Keep existing tree and chart visible so user can freely click around
    // and inspect files while the fresh scan indexes in the background!
    // Only clear if there's no prior tree loaded.
    if (!rootNode) {
      breadcrumbs = [];
      currentNode = null;
      chart?.clear();
    }

    try {
      unlisten?.();
      let rafScheduled = false;
      unlisten = await listen<ScanProgress>("scan-progress", (event) => {
        // Strict event filtering: only accept progress events matching this exact target volume
        if (event.payload.root_path === targetMount && volume?.mount_point === targetMount) {
          if (!rafScheduled) {
            rafScheduled = true;
            requestAnimationFrame(() => {
              progress = event.payload;
              rafScheduled = false;
            });
          }
        }
      });

      const node = await invoke<FileNode>("scan_directory", {
        path: targetMount,
        maxDepth: 5,
      });

      // Verify the user hasn't switched to another volume while this was scanning
      if (volume?.mount_point === targetMount) {
        rootNode = node;
        currentNode = node;
        breadcrumbs = [node];
        cachedTimestamp = Math.floor(Date.now() / 1000);
        persistentSummary = {
          mount_point: targetMount,
          scan_timestamp: cachedTimestamp,
          total_bytes: node.size,
          file_count: node.child_count,
        };
        volumeCache.set(targetMount, {
          rootNode: node,
          currentNode: node,
          breadcrumbs: [node],
          timestamp: cachedTimestamp,
        });
        updateChart(node);
        loadCategorySummary(targetMount);
      }
    } catch (e: any) {
      const msg = String(e);
      if (!msg.includes("cancelled") && !msg.includes("canceled")) {
        console.error("Scan failed for", targetMount, ":", e);
      }
    } finally {
      if (volume?.mount_point === targetMount) {
        scanning = false;
        scanningMount = null;
        unlisten?.();
        unlisten = null;
      }
    }
  }

  async function loadFromDiskCache() {
    if (!volume) return;
    const targetMount = volume.mount_point;
    try {
      const cached = await invoke<CachedScan | null>("get_cached_scan", { mountPoint: targetMount });
      if (cached && volume?.mount_point === targetMount) {
        rootNode = cached.root_node;
        currentNode = cached.root_node;
        breadcrumbs = [cached.root_node];
        cachedTimestamp = cached.scan_timestamp;
        volumeCache.set(targetMount, {
          rootNode: cached.root_node,
          currentNode: cached.root_node,
          breadcrumbs: [cached.root_node],
          timestamp: cached.scan_timestamp,
        });
        updateChart(cached.root_node);
      }
    } catch (e) {
      console.error("Failed to load disk cache:", e);
    }
  }

  async function startQuickCheck() {
    if (!volume) return;
    const targetMount = volume.mount_point;

    if (scanning) {
      await stopScan();
    }

    scanning = true;
    scanningMount = targetMount;
    progress = null;

    try {
      unlisten?.();
      let rafScheduled = false;
      unlisten = await listen<ScanProgress>("scan-progress", (event) => {
        if (event.payload.root_path === targetMount && volume?.mount_point === targetMount) {
          if (!rafScheduled) {
            rafScheduled = true;
            requestAnimationFrame(() => {
              progress = event.payload;
              rafScheduled = false;
            });
          }
        }
      });

      const node = await invoke<FileNode>("quick_check_directory", {
        path: targetMount,
      });

      if (volume?.mount_point === targetMount) {
        rootNode = node;
        currentNode = node;
        breadcrumbs = [node];
        cachedTimestamp = Math.floor(Date.now() / 1000);
        persistentSummary = {
          mount_point: targetMount,
          scan_timestamp: cachedTimestamp,
          total_bytes: node.size,
          file_count: node.child_count,
        };
        volumeCache.set(targetMount, {
          rootNode: node,
          currentNode: node,
          breadcrumbs: [node],
          timestamp: cachedTimestamp,
        });
        updateChart(node);
        loadCategorySummary(targetMount);
      }
    } catch (e: any) {
      const msg = String(e);
      if (!msg.includes("cancelled") && !msg.includes("canceled")) {
        console.error("Quick check failed for", targetMount, ":", e);
      }
    } finally {
      if (volume?.mount_point === targetMount) {
        scanning = false;
        scanningMount = null;
        unlisten?.();
        unlisten = null;
      }
    }
  }

  async function onVolumeChanged(newMount: string | null) {
    if (scanning && scanningMount !== newMount) {
      await stopScan();
    }
    progress = null;
    chart?.clear();

    if (newMount && volumeCache.has(newMount)) {
      const cached = volumeCache.get(newMount)!;
      rootNode = cached.rootNode;
      currentNode = cached.currentNode;
      breadcrumbs = cached.breadcrumbs;
      cachedTimestamp = cached.timestamp ?? null;
      scanning = false;
      updateChart(cached.currentNode);
      loadCategorySummary(newMount);
    } else if (newMount) {
      rootNode = null;
      currentNode = null;
      breadcrumbs = [];
      scanning = false;
      persistentSummary = null;
      cachedTimestamp = null;

      try {
        // Auto-load saved map directly as the default on volume selection
        const cached = await invoke<CachedScan | null>("get_cached_scan", { mountPoint: newMount });
        if (cached && volume?.mount_point === newMount) {
          rootNode = cached.root_node;
          currentNode = cached.root_node;
          breadcrumbs = [cached.root_node];
          cachedTimestamp = cached.scan_timestamp;
          persistentSummary = {
            mount_point: newMount,
            scan_timestamp: cached.scan_timestamp,
            total_bytes: cached.root_node.size,
            file_count: cached.root_node.child_count,
          };
          volumeCache.set(newMount, {
            rootNode: cached.root_node,
            currentNode: cached.root_node,
            breadcrumbs: [cached.root_node],
            timestamp: cached.scan_timestamp,
          });
          updateChart(cached.root_node);
          loadCategorySummary(newMount);
        } else if (volume?.mount_point === newMount) {
          const summary = await invoke<CachedScanSummary | null>("get_cached_scan_summary", { mountPoint: newMount });
          persistentSummary = summary;
          loadCategorySummary(newMount);
        }
      } catch (e) {
        console.warn("Failed to check disk scan cache:", e);
      }
    } else {
      rootNode = null;
      currentNode = null;
      breadcrumbs = [];
      scanning = false;
      persistentSummary = null;
      cachedTimestamp = null;
    }
  }

  async function drillDown(
    path: string,
    direction: "forward" | "backward" = "forward",
    clickCoords: { x: number; y: number } | null = null
  ) {
    if (clickCoords) {
      rippleCoord = { x: clickCoords.x, y: clickCoords.y, id: ++rippleCounter };
      setTimeout(() => {
        if (rippleCoord?.id === rippleCounter) rippleCoord = null;
      }, 550);
    }

    transitionDirection = direction;
    isTransitioning = true;

    // Check if node is already loaded in memory tree for instantaneous 0ms drill-down
    const existing = findNodeInTree(rootNode, path);
    if (existing && existing.children && existing.children.length > 0) {
      applyNavigation(existing, direction);
      return;
    }

    // Otherwise fetch deeper scan from backend
    try {
      const node = await invoke<FileNode>("scan_directory", { path, maxDepth: 2 });
      applyNavigation(node, direction);
    } catch (e) {
      console.error("Load directory failed:", e);
      isTransitioning = false;
      transitionDirection = null;
    }
  }

  function applyNavigation(node: FileNode, direction: "forward" | "backward") {
    // Progressive enhancement: modern View Transitions API with types
    if (typeof document !== "undefined" && "startViewTransition" in document) {
      try {
        (document as any).startViewTransition({
          update: () => {
            performNodeUpdate(node, direction);
          },
          types: [direction],
        });
      } catch {
        (document as any).startViewTransition(() => {
          performNodeUpdate(node, direction);
        });
      }
    } else {
      performNodeUpdate(node, direction);
    }

    setTimeout(() => {
      isTransitioning = false;
      transitionDirection = null;
    }, 450);
  }

  function performNodeUpdate(node: FileNode, direction: "forward" | "backward") {
    currentNode = node;
    if (direction === "forward") {
      if (!breadcrumbs.some(b => b.path === node.path)) {
        breadcrumbs = [...breadcrumbs, node];
      }
    } else {
      const idx = breadcrumbs.findIndex(b => b.path === node.path);
      if (idx !== -1) {
        breadcrumbs = breadcrumbs.slice(0, idx + 1);
      } else {
        breadcrumbs = [node];
      }
    }
    updateChart(node);
  }

  function navigateBreadcrumb(node: FileNode) {
    drillDown(node.path, "backward");
  }

  function navigateToParent() {
    if (breadcrumbs.length > 1) {
      const parent = breadcrumbs[breadcrumbs.length - 2];
      drillDown(parent.path, "backward");
    }
  }

  function handleKeyDown(e: KeyboardEvent) {
    if (errorModal.open) return;
    if (e.key === "Escape" && contextMenu.visible) {
      closeContextMenu();
      return;
    }
    if (e.key === "Escape" && isCategoryExplorerOpen) {
      e.preventDefault();
      isCategoryExplorerOpen = false;
      selectedCategory = null;
      return;
    }

    // Navigate up one folder level when Backspace or Cmd+Up is pressed (outside text inputs)
    if (
      (e.key === "Backspace" || (e.metaKey && e.key === "ArrowUp")) &&
      !["INPUT", "TEXTAREA"].includes((e.target as HTMLElement)?.tagName)
    ) {
      if (breadcrumbs.length > 1) {
        e.preventDefault();
        navigateToParent();
      }
    }
  }

  async function trashFile(path: string) {
    try {
      await invoke("trash_path", { path });
      contextMenu.visible = false;
      // Refresh current view
      if (currentNode) drillDown(currentNode.path, "forward");
    } catch (e) {
      showError("Move to Trash Failed", `Could not move to Trash:\n${e}`);
    }
  }

  async function openInFinder(path: string) {
    await invoke("open_in_finder", { path });
    contextMenu.visible = false;
  }

  function copyPath(path: string) {
    navigator.clipboard.writeText(path);
    contextMenu.visible = false;
  }

  function handleCategoryClick(cat: FileCategory) {
    if (selectedCategory === cat) {
      isCategoryExplorerOpen = !isCategoryExplorerOpen;
    } else {
      selectedCategory = cat;
      isCategoryExplorerOpen = true;
    }
    if (currentNode) {
      updateChart(currentNode);
    }
  }

  function handleClearCategoryFilter() {
    selectedCategory = null;
    isCategoryExplorerOpen = false;
    if (currentNode) {
      updateChart(currentNode);
    }
  }

  async function handleNavigateFromExplorer(item: CategoryItem) {
    isCategoryExplorerOpen = false;
    if (item.kind === "directory") {
      drillDown(item.path, "forward");
    } else if (item.parent_path) {
      drillDown(item.parent_path, "forward");
    }
  }

  async function handleTrashFromExplorer(item: CategoryItem) {
    await trashFile(item.path);
  }

  $effect(() => {
    initChart();
  });

  $effect(() => {
    // React to volume changes immediately
    const mount = volume?.mount_point ?? null;
    if (mount !== currentMountPoint) {
      currentMountPoint = mount;
      onVolumeChanged(mount);
    }
  });

  let fdaGranted = $state<boolean>(true);

  async function refreshFdaStatus() {
    try {
      if ($capabilities?.is_app_sandboxed !== false) return;
      fdaGranted = await invoke<boolean>("check_full_disk_access");
    } catch {
      fdaGranted = true;
    }
  }

  async function openFdaSettings() {
    try {
      if ($capabilities?.is_app_sandboxed !== false) return;
      await invoke("open_full_disk_access_settings");
    } catch (e) {
      console.error("Open FDA settings error:", e);
    }
  }

  onMount(() => {
    // Register keyboard nav once — not inside $effect which re-fires on every re-render
    window.addEventListener("keydown", handleKeyDown);
    window.addEventListener("focus", refreshFdaStatus);
    window.addEventListener("fp-theme-changed", handleThemeChanged);
    refreshFdaStatus();
  });

  onDestroy(() => {
    window.removeEventListener("keydown", handleKeyDown);
    window.removeEventListener("focus", refreshFdaStatus);
    window.removeEventListener("fp-theme-changed", handleThemeChanged);
    window.removeEventListener("resize", handleWindowResize);
    resizeObserver?.disconnect();
    chart?.dispose();
    unlisten?.();
    if (scanning) {
      stopScan();
    } else {
      scanningMount = null;
    }
  });

  function closeContextMenu() {
    contextMenu.visible = false;
  }
</script>

<svelte:window onclick={closeContextMenu} />

<div class="storage-map">
  <!-- Toolbar -->
  <div class="toolbar">
    <!-- Breadcrumbs with Smooth Transitions -->
    <div class="breadcrumbs">
      {#if rootNode && volume?.mount_point === currentMountPoint}
        {#if breadcrumbs.length > 1}
          <button class="crumb-btn-up" onclick={navigateToParent} aria-label="Go Up to Parent Directory (⌘↑ or Backspace)" title="Go Up to Parent Directory (⌘↑ or Backspace)">
            <span class="up-chevron">‹</span>
            <span class="up-text">Up</span>
          </button>
        {/if}

        <button
          class="crumb root-crumb"
          class:crumb-active={breadcrumbs.length === 1}
          onclick={() => drillDown(rootNode!.path, "backward")}
          title="Drive Root: {volume?.name ?? rootNode.name}"
        >
          <span class="crumb-icon">
            {#if volume?.kind === "sd_card"}📷{:else if volume?.kind === "usb"}🔌{:else if volume?.kind === "external_ssd"}⚡{:else}💻{/if}
          </span>
          <span class="crumb-text">{volume?.name ?? rootNode.name}</span>
        </button>

        {#each breadcrumbs.slice(1) as crumb, idx}
          <span class="crumb-sep">›</span>
          <button
            class="crumb"
            class:crumb-active={idx === breadcrumbs.length - 2}
            onclick={() => drillDown(crumb.path, "backward")}
            title="{crumb.path} ({formatBytes(crumb.size)})"
          >
            <span class="crumb-folder-icon">📁</span>
            <span class="crumb-text">{crumb.name}</span>
            {#if idx === breadcrumbs.length - 2}
              <span class="crumb-size-badge">{formatBytes(crumb.size)}</span>
            {/if}
          </button>
        {/each}
      {:else if scanning}
        <span class="scanning-status-chip">
          <span class="spin-dot"></span>
          {#if progress}
            Scanning {volume?.name}… {progress.files_scanned.toLocaleString()} files ({formatBytes(progress.bytes_scanned)})
          {:else}
            Indexing {volume?.name}…
          {/if}
        </span>
      {:else}
        <span style="color: var(--flashpulse-text-muted); font-size: 13px;">
          {volume ? `Ready to map ${volume.name}` : "Select a volume in the sidebar"}
        </span>
      {/if}
    </div>

    <!-- View Mode Switcher -->
    {#if rootNode && volume?.mount_point === currentMountPoint}
      <div class="map-view-switcher">
        <button
          class="map-view-tab"
          class:active={mapViewMode === "treemap"}
          onclick={() => setMapViewMode("treemap")}
          title="Interactive Treemap Canvas"
        >
          <span class="tab-icon">🗺️</span>
          <span>Treemap</span>
        </button>
        <button
          class="map-view-tab"
          class:active={mapViewMode === "containers"}
          onclick={() => setMapViewMode("containers")}
          title="Heavyweight Folders & Containers Grid"
        >
          <span class="tab-icon">📦</span>
          <span>Containers & Clusters</span>
          {#if heavyweightContainers.length > 0}
            <span class="tab-count-badge">{heavyweightContainers.length}</span>
          {/if}
        </button>
      </div>
    {/if}

    <div style="display: flex; gap: 8px; align-items: center; margin-left: auto;">
      {#if scanning}
        <button class="btn-ghost" onclick={stopScan} title="Stop current scan">
          ⏹ Stop
        </button>
      {:else}
        {#if rootNode && volume?.mount_point === currentMountPoint}
          <button class="btn-ghost btn-quick-check" onclick={startQuickCheck} title="Rapid check verifying only folders modified since last scan">
            ⚡ Quick Check
          </button>
        {/if}
        <button class="btn-primary" onclick={startScan} disabled={!volume}>
          {rootNode && volume?.mount_point === currentMountPoint ? "↻ Re-scan" : `Scan ${volume?.name ?? "Drive"}`}
        </button>
      {/if}
    </div>
  </div>

  <!-- Apple macOS 'About This Mac'-Style Storage Breakdown Proportion Bar -->
  {#if rootNode && volume?.mount_point === currentMountPoint}
    <div class="storage-bar-strip">
      <div class="storage-bar-track" role="region" aria-label="Storage breakdown by category">
        {#each storageGroupStats as g}
          {#if g.pct > 0.4}
            <button
              type="button"
              class="storage-bar-seg"
              class:active={selectedGroup?.id === g.id}
              style="width: {g.pct}%; background-color: {g.color};"
              onclick={() => toggleGroupFilter(g)}
              title="{g.icon} {g.name}: {formatBytes(g.bytes)} ({g.pct.toFixed(1)}%) — click to filter"
            ></button>
          {/if}
        {/each}
      </div>

      <div class="storage-bar-subrow">
        <div class="storage-bar-pills">
          {#each storageGroupStats as g}
            {#if g.bytes > 0}
              <button
                type="button"
                class="storage-cat-pill"
                class:selected={selectedGroup?.id === g.id}
                onclick={() => toggleGroupFilter(g)}
                title="Filter treemap to {g.name}"
              >
                <span class="cat-pill-dot" style="background-color: {g.color};"></span>
                <span class="cat-pill-icon">{g.icon}</span>
                <span class="cat-pill-name">{g.name}</span>
                <span class="cat-pill-size">{formatBytes(g.bytes)}</span>
                <span class="cat-pill-pct">({g.pct.toFixed(0)}%)</span>
              </button>
            {/if}
          {/each}
        </div>

        {#if selectedGroup}
          <button
            type="button"
            class="storage-bar-clear-pill"
            onclick={clearGroupFilter}
            title="Clear active category filter"
          >
            ✕ Clear filter
          </button>
        {/if}
      </div>
    </div>
  {/if}

  <!-- Non-intrusive Full Disk Access explainer when scanning Macintosh HD (/) without FDA -->
  {#if $capabilities?.is_app_sandboxed === false && volume?.mount_point === "/" && !fdaGranted}
    <div class="fda-map-notice">
      <div class="fda-map-notice-main">
        <PermissionExplainer
          compact={true}
          permissionName="Full Disk Access (macOS TCC)"
          whyNeeded="macOS Transparency, Consent, and Control (TCC) blocks apps from reading inside ~/Library, Mail, Messages, and Time Machine metadata when scanning Macintosh HD (/)."
          featuresGained={[
            "Complete byte-accurate treemap with zero skipped protected folders",
            "Accurate Safari, Mail, Xcode, and app cache size detection"
          ]}
          howToDisable="Toggle FlashPulse Drive off anytime in System Settings → Privacy & Security → Full Disk Access."
          systemSettingsPath="System Settings → Privacy & Security → Full Disk Access"
          isGranted={fdaGranted}
        />
      </div>
      <button type="button" class="btn-ghost fda-settings-btn" onclick={openFdaSettings}>
        <Icon name="external" size={13} />
        <span>Open System Settings</span>
      </button>
    </div>
  {/if}

  <!-- Saved Scan Status Strip: Displays last scan timestamp with quick update options -->
  {#if rootNode && cachedTimestamp && !scanning}
    <div class="saved-scan-status-strip">
      <div class="status-strip-left">
        <span class="status-pulse-dot"></span>
        <span class="status-strip-title">💾 Saved Map Loaded:</span>
        <span class="status-strip-time">{formatDate(cachedTimestamp)}</span>
        <span class="status-strip-stats">({formatBytes(rootNode.size)} · {rootNode.child_count.toLocaleString()} items indexed)</span>
        <span class="status-strip-badge">Auto-Restored (Zero Flash Wear)</span>
      </div>
      <div class="status-strip-actions">
        <button class="btn-strip-update" onclick={startQuickCheck} title="Scan only folders modified since this date to preserve flash health">
          ⚡ Quick Update (Delta)
        </button>
        <button class="btn-strip-rescan" onclick={startScan} title="Re-scan the entire drive from scratch">
          ↻ Re-Scan All
        </button>
      </div>
    </div>
  {/if}

  <!-- Directory Focus Ribbon: Provides spatial orientation, quick subfolder chips, and single-click drill down -->
  {#if rootNode && currentNode && !scanning}
    <div class="dir-focus-ribbon">
      <div class="dir-focus-left">
        <div class="dir-focus-badge">
          <span class="dir-focus-icon">📁</span>
          <div class="dir-focus-info">
            <div class="dir-focus-name-row">
              <span class="dir-focus-name">{currentNode.name}</span>
              {#if rootNode.size > 0 && currentNode.path !== rootNode.path}
                <span class="dir-focus-pct">
                  {((currentNode.size / rootNode.size) * 100).toFixed(1)}% of drive
                </span>
              {/if}
            </div>
            <span class="dir-focus-meta">
              {formatBytes(currentNode.size)}
              {#if currentNode.child_count > 0}
                · {currentNode.child_count.toLocaleString()} {currentNode.child_count === 1 ? 'item' : 'items'}
              {/if}
              {#if currentNode.last_modified}
                · Modified {formatDate(currentNode.last_modified)}
              {/if}
            </span>
          </div>
        </div>
      </div>

      <!-- Quick Subfolder Jump Chips -->
      {#if subdirectories.length > 0}
        <div class="dir-chips-wrap">
          <span class="dir-chips-label">Subfolders:</span>
          <div class="dir-chips-scroll">
            {#each subdirectories as sub}
              <button
                class="dir-chip"
                onclick={() => drillDown(sub.path, "forward")}
                title="Drill down into {sub.name} ({formatBytes(sub.size)})"
              >
                <span class="dir-chip-icon">📂</span>
                <span class="dir-chip-name">{sub.name}</span>
                <span class="dir-chip-size">{formatBytes(sub.size)}</span>
              </button>
            {/each}
          </div>
        </div>
      {/if}

      <div class="dir-focus-actions">
        <button class="btn-dir-action" onclick={() => openInFinder(currentNode!.path)} aria-label="Reveal in Finder" title="Reveal in Finder">
          🔍 Reveal
        </button>
        <button class="btn-dir-action" onclick={() => copyPath(currentNode!.path)} aria-label="Copy full directory path" title="Copy full directory path">
          📋 Path
        </button>
      </div>
    </div>
  {/if}

  <!-- Heavyweight Clusters Quick-Jump Ribbon (Visible when in Treemap mode) -->
  {#if mapViewMode === "treemap" && heavyweightContainers.length > 0 && !scanning}
    <div class="heavy-quick-ribbon">
      <span class="ribbon-title">⚡ Top Storage Clusters:</span>
      <div class="ribbon-scroll">
        {#each heavyweightContainers.slice(0, 8) as hc}
          <button
            class="ribbon-cluster-chip"
            onclick={() => drillDown(hc.path, "forward")}
            title="Jump directly to {hc.name} ({formatBytes(hc.size)})"
          >
            <span class="chip-icon">{hc.icon}</span>
            <span class="chip-name">{hc.name}</span>
            <span class="chip-size">{formatBytes(hc.size)}</span>
            <span class="chip-arrow">↗</span>
          </button>
        {/each}
        <button
          class="ribbon-view-all-btn"
          onclick={() => setMapViewMode("containers")}
          title="Open complete Heavyweight Containers & Clusters view"
        >
          View All Clusters ({heavyweightContainers.length}) ▸
        </button>
      </div>
    </div>
  {/if}

  <!-- Treemap with Animated Viewport & Tactile Click Ripple -->
  <div class="chart-wrapper" style={mapViewMode === "treemap" ? "" : "display: none;"}>
    <!-- Non-blocking background scan banner when map is active: user can still click around! -->
    {#if scanning && rootNode}
      <div class="scanning-floating-hud">
        <div class="hud-left">
          <div class="mini-radar">
            <div class="mini-radar-sweep"></div>
            <span class="mini-radar-core">⚡</span>
          </div>
          <div class="hud-stats">
            <span class="hud-status-title">Indexing {volume?.name ?? "Storage"} in background:</span>
            <span class="hud-metrics">
              <strong>{progress ? progress.files_scanned.toLocaleString() : "0"}</strong> files
              · <strong>{progress ? formatBytes(progress.bytes_scanned) : "0 B"}</strong>
            </span>
            {#if progress?.current_path}
              <span class="hud-path" title={progress.current_path}>
                {progress.current_path.replace(volume?.mount_point ?? '', '').replace(/^\//, '') || progress.current_path}
              </span>
            {/if}
          </div>
        </div>
        <div class="hud-right">
          <button type="button" class="btn-cancel-mini" onclick={stopScan} title="Stop background indexing">
            ✕ Stop Scan
          </button>
        </div>
      </div>
    {/if}

    {#if selectedCategory && CATEGORY_INFO[selectedCategory]}
      <div class="category-spotlight-banner">
        <div class="spotlight-left">
          <span
            class="spotlight-chip"
            style="background: {CATEGORY_INFO[selectedCategory].color}25; border-color: {CATEGORY_INFO[selectedCategory].color}66; color: {CATEGORY_INFO[selectedCategory].color};"
          >
            <span class="spotlight-icon">{CATEGORY_INFO[selectedCategory].icon}</span>
            <span class="spotlight-label">{CATEGORY_INFO[selectedCategory].label}</span>
          </span>
          {#if categoryTotals.get(selectedCategory)}
            <span class="spotlight-metric">
              {formatBytes(categoryTotals.get(selectedCategory)!.totalSize)}
              · {categoryTotals.get(selectedCategory)!.count.toLocaleString()} {categoryTotals.get(selectedCategory)!.count === 1 ? "item" : "items"}
            </span>
          {/if}
        </div>
        <div class="spotlight-right">
          <button
            type="button"
            class="spotlight-action-btn"
            onclick={() => isCategoryExplorerOpen = !isCategoryExplorerOpen}
          >
            {isCategoryExplorerOpen ? "Hide File List ▾" : "Browse Files & Folders ↗"}
          </button>
          <button
            type="button"
            class="spotlight-close-btn"
            onclick={handleClearCategoryFilter}
            title="Clear category filter"
          >
            ✕
          </button>
        </div>
      </div>
    {/if}

    <div
      class="chart-area"
      class:drilling-forward={transitionDirection === "forward" && isTransitioning}
      class:drilling-backward={transitionDirection === "backward" && isTransitioning}
      bind:this={chartContainer}
    ></div>

    <!-- Tactile Ethereal Ripple expanding on click -->
    {#if rippleCoord}
      <div
        class="drill-ripple"
        style="left: {rippleCoord.x}px; top: {rippleCoord.y}px;"
      ></div>
    {/if}

    <!-- Visual baseline boundary bar to ensure clean margin from bottom of window -->
    {#if currentNode}
      <div class="map-bottom-boundary-bar">
        <span class="boundary-label">
          <span class="boundary-icon">🗺️</span>
          <span class="boundary-name">{currentNode.name}</span>
          <span class="boundary-dot">·</span>
          <span class="boundary-size">{formatBytes(currentNode.size)}</span>
          {#if currentNode.kind === "directory" && (currentNode.child_count > 0 || (currentNode.children && currentNode.children.length > 0))}
            <span class="boundary-dot">·</span>
            <span class="boundary-items">{(currentNode.children?.length ?? currentNode.child_count).toLocaleString()} items mapped</span>
          {/if}
        </span>
        <span class="boundary-hint">
          Click folders to drill down · Press <kbd>Backspace</kbd> or <strong>↑ Up</strong> to go back
        </span>
      </div>
    {/if}
  </div>

  <!-- Heavyweight Storage Clusters & Folders Grid (Visible when in Containers mode) -->
  {#if mapViewMode === "containers"}
    <div class="containers-hub-view">
      <div class="containers-hub-header">
        <div class="hub-header-left">
          <span class="hub-title-icon">📦</span>
          <div>
            <h3 class="hub-title">Heavyweight Folders & Containers</h3>
            <p class="hub-sub">
              The largest structural storage hubs and directory clusters discovered on <strong>{volume?.name}</strong>.
              Click any container card to drill directly into that folder in the Treemap or reveal in Finder.
            </p>
          </div>
        </div>
        <div class="hub-header-stats">
          <span class="hub-stat-pill">
            <strong>{heavyweightContainers.length}</strong> top clusters
          </span>
          <span class="hub-stat-pill">
            <strong>{formatBytes(heavyweightContainers.reduce((acc, c) => acc + c.size, 0))}</strong> combined
          </span>
          <button class="btn-return-treemap" onclick={() => setMapViewMode("treemap")}>
            🗺️ Return to Treemap
          </button>
        </div>
      </div>

      {#if heavyweightContainers.length > 0}
        <div class="containers-grid">
          {#each heavyweightContainers as hc (hc.path)}
            {@const dominantMeta = CATEGORY_INFO[hc.dominantCategory]}
            {@const dominantColor = FILE_COLORS[hc.dominantCategory] ?? "#6366f1"}
            {@const hwSafety = evaluateHeavyweightSafety(hc)}
            <div class="container-card-box" style="--cluster-accent: {dominantColor};">
              <div class="card-glow-bar" style="background: linear-gradient(90deg, {dominantColor}, #6366f1);"></div>

              <!-- Top Header -->
              <div class="card-header-row">
                <div class="card-icon-title">
                  <span class="card-icon-box" style="background: {dominantColor}18; border-color: {dominantColor}44;">
                    {hc.icon}
                  </span>
                  <div class="card-title-group">
                    <div class="card-name-row">
                      <span class="card-name" title={hc.name}>{hc.name}</span>
                      <span class="cluster-safety-pill {hwSafety.tier}">
                        {hwSafety.badgeIcon} {hwSafety.badgeLabel}
                      </span>
                    </div>
                    <div class="card-path" title={hc.path}>{hc.path}</div>
                  </div>
                </div>

                <div class="card-size-group">
                  <span class="card-size-val" style="color: {dominantColor};">{formatBytes(hc.size)}</span>
                  <span class="card-pct-badge">{hc.pctOfDrive.toFixed(1)}% of drive</span>
                </div>
              </div>

              <!-- Capacity Progress Track -->
              <div class="card-capacity-track" title="{hc.pctOfDrive.toFixed(1)}% of total drive space">
                <div
                  class="card-capacity-fill"
                  style="width: {Math.max(hc.pctOfDrive, 2)}%; background: linear-gradient(90deg, {dominantColor}, #38bdf8);"
                ></div>
              </div>

              <!-- Multi-Category Composition Breakdown -->
              {#if hc.categoryBreakdown.length > 0}
                <div class="card-breakdown-section">
                  <div class="card-breakdown-bar">
                    {#each hc.categoryBreakdown as catItem}
                      <div
                        class="breakdown-segment"
                        style="width: {Math.max(catItem.pct, 3)}%; background: {FILE_COLORS[catItem.category] ?? '#94a3b8'};"
                        title="{CATEGORY_INFO[catItem.category]?.shortLabel ?? catItem.category}: {formatBytes(catItem.bytes)} ({catItem.pct.toFixed(1)}%)"
                      ></div>
                    {/each}
                  </div>
                  <div class="card-breakdown-chips">
                    {#each hc.categoryBreakdown.slice(0, 3) as catItem}
                      <span class="breakdown-chip">
                        <span class="chip-dot" style="background: {FILE_COLORS[catItem.category] ?? '#94a3b8'};"></span>
                        <span class="chip-cat-name">{CATEGORY_INFO[catItem.category]?.shortLabel ?? catItem.category}</span>
                        <span class="chip-cat-pct">{catItem.pct.toFixed(0)}%</span>
                      </span>
                    {/each}
                  </div>
                </div>
              {/if}

              <!-- Subdirectory / Heavy Children Preview -->
              {#if hc.topChildren.length > 0}
                <div class="card-preview-section">
                  <span class="preview-label">Largest items inside:</span>
                  <div class="preview-pills-row">
                    {#each hc.topChildren as child}
                      <div class="preview-pill" title="{child.name} ({formatBytes(child.size)})">
                        <span class="preview-pill-icon">{child.kind === 'directory' ? '📁' : '📄'}</span>
                        <span class="preview-pill-name">{child.name}</span>
                        <span class="preview-pill-size">{formatBytes(child.size)}</span>
                      </div>
                    {/each}
                  </div>
                </div>
              {/if}

              <!-- Action Buttons Footer -->
              <div class="card-footer-actions">
                <button
                  class="btn-card-drill"
                  onclick={() => jumpToContainerInTreemap(hc.path)}
                  title="Zoom directly into this container in the Treemap"
                >
                  🗺️ Jump into Treemap
                </button>
                <button
                  class="btn-card-sub"
                  onclick={() => openInFinder(hc.path)}
                  title="Reveal folder in macOS Finder"
                >
                  🔍 Finder
                </button>
                <button
                  class="btn-card-sub"
                  onclick={() => copyPath(hc.path)}
                  title="Copy folder path"
                >
                  📋 Path
                </button>
              </div>
            </div>
          {/each}
        </div>
      {:else}
        <div class="hub-empty">
          <span class="hub-empty-icon">📦</span>
          <div class="hub-empty-title">Scan {volume?.name ?? "this drive"} to map containers</div>
          <div class="hub-empty-sub">Click <strong>Scan Drive</strong> above to index files and extract top container clusters.</div>
        </div>
      {/if}
    </div>
  {/if}

  <!-- Hover tooltip -->
  {#if hoveredNode && !contextMenu.visible}
    {@const catMeta = hoveredNode.file_type ? CATEGORY_INFO[hoveredNode.file_type] : null}
    {@const catColor = hoveredNode.file_type ? (FILE_COLORS[hoveredNode.file_type] ?? "#94a3b8") : "#94a3b8"}
    {@const nodeSafety = (hoveredNode.kind !== "directory" && hoveredNode.path) ? evaluateFileSafety(hoveredNode.path, hoveredNode.file_type) : null}

    <div class="treemap-tooltip" style="left: {tooltip.x}px; top: {tooltip.y}px;">
      <div class="tooltip-header-row">
        <span class="tooltip-title">{hoveredNode.name}</span>
        {#if catMeta && hoveredNode.kind !== "directory"}
          <span class="tooltip-cat-pill" style="color: {catColor}; background: {catColor}18; border-color: {catColor}44;">
            {catMeta.icon} {catMeta.shortLabel}
          </span>
        {/if}
      </div>

      <div class="tooltip-size-row">
        <span class="tooltip-size">{formatBytes(hoveredNode.size)}</span>
        {#if rootNode && rootNode.size > 0}
          <span class="tooltip-pct">({((hoveredNode.size / rootNode.size) * 100).toFixed(1)}% of drive)</span>
        {/if}
        {#if hoveredNode.kind === "directory" && hoveredNode.child_count > 0}
          <span class="tooltip-items">· {hoveredNode.child_count.toLocaleString()} items</span>
        {/if}
      </div>

      {#if nodeSafety}
        <div class="tooltip-safety-box {nodeSafety.tier}">
          <span class="tooltip-safety-badge">{nodeSafety.badgeIcon} {nodeSafety.badgeLabel}</span>
          <span class="tooltip-safety-expl">{nodeSafety.explanation}</span>
        </div>
      {:else if hoveredNode.kind === "directory"}
        <div class="tooltip-dir-hint">
          <span>📁 Folder · Click to zoom in</span>
        </div>
      {/if}

      {#if hoveredNode.last_modified}
        <div class="tooltip-modified">
          Modified {formatDate(hoveredNode.last_modified)}
        </div>
      {/if}
    </div>
  {/if}

  <!-- Context menu -->
  {#if contextMenu.visible && contextMenu.node}
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="context-menu"
      style="left: {contextMenu.x}px; top: {contextMenu.y}px;"
      onclick={(e) => e.stopPropagation()}
      role="menu"
      tabindex="-1"
    >
      <div class="ctx-header">{contextMenu.node.name}</div>
      <button onclick={() => openInFinder(contextMenu.node!.path)}>🔍 Reveal in Finder</button>
      <button onclick={() => copyPath(contextMenu.node!.path)}>📋 Copy Path</button>
      {#if contextMenu.node.file_type}
        <button onclick={() => { handleCategoryClick(contextMenu.node!.file_type); contextMenu.visible = false; }}>
          🏷️ View All {CATEGORY_INFO[contextMenu.node.file_type]?.shortLabel ?? contextMenu.node.file_type}
        </button>
      {/if}
      <div class="ctx-separator"></div>
      <button class="ctx-danger" onclick={() => trashFile(contextMenu.node!.path)}>
        🗑 Move to Trash
      </button>
    </div>
  {/if}

  <!-- Non-blocking background scanning state when NO map has been loaded yet -->
  {#if scanning && !rootNode}
    <div class="scanning-hud-empty">
      <div class="scanner-visual">
        <div class="radar-circle"></div>
        <div class="radar-sweep"></div>
        <div class="radar-core">⚡</div>
      </div>

      <h2 class="scan-title">
        Scanning {volume?.name ?? "Storage"}
      </h2>
      <p class="scan-subtitle">
        <code>{volume?.mount_point}</code> · Indexing in background. You can freely switch tabs or inspect other volumes while this completes.
      </p>

      <div class="scan-metrics-grid">
        <div class="scan-metric-card">
          <div class="metric-val">{progress ? progress.files_scanned.toLocaleString() : "0"}</div>
          <div class="metric-lbl">Files Scanned</div>
        </div>
        <div class="scan-metric-card">
          <div class="metric-val">{progress ? progress.dirs_scanned.toLocaleString() : "0"}</div>
          <div class="metric-lbl">Folders Indexed</div>
        </div>
        <div class="scan-metric-card">
          <div class="metric-val">{progress ? formatBytes(progress.bytes_scanned) : "0 B"}</div>
          <div class="metric-lbl">Data Calculated</div>
        </div>
      </div>

      <div class="scan-path-container">
        <span class="scan-path-lbl">Active:</span>
        <span class="scan-path-text">
          {#if progress?.current_path}
            [{volume?.name}] {progress.current_path.replace(volume?.mount_point ?? '', '').replace(/^\//, '') || progress.current_path}
          {:else}
            Initializing crawler...
          {/if}
        </span>
      </div>

      <!-- Live Educational Scan Ticker: Learn flash physics and empirical tells while waiting -->
      <ScanLearningTicker onOpenResearchLibrary={() => onOpenResearchLibrary?.()} />

      <button class="btn-cancel-scan" onclick={stopScan}>
        Cancel Scan
      </button>
    </div>
  {/if}

  <!-- Ready to Scan / Empty state -->
  {#if !rootNode && !scanning}
    <div class="empty-state">
      <div class="ready-card">
        <div class="empty-icon">
          <Icon name={volumeIconName(volume?.kind)} size={42} />
        </div>
        <h2 class="ready-title">{volume ? volume.name : "Visualize Your Storage"}</h2>

        {#if volume}
          <div class="ready-badges">
            <span class="ready-pill kind">
              {#if volume.kind === "sd_card"}SDXC Removable Card{:else if volume.kind === "usb"}USB Removable Media{:else if volume.kind === "external_ssd"}External High-Speed SSD{:else}APFS System Storage{/if}
            </span>
            <span class="ready-pill proto">{volume.bus_protocol ?? (volume.kind === "internal" ? "Apple NVMe" : "Removable")}</span>
            <span class="ready-pill fs">{volume.file_system}</span>
            {#if volume.allocation_block_size}
              {@const clusterKb = Math.round(volume.allocation_block_size / 1024)}
              <span class="ready-pill cluster" title="Filesystem Cluster / Allocation Block Size">
                ⚡ Current: {clusterKb >= 1024 ? `${clusterKb / 1024} MB` : `${clusterKb} KB`} Clusters
              </span>
            {/if}
          </div>

          <div class="ready-space-row">
            <div class="ready-bar-bg">
              <div
                class="ready-bar-fill"
                style="width: {((volume.used_space / (volume.total_space || 1)) * 100).toFixed(1)}%;"
              ></div>
            </div>
            <div class="ready-space-labels">
              <span><strong>{formatBytes(volume.used_space)}</strong> used</span>
              <span><strong>{formatBytes(volume.available_space)}</strong> free of {formatBytes(volume.total_space)}</span>
            </div>
          </div>

          <p class="ready-desc">
            Ready to index directory hierarchy and generate an interactive treemap for <code>{volume.mount_point}</code>. Multi-threaded scanning operates in read-only mode and preserves your drive integrity.
          </p>

          {#if persistentSummary}
            <div class="cached-card-alert">
              <div class="cached-badge-row">
                <span class="cached-pill">💾 Cached Scan Log Available</span>
                <span class="cached-date">{formatDate(persistentSummary.scan_timestamp)}</span>
              </div>
              <div class="cached-details">
                <strong>{persistentSummary.file_count.toLocaleString()}</strong> files ({formatBytes(persistentSummary.total_bytes)}) previously indexed and stored on disk.
              </div>
              <div class="cached-actions-row">
                <button class="btn-primary btn-load-cache" onclick={loadFromDiskCache}>
                  ⚡ Load Saved Map (Instant)
                </button>
                <button class="btn-secondary btn-quick-delta" onclick={startQuickCheck}>
                  ⚡ Quick Check (Delta)
                </button>
              </div>
            </div>
          {/if}

          <button class="btn-primary btn-hero-scan" onclick={startScan}>
            {persistentSummary ? "↻ Full Re-Scan from Scratch" : `⚡ Scan ${volume.name}`}
          </button>

          <!-- Storage Facts while ready -->
          <div class="ready-ticker-wrap">
            <ScanLearningTicker onOpenResearchLibrary={() => onOpenResearchLibrary?.()} />
          </div>
        {:else}
          <p class="ready-desc">
            Select a volume from the left sidebar to explore what's using disk space.
          </p>
        {/if}
      </div>
    </div>
  {/if}

  <!-- Interactive Category File & Folder Explorer Drawer -->
  <CategoryExplorer
    category={selectedCategory}
    {rootNode}
    {currentNode}
    {volume}
    isOpen={isCategoryExplorerOpen}
    onClose={() => isCategoryExplorerOpen = false}
    onSelectCategory={(cat) => {
      selectedCategory = cat;
      if (currentNode) updateChart(currentNode);
    }}
    onNavigateToItem={handleNavigateFromExplorer}
    onTrashItem={handleTrashFromExplorer}
    onRevealInFinder={openInFinder}
  />
</div>

<!-- Non-blocking error modal — replaces alert() for trash/operation errors -->
<ConfirmModal
  open={errorModal.open}
  mode="error"
  title={errorModal.title}
  message={errorModal.message}
  confirmLabel="OK"
  onClose={() => errorModal.open = false}
/>

<style lang="postcss">
  @import "./storage-map/storageMap.css";
</style>
