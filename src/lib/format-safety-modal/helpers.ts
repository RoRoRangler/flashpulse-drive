import type { FormatResult, Volume } from "../types";

const PARTITION_NODE_RE = /^\/dev\/disk\d+s\d+$/;

export const CAMERA_PRESETS = [
  { name: "SONY_FX3", label: "Sony FX" },
  { name: "CANON_RAW", label: "Canon RAW" },
  { name: "BMPCC_4K", label: "Blackmagic" },
  { name: "STEAM_DECK", label: "Steam Deck" },
  { name: "CAMERA_SD", label: "Camera SD" },
  { name: "AUDIO_REC", label: "Audio Rec" },
  { name: "FLASHPULSE", label: "FlashPulse" },
];

export function sanitizeLabel(val: string): string {
  return val
    .toUpperCase()
    .replace(/[^A-Z0-9_-]/g, "")
    .slice(0, 11);
}

export function guessDeviceNode(vol: Volume | null | undefined): string | null {
  const candidate = vol?.device_name?.trim();
  if (candidate && PARTITION_NODE_RE.test(candidate)) {
    return candidate;
  }
  return null;
}

export const STAGES = [
  { id: "validating", index: 1, name: "Removable Safety Lock & Container Isolation" },
  { id: "unmounting", index: 2, name: "Clean Filesystem Unmount (diskutil)" },
  { id: "writing_geometry", index: 3, name: "NAND Geometry & ExFAT Synthesis" },
  { id: "remounting", index: 4, name: "Kernel Remount & Finder Registration" },
  { id: "verifying", index: 5, name: "Direct-I/O Verification & Health Probe" },
];

export function matchesConfirmation(typedConfirm: string, targetName: string) {
  return typedConfirm.trim().toLowerCase() === targetName.toLowerCase() ||
typedConfirm.trim().toLowerCase() === "erase";
}

export function getScoreboardEvolution(
  formatResult: FormatResult | null,
  preFormatClusterKb: number | null,
  preFormatWriteMbS: number | null,
  preFormatReadMbS: number | null,
) {
  if (!formatResult || formatResult.verified_write_mb_s == null) return null;
  const afterKb = formatResult.cluster_size_kb;
  const afterLabel = afterKb >= 1024 ? `${afterKb / 1024} MB` : `${afterKb} KB`;
  const beforeKb = preFormatClusterKb ?? 4;
  const beforeLabel = beforeKb >= 1024 ? `${beforeKb / 1024} MB` : `${beforeKb} KB`;

  const beforeWrite = preFormatWriteMbS;
  const beforeRead = preFormatReadMbS;
  const afterWrite = formatResult.verified_write_mb_s;
  const afterRead = formatResult.verified_read_mb_s ?? 0;

  const deltaWriteMb = beforeWrite != null ? afterWrite - beforeWrite : null;
  const deltaWritePct = beforeWrite != null && beforeWrite > 0 ? ((afterWrite - beforeWrite) / beforeWrite) * 100 : null;
  const deltaReadMb = beforeRead != null ? afterRead - beforeRead : null;
  const deltaReadPct = beforeRead != null && beforeRead > 0 ? ((afterRead - beforeRead) / beforeRead) * 100 : null;
  const multiplier = beforeWrite != null && beforeWrite > 0 ? afterWrite / beforeWrite : null;

  return {
    beforeKb,
    beforeLabel,
    beforeWrite,
    beforeRead,
    afterKb,
    afterLabel,
    afterWrite,
    afterRead,
    deltaWriteMb,
    deltaWritePct,
    deltaReadMb,
    deltaReadPct,
    multiplier,
  };
}
