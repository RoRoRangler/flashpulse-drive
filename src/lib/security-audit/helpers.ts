import type { SecurityAuditReport } from "../types";

export const categories = [
  { id: "all", label: "All Guards" },
  { id: "permissions", label: "Permissions & Revoke" },
  { id: "filesystem", label: "Filesystem & Roots" },
  { id: "process", label: "Process & AppleScript" },
  { id: "hardware", label: "Hardware & I/O" },
  { id: "sandbox", label: "Sandbox & Memory" },
];

export function filterChecks(auditReport: SecurityAuditReport | null, filterCategory: string) {
  if (!auditReport) return [];
  if (filterCategory === "all") return auditReport.checks;
  return auditReport.checks.filter(c => c.category.toLowerCase().includes(filterCategory.toLowerCase()));
}

export function formatAuditTime(date: Date) {
  return date.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' });
}

export const fullDisk = {
  permissionName: "Full Disk Access (macOS TCC)",
  whyNeeded: "macOS blocks apps from inspecting ~/Library caches, Mail/Messages attachments, Time Machine local snapshots, and raw internal disk nodes (/dev/disk0) unless Full Disk Access is granted.",
  featuresGained: [
    "Byte-accurate Storage Map across protected Macintosh HD folders",
    "Complete ~/Library/Caches scanning & Time Machine snapshot listing",
    "Unattended external SD/USB formatting without repeated TCC prompts",
  ],
  howToDisable: "Open System Settings → Privacy & Security → Full Disk Access and toggle FlashPulse Drive off anytime.",
  systemSettingsPath: "System Settings → Privacy & Security → Full Disk Access",
};

export const administrator = {
  permissionName: "Single-Use Administrator Elevation",
  whyNeeded: "Destructive or kernel-level storage actions (newfs_exfat cluster reformatting, sudo trimforce enable, or raw /dev/rdisk* file carving) require elevated macOS privileges. FlashPulse uses parameterized AppleScript ('on run argv') and never stores your password.",
  featuresGained: [
    "Physical ExFAT cluster alignment formatting (16 KB – 2 MB)",
    "TRIM enablement for third-party internal/Thunderbolt SSDs",
    "Zero-write raw block file carving on unmounted media",
  ],
  howToDisable: "Never persisted — elevation ends immediately when the operation finishes. Click Cancel on any macOS password dialog to decline.",
  systemSettingsPath: "macOS On-Demand Admin Prompt (Not Persisted)",
};

export const removableVolumes = {
  permissionName: "Removable Volumes Access",
  whyNeeded: "Allows FlashPulse Drive to read files, run Direct-I/O (F_NOCACHE) speed benchmarks, clean camera ghost metadata (._*, .DS_Store), and safely eject SD cards and USB drives.",
  featuresGained: [
    "Direct-I/O speed benchmarks & Fast Silicon cluster sweeps",
    "Camera ghost file cleaning & SD card integrity verification",
    "Safe volume ejection with open-file process lock detection",
  ],
  howToDisable: "Open System Settings → Privacy & Security → Files & Folders → FlashPulse Drive and uncheck Removable Volumes.",
  systemSettingsPath: "System Settings → Privacy & Security → Files & Folders",
};

export const outboundHttps = {
  permissionName: "Optional Outbound HTTPS & macOS Keychain (BYOK)",
  whyNeeded: "FlashPulse Drive is 100% offline by default. Outbound HTTPS network calls and macOS Keychain key storage occur ONLY if you explicitly configure a Bring-Your-Own-Key (BYOK) provider in the Decision Advisor.",
  featuresGained: [
    "Optional second-opinion telemetry analysis via TypeSafe JEV, SubQ, Cloudflare Clef, or a custom endpoint",
    "Zero-plaintext Keychain storage for your personal API key",
  ],
  howToDisable: "Open Decision Advisor (⌘J) → Provider Settings → Clear Key & Reset to Offline Mode, or delete the entry in macOS Keychain Access.",
  systemSettingsPath: "Decision Advisor (⌘J) / macOS Keychain Access",
};

export const pipelineSteps = [
  { title: "User / UI Trigger", description: "Tauri IPC capability scoping with arbitrary shell access disabled" },
  { title: "Path & BSD Filter", description: "Canonical path resolution, 22 system roots blacklist, `/dev/disk*` regex" },
  { title: "Parameterized AppleScript", description: "`on run argv` eliminates command interpolation exploits" },
  { title: "Rust RAII Hygiene", description: "Benchmark drop guards ensure 0 temporary file leaks on exit/panic" },
];
