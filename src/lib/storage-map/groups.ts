import type { FileCategory } from "../types";

export interface StorageGroup {
  id: string;
  name: string;
  icon: string;
  color: string;
  categories: FileCategory[];
}

export const STORAGE_GROUPS: StorageGroup[] = [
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

export interface StorageGroupStat extends StorageGroup {
  bytes: number;
  pct: number;
  count: number;
}
