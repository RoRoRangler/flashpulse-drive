<script lang="ts">
  let {
    name = "info",
    size = 16,
    className = "",
    strokeWidth = 1.8,
  }: {
    name?: string;
    size?: number;
    className?: string;
    strokeWidth?: number;
  } = $props();

  const KNOWN_ICONS = new Set([
    "overview",
    "map",
    "health",
    "hygiene",
    "recovery",
    "insights",
    "shield",
    "key",
    "drive",
    "sd",
    "usb",
    "eject",
    "lock",
    "bolt",
    "flame",
    "sliders",
    "info",
    "refresh",
    "trash",
    "check",
    "warning",
    "close",
    "moon",
    "sun",
    "monitor",
    "museum",
    "lab",
    "external",
    "folder",
    "clock",
    "globe",
    "cpu",
    "wrench",
    "eye",
    "eye-off",
  ]);

  const resolvedName = $derived(KNOWN_ICONS.has(name) ? name : "info");
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width={strokeWidth}
  stroke-linecap="round"
  stroke-linejoin="round"
  class="fp-icon {className}"
  aria-hidden="true"
>
  {#if resolvedName === "overview"}
    <rect x="3" y="3" width="7" height="9" rx="1.5" />
    <rect x="14" y="3" width="7" height="5" rx="1.5" />
    <rect x="14" y="12" width="7" height="9" rx="1.5" />
    <rect x="3" y="16" width="7" height="5" rx="1.5" />
  {:else if resolvedName === "map"}
    <rect x="3" y="3" width="18" height="18" rx="2" />
    <path d="M3 12h18" />
    <path d="M12 3v18" />
    <path d="M12 16.5h9" />
  {:else if resolvedName === "health"}
    <path d="M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z" />
    <path d="M7 10h2l1.5-2.5 2 5 1.5-2.5H17" />
  {:else if resolvedName === "hygiene"}
    <path d="M12 3l1.9 4.6L18.5 9.5l-4.6 1.9L12 16l-1.9-4.6L5.5 9.5l4.6-1.9Z" />
    <path d="M5 17l.9 2.1L8 20l-2.1.9L5 23l-.9-2.1L2 20l2.1-.9Z" />
    <path d="M19 3l.6 1.4L21 5l-1.4.6L19 7l-.6-1.4L17 5l1.4-.6Z" />
  {:else if resolvedName === "recovery"}
    <path d="M3 12a9 9 0 1 0 3-6.7L3 8" />
    <path d="M3 3v5h5" />
    <path d="M12 7v5l3 2" />
  {:else if resolvedName === "insights"}
    <path d="M3 3v18h18" />
    <path d="M7 14l4-4 4 3 5-6" />
    <circle cx="20" cy="7" r="1.2" />
  {:else if resolvedName === "shield"}
    <path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10Z" />
    <path d="M9 12l2 2 4-4" />
  {:else if resolvedName === "key"}
    <circle cx="7.5" cy="15.5" r="4.5" />
    <path d="M10.8 12.2 21 2" />
    <path d="M18 5l2.5 2.5" />
    <path d="M15 8l2 2" />
  {:else if resolvedName === "drive"}
    <rect x="2" y="13" width="20" height="8" rx="2" />
    <path d="M5.4 5.1 2 13h20l-3.4-7.9A2 2 0 0 0 16.8 4H7.2a2 2 0 0 0-1.8 1.1Z" />
    <path d="M6 17h.01" />
    <path d="M10 17h.01" />
    <path d="M15 17h3" />
  {:else if resolvedName === "sd"}
    <path d="M6 3h8l4 4v13a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1Z" />
    <path d="M9 7v3" />
    <path d="M12 7v3" />
    <path d="M15 8v2" />
    <path d="M8 15h8" />
  {:else if resolvedName === "usb"}
    <circle cx="10" cy="7" r="1.5" />
    <circle cx="4" cy="20" r="1.5" />
    <path d="M4.7 19.3 19 5" />
    <path d="m21 3-3 1 2 2Z" />
    <path d="M9.2 7.4 5 11.5v3.5" />
    <path d="m13 11 4.5 1.5L19 16" />
    <rect x="17.5" y="15.5" width="3" height="3" rx="0.5" />
  {:else if resolvedName === "eject"}
    <path d="M12 5 5 14h14Z" />
    <path d="M5 18h14" />
  {:else if resolvedName === "lock"}
    <rect x="4" y="11" width="16" height="10" rx="2" />
    <path d="M8 11V7a4 4 0 0 1 8 0v4" />
  {:else if resolvedName === "bolt"}
    <path d="M13 2 4 14h7l-1 8 9-12h-7l1-8Z" />
  {:else if resolvedName === "flame"}
    <path d="M8.5 14.5A2.5 2.5 0 0 0 11 12c0-1.38-.5-2-1-3-1.072-2.143-.224-4.054 2-6 .5 2.5 2 4.9 4 6.5 2 1.6 3 3.5 3 5.5a7 7 0 1 1-14 0c0-1.153.433-2.294 1-3a2.5 2.5 0 0 0 2.5 2.5Z" />
  {:else if resolvedName === "sliders"}
    <path d="M4 6h16" />
    <path d="M4 12h16" />
    <path d="M4 18h16" />
    <circle cx="9" cy="6" r="2" fill="currentColor" />
    <circle cx="15" cy="12" r="2" fill="currentColor" />
    <circle cx="10" cy="18" r="2" fill="currentColor" />
  {:else if resolvedName === "refresh"}
    <path d="M21 12a9 9 0 0 0-9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" />
    <path d="M3 3v5h5" />
    <path d="M3 12a9 9 0 0 0 9 9 9.75 9.75 0 0 0 6.74-2.74L21 16" />
    <path d="M16 16h5v5" />
  {:else if resolvedName === "trash"}
    <path d="M3 6h18" />
    <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6" />
    <path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2" />
    <path d="M10 11v6" />
    <path d="M14 11v6" />
  {:else if resolvedName === "check"}
    <path d="M20 6 9 17l-5-5" />
  {:else if resolvedName === "warning"}
    <path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3Z" />
    <path d="M12 9v4" />
    <path d="M12 17h.01" />
  {:else if resolvedName === "close"}
    <path d="M18 6 6 18" />
    <path d="m6 6 12 12" />
  {:else if resolvedName === "moon"}
    <path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z" />
  {:else if resolvedName === "sun"}
    <circle cx="12" cy="12" r="4" />
    <path d="M12 2v2" />
    <path d="M12 20v2" />
    <path d="m4.93 4.93 1.41 1.41" />
    <path d="m17.66 17.66 1.41 1.41" />
    <path d="M2 12h2" />
    <path d="M20 12h2" />
    <path d="m6.34 17.66-1.41 1.41" />
    <path d="m19.07 4.93-1.41 1.41" />
  {:else if resolvedName === "monitor"}
    <rect x="2" y="3" width="20" height="14" rx="2" />
    <path d="M8 21h8" />
    <path d="M12 17v4" />
  {:else if resolvedName === "museum"}
    <path d="M3 21h18" />
    <path d="M4 10h16" />
    <path d="M12 3 3 8v2h18V8Z" />
    <path d="M6 10v8" />
    <path d="M10 10v8" />
    <path d="M14 10v8" />
    <path d="M18 10v8" />
  {:else if resolvedName === "lab"}
    <path d="M10 2v7.31L4.6 18.4A2 2 0 0 0 6.3 21h11.4a2 2 0 0 0 1.7-2.6L14 9.31V2" />
    <path d="M8.5 2h7" />
    <path d="M7 16h10" />
  {:else if resolvedName === "external"}
    <path d="M15 3h6v6" />
    <path d="M10 14 21 3" />
    <path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6" />
  {:else if resolvedName === "folder"}
    <path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z" />
  {:else if resolvedName === "clock"}
    <circle cx="12" cy="12" r="9" />
    <path d="M12 7v5l3 2" />
  {:else if resolvedName === "globe"}
    <circle cx="12" cy="12" r="9" />
    <path d="M3 12h18" />
    <path d="M12 3a14 14 0 0 1 0 18 14 14 0 0 1 0-18Z" />
  {:else if resolvedName === "cpu"}
    <rect x="6" y="6" width="12" height="12" rx="2" />
    <rect x="9" y="9" width="6" height="6" />
    <path d="M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4" />
  {:else if resolvedName === "wrench"}
    <path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76Z" />
  {:else if resolvedName === "eye"}
    <path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7Z" />
    <circle cx="12" cy="12" r="3" />
  {:else if resolvedName === "eye-off"}
    <path d="M9.88 9.88a3 3 0 1 0 4.24 4.24" />
    <path d="M10.73 5.08A10.43 10.43 0 0 1 12 5c7 0 10 7 10 7a13.16 13.16 0 0 1-1.67 2.68" />
    <path d="M6.61 6.61A13.526 13.526 0 0 0 2 12s3 7 10 7a9.74 9.74 0 0 0 5.39-1.61" />
    <line x1="2" y1="2" x2="22" y2="22" />
  {:else}
    <circle cx="12" cy="12" r="9" />
    <path d="M12 16v-4" />
    <path d="M12 8h.01" />
  {/if}
</svg>

<style>
  .fp-icon {
    display: inline-block;
    vertical-align: middle;
    flex-shrink: 0;
  }
</style>
