export const tabLabels = {
  overview: "Overview",
  health: "Drive Health",
  map: "Storage Map",
  hygiene: "Deep Clean",
  recovery: "File Recovery",
  insights: "Smart Tips",
} as const;

export type Tab = keyof typeof tabLabels;
export type ThemeMode = "system" | "dark" | "light";

const shortcutTabs = new Map<string, Tab>([
  ["1", "overview"],
  ["2", "health"],
  ["3", "map"],
  ["4", "hygiene"],
  ["5", "recovery"],
  ["6", "insights"],
]);

export function shortcutTab(event: KeyboardEvent) {
  return event.metaKey || event.ctrlKey ? shortcutTabs.get(event.key) : undefined;
}

export function nextTheme(mode: ThemeMode): ThemeMode {
  return mode === "system" ? "dark" : mode === "dark" ? "light" : "system";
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
