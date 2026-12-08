import type { RecoverableFile } from "../types";

const extensions = {
  photos: ["jpg", "jpeg", "png", "arw", "cr2", "cr3", "nef", "raf", "dng", "raw", "heic"],
  videos: ["mp4", "mov", "m4v", "avi", "mkv", "braw", "r3d"],
  documents: ["pdf", "docx", "xlsx", "pptx", "txt", "csv"],
  audio: ["wav", "mp3", "m4a", "aac", "flac"],
};

export type Category = keyof typeof extensions | "others" | "all";
const knownExtensions = Object.values(extensions).flat();

export function matchesFilters(item: RecoverableFile, category: Category, searchQuery: string): boolean {
  if (category !== "all") {
    const ext = item.detected_extension.toLowerCase();
    if (category === "others" ? knownExtensions.includes(ext) : !extensions[category].includes(ext)) return false;
  }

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
}

export function getFileIcon(type: string, ext: string): string {
  const e = ext.toLowerCase();
  if (["jpg", "jpeg", "png", "heic"].includes(e)) return "🖼️";
  if (["arw", "cr2", "cr3", "nef", "raf", "dng", "raw"].includes(e)) return "📷";
  if (["mp4", "mov", "m4v", "braw", "r3d", "avi"].includes(e)) return "🎬";
  if (["pdf", "docx", "xlsx", "txt"].includes(e)) return "📄";
  if (["wav", "mp3", "m4a", "flac"].includes(e)) return "🎵";
  if (["zip", "tar", "gz"].includes(e)) return "📦";
  return "🧩";
}

export function formatTime(ts?: number | null): string {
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
