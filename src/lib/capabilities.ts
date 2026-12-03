import { writable, derived } from "svelte/store";
import type { RuntimeCapabilities } from "./types";

export const capabilities = writable<RuntimeCapabilities | null>(null);
export const editionBadge = derived(capabilities, caps =>
  caps?.is_app_sandboxed
    ? caps.platform === "ios"
      ? "iOS / iPadOS Flash Lab • 100% Offline"
      : "Mac App Store Sandbox • 100% Offline"
    : ""
);
