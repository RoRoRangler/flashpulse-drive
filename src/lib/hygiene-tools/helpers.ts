import { CATEGORY_INFO, evaluateFileSafety, type FileCategory, type LargeFile, type SafetyTier, type Volume } from "../types";

export type Tool = "large" | "duplicates" | "caches" | "snapshots" | "downloads" | "camera_ghost" | "flash_verify";

export const CACHE_DESCRIPTIONS: Record<string, string> = {
  Music: "Apple Music offline artwork, store preview clips, and streaming audio buffers. Safe to clear; Music re-fetches as needed.",
  Safari: "Safari web page preview caches, site favicons, and cached page scripts.",
  Chrome: "Google Chrome browser cache, offline webpage media, and script buffers.",
  Xcode: "Compiled Swift/Clang modules, symbol caches, and build logs. 100% safe to clear.",
  Spotify: "Spotify offline streaming chunk cache and album artwork.",
  Slack: "Workspace uploaded images, custom emojis, and message attachment previews.",
  Discord: "Voice/chat thumbnails, animated sticker buffers, and avatar caches.",
  Adobe: "Creative Cloud scratch disk caches, font previews, and asset thumbnails.",
  Mail: "macOS Mail offline attachment previews and search indices.",
  Figma: "Desktop vector canvas render caches and font preview buffers.",
  Homebrew: "Downloaded bottle package archives from previous installations.",
  Pip: "Python wheel and source package tarball downloads.",
  Npm: "Node package manager global tarball download cache.",
  Yarn: "Yarn package cache files.",
};

export function countSafetyTiers(largeFiles: LargeFile[]) {
  let safe = 0, review = 0, caution = 0;
  for (const f of largeFiles) {
    const s = evaluateFileSafety(f.path, f.category);
    if (s.tier === "safe_to_purge") safe++;
    else if (s.tier === "high_caution") caution++;
    else review++;
  }
  return { safe, review, caution };
}

export function filterLargeFiles(largeFiles: LargeFile[], safetyFilter: "all" | SafetyTier) {
  if (safetyFilter === "all") return largeFiles;
  return largeFiles.filter((f) => evaluateFileSafety(f.path, f.category).tier === safetyFilter);
}

export function groupByCategory(filteredLargeFiles: LargeFile[]) {
  const catMap = new Map<FileCategory, LargeFile[]>();
  for (const f of filteredLargeFiles) {
    const list = catMap.get(f.category) ?? [];
    list.push(f);
    catMap.set(f.category, list);
  }
  return Array.from(catMap.entries())
    .map(([cat, files]) => ({
      category: cat,
      totalSize: files.reduce((s, f) => s + f.size, 0),
      files: files.sort((a, b) => b.size - a.size),
      meta: CATEGORY_INFO[cat],
    }))
    .sort((a, b) => b.totalSize - a.totalSize);
}

export function getAvailableTools(isInternalBoot: boolean, volume: Volume | null, supportsSnapshots?: boolean) {
  return isInternalBoot
  ? [
      { id: "large"      as Tool, icon: "drive",    label: "Large Files",   desc: "Files eating your space"    },
      { id: "duplicates" as Tool, icon: "overview", label: "Duplicates",    desc: "Exact file copies"          },
      { id: "caches"     as Tool, icon: "folder",   label: "System Caches", desc: "App temp data"              },
      ...(supportsSnapshots ? [{ id: "snapshots"  as Tool, icon: "clock",    label: "TM Snapshots",  desc: "Time Machine local backups" }] : []),
      { id: "downloads"  as Tool, icon: "external", label: "Old Downloads", desc: "Forgotten downloads"        },
    ]
  : [
      { id: "camera_ghost" as Tool, icon: "sd",       label: "Camera Ghosts",   desc: "Hidden junk metadata" },
      { id: "large"        as Tool, icon: "drive",    label: "Large Files",     desc: `On ${volume?.name}`   },
      { id: "duplicates"   as Tool, icon: "overview", label: "Duplicates",      desc: `On ${volume?.name}`   },
      { id: "flash_verify" as Tool, icon: "shield",   label: "Sector Integrity",desc: "Flash health test"    },
    ];
}

export const cachePermission = {
  permissionName: "Full Disk Access (System & App Caches)",
  whyNeeded: "macOS protects ~/Library/Caches subdirectories belonging to Safari, Mail, and sandboxed apps behind TCC. Without Full Disk Access, protected cache folders report partial or zero size.",
  featuresGained: [
    "Accurate byte-level sizing for Safari, Xcode, Mail & app caches",
    "Safe Trash-first cleanup (zero permanent rm -rf)",
    "Clear per-app safety labels before removing temporary data"
  ],
  howToDisable: "Toggle FlashPulse Drive off anytime in System Settings → Privacy & Security → Full Disk Access.",
  systemSettingsPath: "System Settings → Privacy & Security → Full Disk Access",
};

export const snapshotPermission = {
  permissionName: "tmutil & Full Disk Access (Local Snapshots)",
  whyNeeded: "Listing and deleting local APFS Time Machine snapshots invokes macOS tmutil, which requires Full Disk Access (and may prompt for single-use Administrator confirmation when deleting protected snapshots).",
  featuresGained: [
    "Discover hidden local APFS snapshots consuming purgeable disk space",
    "Reclaim gigabytes immediately without disabling Time Machine"
  ],
  howToDisable: "Revoke Full Disk Access in System Settings → Privacy & Security → Full Disk Access. Any admin prompt is single-use and never stored.",
  systemSettingsPath: "System Settings → Privacy & Security → Full Disk Access",
};

export const groupModes = [
  { id: "container", title: "Group files by their containing folder / container", icon: "folder", label: "By Folder" },
  { id: "category", title: "Group files by file category", icon: "insights", label: "By Category" },
  { id: "flat", title: "View as a flat sorted list", icon: "map", label: "Flat List" },
] as const;
