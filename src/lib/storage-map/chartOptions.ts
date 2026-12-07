import type { EChartsOption } from "../charts";
import { CATEGORY_INFO, FILE_COLORS, formatBytes, type FileNode, type FileCategory } from "../types";
import type { StorageGroup } from "./groups";

// Convert FileNode tree to ECharts treemap format with category spotlighting
function toEChartsData(node: FileNode, light: boolean, selectedGroup: StorageGroup | null, selectedCategory: FileCategory | null): object {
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
    children: node.children?.map(c => toEChartsData(c, light, selectedGroup, selectedCategory)) ?? [],
  };
}

export function chartOptions(node: FileNode, light: boolean, selectedGroup: StorageGroup | null, selectedCategory: FileCategory | null): EChartsOption {
  return {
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
      data: node.children?.map(c => toEChartsData(c, light, selectedGroup, selectedCategory)) ?? [toEChartsData(node, light, selectedGroup, selectedCategory)],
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
}
