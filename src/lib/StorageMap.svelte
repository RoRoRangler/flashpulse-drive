<script lang="ts">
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

  interface StorageGroup {
    id: string;
    name: string;
    icon: string;
    color: string;
    categories: FileCategory[];
  }

  const STORAGE_GROUPS: StorageGroup[] = [
    {
      id: "developer",
      name: "Developer / Code",
      icon: "💻",
      color: "#06b6d4",
      categories: ["developer", "xcode_data"],
    },
    {
      id: "applications",
      name: "Apps & Binaries",
      icon: "📦",
      color: "#3b82f6",
      categories: ["application"],
    },
    {
      id: "media",
      name: "Media & Videos",
      icon: "🎬",
      color: "#f59e0b",
      categories: ["video", "media_raw", "creative_3d", "image", "audio"],
    },
    {
      id: "documents",
      name: "Documents",
      icon: "📄",
      color: "#10b981",
      categories: ["document", "database_log"],
    },
    {
      id: "system",
      name: "System / Virtualization",
      icon: "⚙️",
      color: "#8b5cf6",
      categories: ["virtualization", "system_cache"],
    },
    {
      id: "other",
      name: "Other",
      icon: "📁",
      color: "#64748b",
      categories: ["archive", "other"],
    },
  ];

  interface StorageGroupStat extends StorageGroup {
    bytes: number;
    pct: number;
    count: number;
  }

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

  function isLightTheme(): boolean {
    if (typeof document === "undefined") return false;
    const explicit = document.documentElement.dataset.theme;
    if (explicit === "light") return true;
    if (explicit === "dark") return false;
    return typeof window !== "undefined" && (window.matchMedia?.("(prefers-color-scheme: light)").matches ?? false);
  }

  function handleThemeChanged() {
    if (currentNode) {
      updateChart(currentNode);
    }
  }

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

  // Convert FileNode tree to ECharts treemap format with category spotlighting
  function toEChartsData(node: FileNode, light: boolean): object {
    let isCategoryMatch = true;
    if (selectedGroup) {
      isCategoryMatch = selectedGroup.categories.includes(node.file_type);
    } else if (selectedCategory) {
      isCategoryMatch = node.file_type === selectedCategory;
    }

    const baseColor = node.kind === "directory"
      ? (light ? "rgba(99, 102, 241, 0.14)" : "rgba(99, 102, 241, 0.25)")
      : FILE_COLORS[node.file_type] ?? "#a8a29e";

    let nodeColor = baseColor;
    let nodeBorderColor = light ? "rgba(15, 23, 42, 0.10)" : "rgba(255, 255, 255, 0.06)";
    let nodeBorderWidth = 1;

    if (selectedGroup || selectedCategory) {
      if (isCategoryMatch) {
        const accent = selectedGroup?.color ?? (CATEGORY_INFO[selectedCategory!]?.color ?? "#6366f1");
        nodeColor = node.kind === "directory"
          ? accent + "99"
          : accent;
        nodeBorderColor = light ? "#1e1b4b" : "#ffffff";
        nodeBorderWidth = 2;
      } else if (node.kind !== "directory") {
        nodeColor = light ? "rgba(148, 163, 184, 0.24)" : "rgba(71, 85, 105, 0.18)"; // dimmed non-matching file
        nodeBorderColor = light ? "rgba(15, 23, 42, 0.05)" : "rgba(255, 255, 255, 0.02)";
      }
    }

    return {
      name: node.name,
      value: node.size,
      path: node.path,
      fileType: node.file_type,
      kind: node.kind,
      childCount: node.child_count,
      lastModified: node.last_modified,
      itemStyle: {
        color: nodeColor,
        borderColor: nodeBorderColor,
        borderWidth: nodeBorderWidth,
      },
      children: node.children?.map(c => toEChartsData(c, light)) ?? [],
    };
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
    const light = isLightTheme();
    const option: echarts.EChartsOption = {
      backgroundColor: "transparent",
      animation: true,
      animationDuration: 550,
      animationEasing: "cubicOut",
      animationDurationUpdate: 550,
      animationEasingUpdate: "cubicInOut",
      series: [{
        type: "treemap",
        id: "flashpulse-treemap-series",
        left: 16,
        right: 16,
        top: 14,
        bottom: 38,
        width: "auto",
        height: "auto",
        data: node.children?.map(c => toEChartsData(c, light)) ?? [toEChartsData(node, light)],
        roam: false,
        nodeClick: false, // handled manually with smooth drillDown
        breadcrumb: { show: false }, // using custom macOS animated path bar
        label: {
          show: true,
          padding: [6, 10],
          overflow: "truncate",
          formatter: (params: any) => {
            const n = params.data;
            if (!n || !n.name) return "";
            const size = formatBytes(n.value);
            return n.value > 50_000_000
              ? `${n.name}\n${size}`
              : n.name;
          },
          fontSize: 12,
          fontWeight: 600,
          color: "#ffffff",
          textShadowBlur: light ? 3 : 4,
          textShadowColor: light ? "rgba(15,23,42,0.72)" : "rgba(0,0,0,0.85)",
        },
        upperLabel: {
          show: true,
          padding: [0, 10],
          height: 28,
          fontSize: 12,
          fontWeight: "bold",
          color: light ? "#0f172a" : "rgba(255,255,255,0.95)",
          backgroundColor: light ? "rgba(241, 245, 249, 0.92)" : "rgba(18, 22, 34, 0.78)",
          borderRadius: [8, 8, 0, 0],
          formatter: (params: any) => params.data?.name || "",
        },
        itemStyle: {
          borderRadius: 8,
          gapWidth: 3,
          borderColor: light ? "rgba(15, 23, 42, 0.12)" : "rgba(255,255,255,0.12)",
          borderWidth: 1.5,
        },
        emphasis: {
          label: { fontSize: 13, fontWeight: "bold" },
          itemStyle: {
            borderColor: light ? "rgba(79, 70, 229, 0.90)" : "rgba(165, 180, 252, 0.9)",
            borderWidth: 2,
            shadowBlur: 16,
            shadowColor: light ? "rgba(79, 70, 229, 0.25)" : "rgba(99, 102, 241, 0.45)",
          },
        },
        levels: [
          { itemStyle: { borderWidth: 3, borderColor: light ? "rgba(15, 23, 42, 0.22)" : "rgba(255,255,255,0.22)", gapWidth: 4, borderRadius: 10 } },
          { itemStyle: { borderWidth: 2, borderColor: light ? "rgba(15, 23, 42, 0.14)" : "rgba(255,255,255,0.12)", gapWidth: 3, borderRadius: 6 } },
          { itemStyle: { borderWidth: 1, borderColor: light ? "rgba(15, 23, 42, 0.08)" : "rgba(0,0,0,0.35)", gapWidth: 2, borderRadius: 4 } },
        ],
      }],
    };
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

  function findNodeInTree(root: FileNode | null, targetPath: string): FileNode | null {
    if (!root) return null;
    if (root.path === targetPath) return root;
    if (root.children) {
      for (const child of root.children) {
        const found = findNodeInTree(child, targetPath);
        if (found) return found;
      }
    }
    return null;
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
          <button class="crumb-btn-up" onclick={navigateToParent} title="Go Up to Parent Directory (⌘↑ or Backspace)">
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
        <button class="btn-dir-action" onclick={() => openInFinder(currentNode!.path)} title="Reveal in Finder">
          🔍 Reveal
        </button>
        <button class="btn-dir-action" onclick={() => copyPath(currentNode!.path)} title="Copy full directory path">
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

<style>
  .storage-map {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    width: 100%;
    position: relative;
  }

  .toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 24px;
    background: var(--fp-bg-card);
    backdrop-filter: blur(24px);
    -webkit-backdrop-filter: blur(24px);
    border-bottom: 1px solid var(--fp-border);
    gap: 12px;
    min-height: 52px;
    flex-wrap: wrap;
  }

  .toolbar-idle-hint {
    color: var(--fp-text-muted);
    font-size: 13px;
  }

  .toolbar-actions {
    display: flex;
    gap: 8px;
    align-items: center;
    margin-left: auto;
  }

  .btn-scan-action {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .scanning-status-chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 3px 8px;
    border-radius: 6px;
    background: var(--fp-accent-soft);
    border: 1px solid rgba(99, 102, 241, 0.30);
    color: var(--fp-accent-text);
    font-size: 12px;
    font-weight: 500;
    white-space: nowrap;
  }

  .spin-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--fp-accent);
    box-shadow: 0 0 8px var(--fp-accent);
    will-change: transform, opacity;
    animation: pulse-dot 1.2s infinite ease-in-out;
  }

  @keyframes pulse-dot {
    0%, 100% { transform: scale(0.8); opacity: 0.6; }
    50%       { transform: scale(1.3); opacity: 1; }
  }

  .breadcrumbs {
    display: flex;
    align-items: center;
    gap: 6px;
    flex: 1;
    min-width: 0;
    overflow-x: auto;
    scrollbar-width: none;
    font-size: 13px;
    padding: 2px 0;
  }
  .breadcrumbs::-webkit-scrollbar {
    display: none;
  }

  .crumb-btn-up {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    padding: 3px 8px 3px 5px;
    border-radius: 6px;
    background: var(--fp-accent-soft);
    border: 1px solid rgba(99, 102, 241, 0.35);
    color: var(--fp-accent-text);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s cubic-bezier(0.16, 1, 0.3, 1);
    flex-shrink: 0;
  }
  .crumb-btn-up:hover {
    background: rgba(99, 102, 241, 0.24);
    color: var(--fp-text-primary);
    border-color: var(--fp-accent);
    transform: translateX(-1px);
  }
  .up-chevron {
    font-size: 14px;
    font-weight: 700;
    line-height: 1;
  }
  .up-text {
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .crumb {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    background: var(--fp-bg-subtle);
    border: 1px solid var(--fp-border);
    cursor: pointer;
    color: var(--fp-text-secondary);
    padding: 3px 8px;
    border-radius: 6px;
    font-size: 12px;
    white-space: nowrap;
    max-width: 220px;
    flex-shrink: 0;
    transition: all 0.15s ease;
    animation: crumbSlideIn 0.2s cubic-bezier(0.16, 1, 0.3, 1);
  }
  .crumb:hover {
    background: var(--fp-surface-hover);
    color: var(--fp-text-primary);
    border-color: var(--fp-border-strong);
    transform: translateY(-1px);
  }
  .crumb.crumb-active {
    background: var(--fp-accent-soft);
    border-color: rgba(99, 102, 241, 0.42);
    color: var(--fp-accent-text);
    font-weight: 600;
  }
  .crumb-icon, .crumb-folder-icon {
    display: inline-flex;
    align-items: center;
    line-height: 1;
  }
  .crumb-text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .crumb-size-badge {
    background: var(--fp-accent-soft);
    color: var(--fp-accent-text);
    font-size: 10px;
    font-weight: 600;
    padding: 1px 5px;
    border-radius: 4px;
    margin-left: 2px;
  }
  .crumb-sep {
    color: var(--fp-text-muted);
    font-size: 13px;
    font-weight: 600;
    margin: 0 1px;
    user-select: none;
    flex-shrink: 0;
  }

  @keyframes crumbSlideIn {
    from {
      opacity: 0;
      transform: translateX(-4px);
    }
    to {
      opacity: 1;
      transform: translateX(0);
    }
  }

  /* Directory Focus Ribbon */
  .dir-focus-ribbon {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 6px 16px;
    background: var(--fp-bg-card);
    backdrop-filter: blur(16px);
    -webkit-backdrop-filter: blur(16px);
    border-bottom: 1px solid var(--fp-border);
    min-height: 38px;
    flex-wrap: nowrap;
    overflow: hidden;
    z-index: 5;
  }

  .dir-focus-left {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
  }

  .dir-focus-badge {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .dir-focus-icon {
    font-size: 16px;
    line-height: 1;
  }
  .dir-focus-info {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .dir-focus-name-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .dir-focus-name {
    font-size: 13px;
    font-weight: 700;
    color: var(--fp-text-primary);
    max-width: 220px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .dir-focus-pct {
    font-size: 10px;
    font-weight: 600;
    background: var(--fp-accent-soft);
    color: var(--fp-accent-text);
    border: 1px solid rgba(99, 102, 241, 0.35);
    padding: 1px 5px;
    border-radius: 4px;
  }
  .dir-focus-meta {
    font-size: 11px;
    color: var(--fp-text-muted);
  }

  .dir-chips-wrap {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: 1;
    min-width: 0;
  }
  .dir-chips-label {
    font-size: 11px;
    font-weight: 600;
    color: var(--fp-text-muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
    flex-shrink: 0;
  }
  .dir-chips-scroll {
    display: flex;
    align-items: center;
    gap: 6px;
    overflow-x: auto;
    scrollbar-width: none;
    padding: 2px 0;
  }
  .dir-chips-scroll::-webkit-scrollbar {
    display: none;
  }
  .dir-chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 3px 8px;
    border-radius: 6px;
    background: var(--fp-bg-subtle);
    border: 1px solid var(--fp-border);
    color: var(--fp-text-secondary);
    font-size: 11px;
    cursor: pointer;
    white-space: nowrap;
    transition: all 0.15s cubic-bezier(0.16, 1, 0.3, 1);
    flex-shrink: 0;
  }
  .dir-chip:hover {
    background: var(--fp-accent-soft);
    border-color: rgba(99, 102, 241, 0.4);
    color: var(--fp-text-primary);
    transform: translateY(-1px);
  }
  .dir-chip-icon {
    font-size: 12px;
  }
  .dir-chip-name {
    max-width: 120px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .dir-chip-size {
    color: var(--fp-text-muted);
    font-size: 10px;
    font-variant-numeric: tabular-nums;
  }

  .dir-focus-actions {
    display: flex;
    gap: 6px;
    align-items: center;
    margin-left: auto;
    flex-shrink: 0;
  }
  .btn-dir-action {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 3px 8px;
    border-radius: 5px;
    background: var(--fp-bg-subtle);
    border: 1px solid var(--fp-border);
    color: var(--fp-text-secondary);
    font-size: 11px;
    font-weight: 500;
    cursor: pointer;
    transition: all 0.15s ease;
  }
  .btn-dir-action:hover {
    background: var(--fp-surface-hover);
    color: var(--fp-text-primary);
    border-color: var(--fp-border-strong);
  }

  /* Animated Treemap Viewport & Optical Ripple */
  .chart-wrapper {
    position: relative;
    flex: 1;
    min-height: 520px;
    height: 100%;
    width: 100%;
    padding: 0 0 36px 0;
    box-sizing: border-box;
    overflow: hidden;
  }

  .map-bottom-boundary-bar {
    position: absolute;
    bottom: 0;
    left: 0;
    right: 0;
    height: 34px;
    background: var(--fp-bg-elevated);
    backdrop-filter: blur(20px);
    -webkit-backdrop-filter: blur(20px);
    border-top: 1px solid var(--fp-border);
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 16px;
    font-size: 11.5px;
    color: var(--fp-text-secondary);
    z-index: 8;
    pointer-events: auto;
  }

  .boundary-label {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .boundary-icon {
    font-size: 12px;
  }

  .boundary-name {
    font-weight: 600;
    color: var(--fp-text-primary);
    max-width: 240px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .boundary-dot {
    color: var(--fp-text-muted);
    opacity: 0.6;
  }

  .boundary-size {
    color: var(--fp-cyan-text);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  .boundary-items {
    color: var(--fp-text-muted);
  }

  .boundary-hint {
    font-size: 11px;
    color: var(--fp-text-muted);
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }

  .boundary-hint kbd {
    background: var(--fp-kbd-bg);
    border: 1px solid var(--fp-border-strong);
    border-radius: 4px;
    padding: 1px 5px;
    font-size: 10px;
    font-family: inherit;
    color: var(--fp-text-primary);
  }

  .chart-area {
    width: 100%;
    height: 100%;
    will-change: transform, opacity, filter;
  }

  .chart-area.drilling-forward {
    animation: chartDrillForward 0.45s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .chart-area.drilling-backward {
    animation: chartDrillBackward 0.45s cubic-bezier(0.16, 1, 0.3, 1);
  }

  @keyframes chartDrillForward {
    0% {
      transform: scale(1);
      opacity: 1;
    }
    30% {
      transform: scale(1.028);
      opacity: 0.6;
    }
    100% {
      transform: scale(1);
      opacity: 1;
    }
  }

  @keyframes chartDrillBackward {
    0% {
      transform: scale(1);
      opacity: 1;
    }
    30% {
      transform: scale(0.974);
      opacity: 0.6;
    }
    100% {
      transform: scale(1);
      opacity: 1;
    }
  }

  /* Tactile Ethereal Ripple expanding on click */
  .drill-ripple {
    position: absolute;
    pointer-events: none;
    border-radius: 50%;
    width: 24px;
    height: 24px;
    margin-left: -12px;
    margin-top: -12px;
    background: radial-gradient(circle, rgba(99, 102, 241, 0.45) 0%, rgba(6, 182, 212, 0.25) 45%, transparent 75%);
    border: 1.5px solid rgba(165, 180, 252, 0.7);
    box-shadow: 0 0 20px rgba(99, 102, 241, 0.5);
    animation: rippleExpand 0.55s cubic-bezier(0.1, 0.9, 0.2, 1) forwards;
    z-index: 20;
  }

  @keyframes rippleExpand {
    0% {
      transform: scale(0.2);
      opacity: 1;
    }
    100% {
      transform: scale(8);
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .chart-area.drilling-forward,
    .chart-area.drilling-backward {
      animation: none !important;
    }
    .drill-ripple {
      display: none !important;
    }
    .crumb {
      animation: none !important;
    }
    .radar-circle,
    .radar-sweep,
    .radar-core,
    .spin-dot {
      animation: none !important;
    }
  }

  /* Category Spotlight Banner floating above treemap */
  .category-spotlight-banner {
    position: absolute;
    top: 12px;
    left: 16px;
    right: 16px;
    z-index: 20;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 14px;
    background: var(--fp-bg-elevated);
    backdrop-filter: blur(20px);
    -webkit-backdrop-filter: blur(20px);
    border: 1px solid var(--fp-border-strong);
    border-radius: 12px;
    box-shadow: var(--fp-shadow-modal);
    animation: spotlightBannerIn 0.25s cubic-bezier(0.16, 1, 0.3, 1);
  }

  @keyframes spotlightBannerIn {
    from {
      transform: translateY(-10px);
      opacity: 0;
    }
    to {
      transform: translateY(0);
      opacity: 1;
    }
  }

  .spotlight-left {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  .spotlight-chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 10px;
    border-radius: 20px;
    border: 1px solid;
    font-size: 12px;
    font-weight: 600;
  }

  .spotlight-icon {
    font-size: 14px;
    line-height: 1;
  }

  .spotlight-label {
    font-weight: 600;
  }

  .spotlight-metric {
    font-size: 12px;
    color: var(--fp-text-muted);
    font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", sans-serif;
  }

  .spotlight-right {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
  }

  .spotlight-action-btn {
    background: var(--fp-accent-soft);
    border: 1px solid rgba(99, 102, 241, 0.4);
    color: var(--fp-accent-text);
    padding: 5px 12px;
    border-radius: 8px;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .spotlight-action-btn:hover {
    background: var(--fp-accent);
    border-color: var(--fp-accent);
    color: #ffffff;
  }

  .spotlight-close-btn {
    background: var(--fp-bg-subtle);
    border: 1px solid var(--fp-border);
    color: var(--fp-text-muted);
    width: 26px;
    height: 26px;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 12px;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .spotlight-close-btn:hover {
    background: var(--fp-red-soft);
    border-color: rgba(239, 68, 68, 0.5);
    color: var(--fp-red-text);
  }

  /* Apple macOS 'About This Mac'-Style Storage Breakdown Proportion Bar */
  .storage-bar-strip {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px 18px;
    background: var(--fp-bg-card);
    backdrop-filter: blur(16px);
    -webkit-backdrop-filter: blur(16px);
    border-bottom: 1px solid var(--fp-border);
    flex-shrink: 0;
  }

  .storage-bar-track {
    width: 100%;
    height: 14px;
    border-radius: 7px;
    background: var(--fp-meter-track);
    overflow: hidden;
    display: flex;
    border: 1px solid var(--fp-border);
  }

  .storage-bar-seg {
    height: 100%;
    border: none;
    margin: 0;
    padding: 0;
    cursor: pointer;
    transition: opacity 0.15s ease, filter 0.15s ease, transform 0.15s ease;
    position: relative;
  }

  .storage-bar-seg:hover {
    filter: brightness(1.15);
    z-index: 2;
  }

  .storage-bar-seg.active {
    box-shadow: 0 0 8px rgba(99, 102, 241, 0.6);
    filter: brightness(1.2);
    z-index: 3;
  }

  .storage-bar-subrow {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .storage-bar-subrow::-webkit-scrollbar {
    display: none;
  }

  .storage-bar-pills {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }

  .storage-cat-pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 2px 7px;
    background: var(--fp-bg-subtle);
    border: 1px solid var(--fp-border);
    border-radius: 6px;
    font-size: 11px;
    color: var(--fp-text-secondary);
    cursor: pointer;
    transition: all 0.12s ease;
    white-space: nowrap;
  }

  .storage-cat-pill:hover {
    background: var(--fp-surface-hover);
    border-color: var(--fp-border-strong);
    color: var(--fp-text-primary);
    transform: translateY(-1px);
  }

  .storage-cat-pill.selected {
    background: var(--fp-accent);
    border-color: var(--fp-accent);
    color: #ffffff;
    box-shadow: 0 2px 10px rgba(99, 102, 241, 0.35);
  }

  .storage-cat-pill.selected .cat-pill-size,
  .storage-cat-pill.selected .cat-pill-pct {
    color: rgba(255, 255, 255, 0.9);
  }

  .cat-pill-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .cat-pill-icon {
    font-size: 11px;
  }

  .cat-pill-name {
    font-weight: 500;
  }

  .cat-pill-size {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    color: var(--fp-text-muted);
    font-size: 10px;
  }

  .cat-pill-pct {
    font-size: 10px;
    color: var(--fp-text-muted);
    font-weight: 600;
  }

  .storage-bar-clear-pill {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 3px 9px;
    background: var(--fp-red-soft);
    border: 1px solid rgba(239, 68, 68, 0.38);
    border-radius: 6px;
    color: var(--fp-red-text);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
    transition: all 0.12s ease;
    margin-left: auto;
  }

  .storage-bar-clear-pill:hover {
    background: rgba(239, 68, 68, 0.25);
    border-color: rgba(239, 68, 68, 0.6);
  }

  .context-menu {
    position: fixed;
    background: var(--fp-bg-elevated);
    border: 1px solid var(--fp-border-strong);
    border-radius: 10px;
    padding: 4px;
    z-index: 1000;
    min-width: 180px;
    backdrop-filter: blur(24px);
    -webkit-backdrop-filter: blur(24px);
    box-shadow: var(--fp-shadow-modal);
  }

  .context-menu button {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 6px 10px;
    border-radius: 6px;
    font-size: 13px;
    color: var(--fp-text-primary);
  }
  .context-menu button:hover { background: var(--fp-bg-subtle); }
  .ctx-header {
    padding: 4px 12px 6px;
    font-size: 11px;
    color: var(--fp-text-muted);
    border-bottom: 1px solid var(--fp-border);
    margin-bottom: 4px;
    max-width: 200px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ctx-separator { height: 1px; background: var(--fp-border); margin: 4px 0; }
  .ctx-danger { color: var(--fp-red-text) !important; }

  /* Floating Background Scan HUD when map is active */
  .scanning-floating-hud {
    position: absolute;
    top: 12px;
    left: 16px;
    right: 16px;
    z-index: 25;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    padding: 10px 16px;
    background: var(--fp-bg-elevated);
    backdrop-filter: blur(24px);
    -webkit-backdrop-filter: blur(24px);
    border: 1px solid rgba(99, 102, 241, 0.38);
    border-radius: 12px;
    box-shadow: var(--fp-shadow-modal);
    animation: floatingHudIn 0.25s cubic-bezier(0.16, 1, 0.3, 1);
  }

  @keyframes floatingHudIn {
    from {
      transform: translateY(-8px);
      opacity: 0;
    }
    to {
      transform: translateY(0);
      opacity: 1;
    }
  }

  .hud-left {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }

  .mini-radar {
    width: 26px;
    height: 26px;
    border-radius: 50%;
    border: 1.5px solid rgba(99, 102, 241, 0.5);
    display: flex;
    align-items: center;
    justify-content: center;
    position: relative;
    flex-shrink: 0;
  }

  .mini-radar-sweep {
    position: absolute;
    inset: 0;
    border-radius: 50%;
    border-top: 1.5px solid var(--fp-cyan);
    animation: radar-spin 1.2s infinite linear;
  }

  .mini-radar-core {
    font-size: 11px;
    line-height: 1;
  }

  .hud-stats {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .hud-status-title {
    font-weight: 600;
    color: var(--fp-text-primary);
  }

  .hud-metrics {
    color: var(--fp-accent-text);
    font-family: ui-monospace, SFMono-Regular, monospace;
    font-size: 11px;
  }

  .hud-path {
    color: var(--fp-text-muted);
    font-size: 11px;
    max-width: 320px;
    overflow: hidden;
    text-overflow: ellipsis;
    opacity: 0.85;
  }

  .btn-cancel-mini {
    padding: 4px 10px;
    background: var(--fp-red-soft);
    border: 1px solid rgba(239, 68, 68, 0.35);
    color: var(--fp-red-text);
    border-radius: 6px;
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s ease;
    flex-shrink: 0;
    font-family: inherit;
  }

  .btn-cancel-mini:hover {
    background: rgba(239, 68, 68, 0.25);
    border-color: rgba(239, 68, 68, 0.6);
  }

  .scanning-hud-empty {
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 16px;
    padding: 30px;
    text-align: center;
    min-height: 480px;
    position: relative;
    z-index: 10;
  }

  .scanner-visual {
    position: relative;
    width: 100px;
    height: 100px;
    display: flex;
    align-items: center;
    justify-content: center;
    margin-bottom: 8px;
  }

  .radar-circle {
    position: absolute;
    inset: 0;
    border-radius: 50%;
    border: 2px solid rgba(99, 102, 241, 0.4);
    box-shadow: 0 0 25px rgba(99, 102, 241, 0.25);
    will-change: transform, opacity;
    animation: radar-pulse 2s infinite ease-in-out;
  }

  .radar-sweep {
    position: absolute;
    inset: 0;
    border-radius: 50%;
    border-top: 2px solid var(--fp-cyan);
    will-change: transform;
    animation: radar-spin 1.2s infinite linear;
  }

  .radar-core {
    font-size: 28px;
    filter: drop-shadow(0 0 10px rgba(99, 102, 241, 0.6));
    will-change: transform;
    animation: bounce-subtle 2s infinite ease-in-out;
  }

  @keyframes radar-spin {
    from { transform: rotate(0deg); }
    to   { transform: rotate(360deg); }
  }

  @keyframes radar-pulse {
    0%, 100% { transform: scale(0.9);  opacity: 0.5; }
    50%       { transform: scale(1.08); opacity: 1; }
  }

  @keyframes bounce-subtle {
    0%, 100% { transform: translateY(0); }
    50%       { transform: translateY(-4px); }
  }

  .scan-title {
    font-size: 24px;
    font-weight: 700;
    color: var(--fp-text-primary);
    margin: 0;
  }

  .scan-subtitle {
    font-size: 13px;
    color: var(--fp-text-muted);
    max-width: 420px;
    margin: -8px 0 10px 0;
  }

  .scan-metrics-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 16px;
    width: 100%;
    max-width: 580px;
    margin-bottom: 8px;
  }

  .scan-metric-card {
    background: var(--fp-bg-card);
    border: 1px solid var(--fp-border);
    border-radius: 12px;
    padding: 14px 12px;
    backdrop-filter: blur(10px);
    box-shadow: var(--fp-shadow-card);
  }

  .metric-val {
    font-size: 20px;
    font-weight: 700;
    color: var(--fp-accent-text);
    font-variant-numeric: tabular-nums;
  }

  .metric-lbl {
    font-size: 11px;
    color: var(--fp-text-muted);
    text-transform: uppercase;
    letter-spacing: 0.05em;
    margin-top: 4px;
  }

  .scan-path-container {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    max-width: 580px;
    background: var(--fp-bg-card);
    border: 1px solid var(--fp-border);
    border-radius: 8px;
    padding: 8px 12px;
    font-family: monospace;
    font-size: 11px;
    overflow: hidden;
  }

  .scan-path-lbl {
    color: var(--fp-cyan-text);
    font-weight: 600;
    flex-shrink: 0;
  }

  .scan-path-text {
    color: var(--fp-text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    direction: rtl;
    text-align: left;
  }

  .btn-cancel-scan {
    background: var(--fp-red-soft);
    border: 1px solid rgba(239, 68, 68, 0.4);
    color: var(--fp-red-text);
    padding: 8px 24px;
    border-radius: 8px;
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s;
    margin-top: 6px;
  }
  .btn-cancel-scan:hover {
    background: rgba(239, 68, 68, 0.25);
  }

  .empty-state {
    position: absolute;
    top: 49px;
    bottom: 0;
    left: 0;
    right: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 30px;
    overflow-y: auto;
  }

  .ready-card {
    max-width: 520px;
    width: 100%;
    background: var(--fp-bg-card);
    border: 1px solid var(--fp-border);
    border-radius: 20px;
    padding: 34px 30px;
    text-align: center;
    backdrop-filter: blur(24px);
    -webkit-backdrop-filter: blur(24px);
    box-shadow: var(--fp-shadow-modal);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 14px;
  }

  .empty-icon {
    color: var(--fp-accent-text);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 72px;
    height: 72px;
    border-radius: 18px;
    background: var(--fp-accent-soft);
    border: 1px solid rgba(99, 102, 241, 0.25);
  }

  .ready-title {
    font-size: 22px;
    font-weight: 700;
    color: var(--fp-text-primary);
    margin: 0;
  }

  .ready-badges {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    justify-content: center;
  }

  .ready-pill {
    font-size: 11px;
    font-weight: 600;
    padding: 3px 10px;
    border-radius: 6px;
    border: 1px solid transparent;
  }
  .ready-pill.kind {
    background: var(--fp-accent-soft);
    border-color: rgba(99, 102, 241, 0.35);
    color: var(--fp-accent-text);
  }
  .ready-pill.proto {
    background: var(--fp-cyan-soft);
    border-color: rgba(6, 182, 212, 0.35);
    color: var(--fp-cyan-text);
  }
  .ready-pill.fs {
    background: var(--fp-bg-subtle);
    border-color: var(--fp-border);
    color: var(--fp-text-secondary);
    font-family: monospace;
  }
  .ready-pill.cluster {
    background: var(--fp-cyan-soft);
    border-color: rgba(56, 189, 248, 0.32);
    color: var(--fp-cyan-text);
  }

  .ready-space-row {
    width: 100%;
    margin: 6px 0;
  }

  .ready-bar-bg {
    width: 100%;
    height: 8px;
    background: var(--fp-meter-track);
    border-radius: 4px;
    overflow: hidden;
  }

  .ready-bar-fill {
    height: 100%;
    background: linear-gradient(90deg, #6366f1, #06b6d4);
    border-radius: 4px;
    transition: width 0.3s ease;
  }

  .ready-space-labels {
    display: flex;
    justify-content: space-between;
    font-size: 11px;
    color: var(--fp-text-muted);
    margin-top: 6px;
  }

  .ready-desc {
    color: var(--fp-text-secondary);
    font-size: 13px;
    line-height: 1.5;
    margin: 4px 0 10px 0;
  }

  .ready-desc code {
    background: var(--fp-code-bg);
    padding: 2px 6px;
    border-radius: 4px;
    color: var(--fp-text-primary);
    font-size: 12px;
  }

  .btn-hero-scan {
    padding: 12px 28px;
    font-size: 14px;
    font-weight: 700;
    letter-spacing: 0.3px;
    box-shadow: 0 4px 20px rgba(99, 102, 241, 0.35);
    transition: all 0.2s ease;
  }
  .btn-hero-scan:hover {
    transform: translateY(-1px);
    box-shadow: 0 6px 24px rgba(99, 102, 241, 0.50);
  }

  .btn-quick-check {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    background: var(--fp-cyan-soft) !important;
    border: 1px solid rgba(6, 182, 212, 0.35) !important;
    color: var(--fp-cyan-text) !important;
    font-weight: 600;
    font-size: 12px;
    padding: 5px 12px;
    border-radius: 7px;
    transition: all 0.15s;
  }
  .btn-quick-check:hover {
    background: rgba(6, 182, 212, 0.22) !important;
    color: var(--fp-text-primary) !important;
  }

  .cached-card-alert {
    width: 100%;
    background: var(--fp-cyan-soft);
    border: 1px solid rgba(6, 182, 212, 0.30);
    border-radius: 12px;
    padding: 14px 16px;
    margin: 8px 0 14px 0;
    text-align: left;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .cached-badge-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .cached-pill {
    font-size: 11px;
    font-weight: 700;
    color: var(--fp-cyan-text);
    background: var(--fp-bg-card);
    padding: 3px 8px;
    border-radius: 6px;
    border: 1px solid rgba(6, 182, 212, 0.30);
  }

  .cached-date {
    font-size: 11px;
    color: var(--fp-text-muted);
  }

  .cached-details {
    font-size: 12px;
    color: var(--fp-text-secondary);
    line-height: 1.4;
  }

  .cached-actions-row {
    display: flex;
    gap: 8px;
    margin-top: 4px;
  }

  .btn-load-cache {
    flex: 1;
    padding: 8px 14px;
    font-size: 12px;
    font-weight: 600;
    background: linear-gradient(135deg, #06b6d4, #4f46e5);
    border: none;
    border-radius: 8px;
    color: #ffffff;
    cursor: pointer;
    transition: all 0.15s;
  }
  .btn-load-cache:hover {
    opacity: 0.95;
    transform: translateY(-1px);
  }

  .btn-quick-delta {
    flex: 1;
    padding: 8px 14px;
    font-size: 12px;
    font-weight: 600;
    background: var(--fp-bg-card);
    border: 1px solid var(--fp-border);
    border-radius: 8px;
    color: var(--fp-text-primary);
    cursor: pointer;
    transition: all 0.15s;
  }
  .btn-quick-delta:hover {
    background: var(--fp-surface-hover);
    border-color: var(--fp-border-strong);
  }

  .saved-scan-status-strip {
    display: flex;
    justify-content: space-between;
    align-items: center;
    background: var(--fp-cyan-soft);
    border: 1px solid rgba(6, 182, 212, 0.25);
    border-radius: 10px;
    padding: 8px 14px;
    margin: 4px 16px 8px 16px;
    flex-wrap: wrap;
    gap: 8px;
    backdrop-filter: blur(12px);
    -webkit-backdrop-filter: blur(12px);
    box-shadow: var(--fp-shadow-card);
  }

  .status-strip-left {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    font-size: 13px;
  }

  .status-pulse-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--fp-cyan);
    box-shadow: 0 0 8px var(--fp-cyan);
    display: inline-block;
  }

  .status-strip-title {
    font-weight: 700;
    color: var(--fp-text-primary);
    font-size: 13px;
  }

  .status-strip-time {
    color: var(--fp-cyan-text);
    font-weight: 600;
    font-size: 13px;
  }

  .status-strip-stats {
    color: var(--fp-text-muted);
    font-size: 12px;
  }

  .status-strip-badge {
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    background: var(--fp-green-soft);
    color: var(--fp-green-text);
    border: 1px solid rgba(34, 197, 94, 0.30);
    padding: 2px 7px;
    border-radius: 4px;
  }

  .status-strip-actions {
    display: flex;
    gap: 8px;
    align-items: center;
  }

  .btn-strip-update {
    background: var(--fp-cyan-soft);
    border: 1px solid rgba(6, 182, 212, 0.40);
    color: var(--fp-cyan-text);
    font-size: 12px;
    font-weight: 600;
    padding: 5px 12px;
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .btn-strip-update:hover {
    background: rgba(6, 182, 212, 0.25);
    color: var(--fp-text-primary);
  }

  .btn-strip-rescan {
    background: var(--fp-bg-card);
    border: 1px solid var(--fp-border);
    color: var(--fp-text-secondary);
    font-size: 12px;
    font-weight: 500;
    padding: 5px 10px;
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .btn-strip-rescan:hover {
    background: var(--fp-surface-hover);
    color: var(--fp-text-primary);
  }

  .ready-ticker-wrap {
    width: 100%;
    margin-top: 18px;
    text-align: left;
  }

  /* Map View Mode Switcher */
  .map-view-switcher {
    display: inline-flex;
    background: var(--fp-bg-subtle);
    padding: 3px;
    border-radius: 9px;
    border: 1px solid var(--fp-border);
    gap: 3px;
    margin-right: 12px;
  }
  .map-view-tab {
    display: flex;
    align-items: center;
    gap: 6px;
    background: none;
    border: none;
    color: var(--fp-text-muted);
    font-size: 11.5px;
    font-weight: 500;
    padding: 5px 11px;
    border-radius: 7px;
    cursor: pointer;
    transition: all 0.15s ease;
  }
  .map-view-tab:hover {
    color: var(--fp-text-primary);
    background: var(--fp-surface-hover);
  }
  .map-view-tab.active {
    background: var(--fp-accent);
    color: #ffffff;
    font-weight: 600;
    box-shadow: 0 2px 8px rgba(99, 102, 241, 0.35);
  }
  .tab-icon {
    display: inline-flex;
    align-items: center;
    line-height: 1;
  }
  .tab-count-badge {
    font-size: 10px;
    background: rgba(255, 255, 255, 0.22);
    padding: 1px 6px;
    border-radius: 8px;
  }

  /* Heavyweight Clusters Quick-Jump Ribbon */
  .heavy-quick-ribbon {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 16px;
    background: var(--fp-bg-card);
    backdrop-filter: blur(16px);
    -webkit-backdrop-filter: blur(16px);
    border-bottom: 1px solid var(--fp-border);
    overflow: hidden;
  }
  .ribbon-title {
    font-size: 11px;
    font-weight: 700;
    color: var(--fp-accent-text);
    letter-spacing: 0.02em;
    white-space: nowrap;
    text-transform: uppercase;
  }
  .ribbon-scroll {
    display: flex;
    align-items: center;
    gap: 6px;
    overflow-x: auto;
    scrollbar-width: none;
    flex: 1;
  }
  .ribbon-scroll::-webkit-scrollbar {
    display: none;
  }
  .ribbon-cluster-chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3px 9px;
    background: var(--fp-bg-subtle);
    border: 1px solid var(--fp-border);
    border-radius: 6px;
    color: var(--fp-text-secondary);
    font-size: 11px;
    cursor: pointer;
    white-space: nowrap;
    transition: all 0.12s ease;
  }
  .ribbon-cluster-chip:hover {
    background: var(--fp-accent-soft);
    border-color: rgba(99, 102, 241, 0.40);
    color: var(--fp-text-primary);
    transform: translateY(-1px);
  }
  .chip-icon {
    font-size: 11px;
  }
  .chip-name {
    font-weight: 500;
  }
  .chip-size {
    color: var(--fp-cyan-text);
    font-weight: 600;
  }
  .chip-arrow {
    opacity: 0.6;
    font-size: 10px;
  }
  .ribbon-view-all-btn {
    background: none;
    border: none;
    color: var(--fp-accent-text);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
    padding: 3px 8px;
    border-radius: 6px;
    white-space: nowrap;
    transition: background 0.12s;
  }
  .ribbon-view-all-btn:hover {
    background: var(--fp-accent-soft);
    color: var(--fp-text-primary);
  }

  /* Containers Hub View */
  .containers-hub-view {
    flex: 1;
    display: flex;
    flex-direction: column;
    padding: 16px 20px 24px;
    overflow-y: auto;
    background: var(--fp-bg-canvas);
    backdrop-filter: blur(24px);
    -webkit-backdrop-filter: blur(24px);
  }
  .containers-hub-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
    padding: 14px 18px;
    background: var(--fp-bg-card);
    border: 1px solid var(--fp-border);
    border-radius: 12px;
    margin-bottom: 16px;
    flex-wrap: wrap;
    box-shadow: var(--fp-shadow-card);
  }
  .hub-header-left {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .hub-title-icon {
    font-size: 26px;
  }
  .hub-title {
    font-size: 16px;
    font-weight: 700;
    color: var(--fp-text-primary);
    margin: 0 0 2px 0;
  }
  .hub-sub {
    font-size: 12px;
    color: var(--fp-text-muted);
    margin: 0;
  }
  .hub-header-stats {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .hub-stat-pill {
    font-size: 12px;
    color: var(--fp-text-secondary);
    background: var(--fp-bg-subtle);
    border: 1px solid var(--fp-border);
    padding: 5px 10px;
    border-radius: 7px;
  }
  .hub-stat-pill strong {
    color: var(--fp-cyan-text);
  }
  .btn-return-treemap {
    background: var(--fp-accent-soft);
    border: 1px solid rgba(99, 102, 241, 0.40);
    color: var(--fp-accent-text);
    font-size: 12px;
    font-weight: 600;
    padding: 5px 12px;
    border-radius: 7px;
    cursor: pointer;
    transition: all 0.15s ease;
  }
  .btn-return-treemap:hover {
    background: var(--fp-accent);
    color: #ffffff;
  }

  /* Containers Grid */
  .containers-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(360px, 1fr));
    gap: 16px;
  }
  .container-card-box {
    background: var(--fp-bg-card);
    backdrop-filter: blur(20px);
    -webkit-backdrop-filter: blur(20px);
    border: 1px solid var(--fp-border);
    border-radius: 14px;
    overflow: hidden;
    display: flex;
    flex-direction: column;
    box-shadow: var(--fp-shadow-card);
    transition: transform 0.18s ease, border-color 0.18s ease, box-shadow 0.18s ease;
    position: relative;
  }
  .container-card-box:hover {
    transform: translateY(-2px);
    border-color: var(--fp-accent);
  }
  .card-glow-bar {
    height: 3px;
    width: 100%;
  }

  .card-header-row {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    padding: 14px 16px 10px;
    gap: 12px;
  }
  .card-icon-title {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    flex: 1;
  }
  .card-icon-box {
    font-size: 20px;
    width: 38px;
    height: 38px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 10px;
    border: 1px solid transparent;
    flex-shrink: 0;
  }
  .card-title-group {
    min-width: 0;
    flex: 1;
  }
  .card-name-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .card-name {
    font-size: 14.5px;
    font-weight: 700;
    color: var(--fp-text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .cluster-safety-pill {
    font-size: 10px;
    font-weight: 700;
    padding: 1.5px 6.5px;
    border-radius: 4px;
    white-space: nowrap;
    border: 1px solid transparent;
  }
  .cluster-safety-pill.safe_to_purge {
    background: var(--fp-green-soft);
    color: var(--fp-green-text);
    border-color: rgba(34, 197, 94, 0.35);
  }
  .cluster-safety-pill.review_contents {
    background: var(--fp-yellow-soft);
    color: var(--fp-yellow-text);
    border-color: rgba(245, 158, 11, 0.35);
  }
  .cluster-safety-pill.high_caution {
    background: var(--fp-red-soft);
    color: var(--fp-red-text);
    border-color: rgba(239, 68, 68, 0.35);
  }
  .card-path {
    font-size: 11px;
    color: var(--fp-text-muted);
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    margin-top: 2px;
  }
  .card-size-group {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 2px;
    flex-shrink: 0;
  }
  .card-size-val {
    font-size: 16px;
    font-weight: 800;
  }
  .card-pct-badge {
    font-size: 10px;
    font-weight: 600;
    color: var(--fp-text-secondary);
    background: var(--fp-bg-subtle);
    padding: 1px 6px;
    border-radius: 5px;
  }

  .card-capacity-track {
    height: 3px;
    background: var(--fp-meter-track);
    width: 100%;
  }
  .card-capacity-fill {
    height: 100%;
    border-radius: 0 2px 2px 0;
    transition: width 0.3s ease;
  }

  .card-breakdown-section {
    padding: 10px 16px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    border-bottom: 1px solid var(--fp-border);
  }
  .card-breakdown-bar {
    height: 6px;
    background: var(--fp-meter-track);
    border-radius: 3px;
    overflow: hidden;
    display: flex;
    gap: 1px;
  }
  .breakdown-segment {
    height: 100%;
    transition: width 0.3s ease;
  }
  .card-breakdown-chips {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .breakdown-chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 10.5px;
    color: var(--fp-text-muted);
  }
  .chip-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
  }
  .chip-cat-pct {
    font-weight: 600;
    color: var(--fp-text-primary);
  }

  .card-preview-section {
    padding: 10px 16px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    flex: 1;
  }
  .preview-label {
    font-size: 10.5px;
    font-weight: 600;
    color: var(--fp-text-muted);
    text-transform: uppercase;
    letter-spacing: 0.02em;
  }
  .preview-pills-row {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .preview-pill {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 8px;
    background: var(--fp-bg-subtle);
    border-radius: 6px;
    font-size: 11px;
  }
  .preview-pill-icon {
    font-size: 11px;
  }
  .preview-pill-name {
    flex: 1;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--fp-text-primary);
  }
  .preview-pill-size {
    color: var(--fp-cyan-text);
    font-weight: 600;
  }

  .card-footer-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 16px 14px;
    border-top: 1px solid var(--fp-border);
    background: var(--fp-bg-subtle);
  }
  .btn-card-drill {
    flex: 1;
    background: var(--fp-accent);
    border: 1px solid var(--fp-accent);
    color: #ffffff;
    font-size: 11.5px;
    font-weight: 600;
    padding: 6px 12px;
    border-radius: 7px;
    cursor: pointer;
    transition: all 0.15s ease;
  }
  .btn-card-drill:hover {
    filter: brightness(1.08);
    box-shadow: 0 2px 12px rgba(99, 102, 241, 0.35);
  }
  .btn-card-sub {
    background: var(--fp-bg-card);
    border: 1px solid var(--fp-border);
    color: var(--fp-text-secondary);
    font-size: 11px;
    padding: 6px 10px;
    border-radius: 7px;
    cursor: pointer;
    transition: all 0.15s ease;
  }
  .btn-card-sub:hover {
    background: var(--fp-surface-hover);
    color: var(--fp-text-primary);
    border-color: var(--fp-border-strong);
  }

  .hub-empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 60px 20px;
    text-align: center;
  }
  .hub-empty-icon {
    font-size: 40px;
    margin-bottom: 8px;
    opacity: 0.6;
  }
  .hub-empty-title {
    font-size: 16px;
    font-weight: 700;
    color: var(--fp-text-primary);
    margin-bottom: 4px;
  }
  .hub-empty-sub {
    font-size: 13px;
    color: var(--fp-text-muted);
  }

  .fda-map-notice {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 14px;
    background: var(--fp-surface);
    border-bottom: 1px solid var(--fp-border);
    flex-wrap: wrap;
  }
  .fda-map-notice-main {
    flex: 1;
    min-width: 260px;
  }
  .fda-settings-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    white-space: nowrap;
    flex-shrink: 0;
  }
</style>
