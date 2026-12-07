import type { FileNode } from "../types";

export function isLightTheme(): boolean {
  if (typeof document === "undefined") return false;
  const explicit = document.documentElement.dataset.theme;
  if (explicit === "light") return true;
  if (explicit === "dark") return false;
  return typeof window !== "undefined" && (window.matchMedia?.("(prefers-color-scheme: light)").matches ?? false);
}

export function volumeIconName(kind?: string | null): string {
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

export function findNodeInTree(root: FileNode | null, targetPath: string): FileNode | null {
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
