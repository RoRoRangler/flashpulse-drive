<script lang="ts">
  import { capabilities, editionBadge } from "./capabilities";
  import { invoke } from "@tauri-apps/api/core";
  import type { Volume, ProcessLockInfo } from "./types";
  import { formatBytes } from "./types";
  import ConfirmModal from "./ConfirmModal.svelte";
  import Icon from "./ui/Icon.svelte";

  let {
    volumes,
    selectedVolume = $bindable(),
    collapsed = $bindable(false),
    scanningMount = null,
    activeTab = "overview",
    onSelectTab,
    onOpenJev,
    onOpenHelp,
    onRefresh,
  }: {
    volumes: Volume[];
    selectedVolume: Volume | null;
    collapsed?: boolean;
    scanningMount?: string | null;
    activeTab?: "overview" | "health" | "map" | "hygiene" | "recovery" | "insights";
    onSelectTab?: (tab: "overview" | "health" | "map" | "hygiene" | "recovery" | "insights") => void;
    onOpenJev?: () => void;
    onOpenHelp?: () => void;
    onRefresh: () => void;
  } = $props();

  const modules: {
    id: "overview" | "health" | "map" | "hygiene" | "recovery" | "insights";
    icon: string;
    name: string;
    shortcut: string;
  }[] = [
    { id: "overview", icon: "overview", name: "Overview", shortcut: "⌘1" },
    { id: "health", icon: "health", name: "Drive Health", shortcut: "⌘2" },
    { id: "map", icon: "map", name: "Storage Map", shortcut: "⌘3" },
    { id: "hygiene", icon: "hygiene", name: "Deep Clean", shortcut: "⌘4" },
    { id: "recovery", icon: "recovery", name: "File Recovery", shortcut: "⌘5" },
    { id: "insights", icon: "insights", name: "Smart Tips", shortcut: "⌘6" },
  ];

  let ejecting = $state<string | null>(null);
  let lockModalOpen = $state(false);
  let lockedVolume = $state<Volume | null>(null);
  let processLocks = $state<ProcessLockInfo[]>([]);

  // Error modal state — replaces blocking alert()
  let ejectError = $state<{ open: boolean; title: string; message: string }>({
    open: false, title: "", message: ""
  });

  async function handleEject(vol: Volume) {
    ejecting = vol.mount_point;
    try {
      // Check for file locks first
      const locks = await invoke<ProcessLockInfo[]>("get_drive_locks", { mountPoint: vol.mount_point });
      if (locks.length > 0) {
        lockedVolume = vol;
        processLocks = locks;
        lockModalOpen = true;
        return;
      }

      await invoke<string>("eject_volume", { mountPoint: vol.mount_point });
      if (selectedVolume?.mount_point === vol.mount_point) {
        selectedVolume = volumes.find(v => v.mount_point !== vol.mount_point) ?? null;
      }
      onRefresh();
    } catch (e: unknown) {
      ejectError = {
        open: true,
        title: `Cannot Eject "${vol.name}"`,
        message: `The drive could not be safely ejected:\n\n${e instanceof Error ? e.message : String(e)}`,
      };
    } finally {
      ejecting = null;
    }
  }

  function volumeIconName(v: Volume): string {
    switch (v.kind) {
      case "sd_card": return "sd";
      case "usb": return "usb";
      case "external_ssd": return "bolt";
      case "internal": return "monitor";
      case "time_machine": return "clock";
      case "network": return "globe";
      case "external": return "drive";
      default: return "drive";
    }
  }

  function usedPercent(v: Volume): number {
    if (v.total_space === 0) return 0;
    return (v.used_space / v.total_space) * 100;
  }

  function diskBarColor(pct: number): string {
    if (pct > 90) return "var(--fp-red)";
    if (pct > 75) return "var(--fp-yellow)";
    return "var(--fp-accent)";
  }
</script>

<aside class="sidebar" class:collapsed>
  {#if $editionBadge && !collapsed}<small>{$editionBadge}</small>{/if}
  <!-- TOP: VOLUMES SECTION -->
  <div class="sidebar-section volumes-section">
    <div class="sidebar-header">
      {#if !collapsed}
        <span class="section-title">VOLUMES</span>
      {/if}
      <div class="sidebar-header-actions">
        <button type="button" class="refresh-btn" onclick={onRefresh} title="Refresh volumes (⌘R)" aria-label="Refresh volumes">
          <Icon name="refresh" size={14} />
        </button>
        <button
          type="button"
          class="sidebar-collapse-inline-btn"
          onclick={() => collapsed = true}
          title="Collapse Sidebar (⌘B)"
          aria-label="Collapse Sidebar"
        >
          «
        </button>
      </div>
    </div>

    <div class="volume-list">
      {#each volumes as vol (vol.mount_point)}
        {@const isRemovable = vol.is_removable || vol.kind === 'sd_card' || vol.kind === 'usb' || vol.kind === 'external' || vol.kind === 'external_ssd'}
        <div
          class="volume-item"
          class:active={selectedVolume?.mount_point === vol.mount_point}
          class:is-scanning={scanningMount === vol.mount_point}
        >
          <button
            type="button"
            class="volume-select-btn"
            onclick={() => selectedVolume = vol}
            title={collapsed ? `${vol.name} — ${formatBytes(vol.used_space)} / ${formatBytes(vol.total_space)} (${$capabilities?.platform === "ios" || $capabilities?.is_app_sandboxed ? "App Container" : vol.mount_point})` : vol.name}
          >
            <div class="vol-icon">
              <Icon name={volumeIconName(vol)} size={17} />
            </div>
            {#if !collapsed}
              <div class="vol-info">
                <div class="vol-name-row">
                  <span class="vol-name" title={vol.name}>{vol.name}</span>
                  {#if scanningMount === vol.mount_point}
                    <span class="vol-scanning-badge" title="Actively crawling this storage volume">
                      <span class="radar-scan-dot"></span> SCAN
                    </span>
                  {/if}
                </div>
                <div class="vol-mount">{$capabilities?.platform === "ios" || $capabilities?.is_app_sandboxed ? "App Container" : vol.mount_point}</div>
                <div class="usage-bar-bg">
                  <div
                    class="usage-bar-fill"
                    style="width: {usedPercent(vol).toFixed(1)}%; background: {diskBarColor(usedPercent(vol))};"
                  ></div>
                </div>
                <div class="vol-sizes">
                  <span>{formatBytes(vol.used_space)}</span>
                  <span style="color: var(--fp-text-muted)"> / {formatBytes(vol.total_space)}</span>
                </div>
              </div>
            {:else}
              <div class="collapsed-indicator" style="background: {diskBarColor(usedPercent(vol))};"></div>
            {/if}
          </button>

          {#if !collapsed && isRemovable}
            <button
              type="button"
              class="eject-btn"
              class:loading={ejecting === vol.mount_point}
              title="Safe Eject {vol.name}"
              aria-label="Safe Eject {vol.name}"
              onclick={() => handleEject(vol)}
            >
              <Icon name="eject" size={13} />
            </button>
          {/if}
        </div>
      {/each}

      {#if volumes.length === 0}
        <div class="no-volumes">
          No volumes found
        </div>
      {/if}
    </div>
  </div>

  <!-- MIDDLE: MODULES SECTION -->
  <div class="sidebar-section modules-section">
    {#if !collapsed}
      <div class="section-title">MODULES</div>
    {/if}
    <nav class="module-nav" aria-label="Main application modules">
      {#each modules as mod}
        <button
          type="button"
          class="module-btn"
          class:active={activeTab === mod.id}
          onclick={() => onSelectTab?.(mod.id)}
          title="{mod.name} ({mod.shortcut})"
        >
          <span class="module-icon">
            <Icon name={mod.icon} size={15} />
          </span>
          {#if !collapsed}
            <span class="module-name">{mod.name}</span>
            <span class="module-shortcut">{mod.shortcut}</span>
          {/if}
        </button>
      {/each}
    </nav>
  </div>

  <!-- BOTTOM: SYSTEM UTILITIES & HELP -->
  <div class="sidebar-bottom">
    <button
      type="button"
      class="sidebar-bottom-btn jev-trigger-btn"
      onclick={() => onOpenJev?.()}
      title="BYOK Decision Advisor (⌘J)"
    >
      <span class="bottom-btn-icon">
        <Icon name="bolt" size={14} />
      </span>
      {#if !collapsed}
        <span class="bottom-btn-label">Decision Advisor</span>
        <span class="bottom-btn-shortcut">⌘J</span>
      {/if}
    </button>
    <button
      type="button"
      class="sidebar-bottom-btn"
      onclick={() => onOpenHelp?.()}
      title="Help & Guides (⌘?)"
    >
      <span class="bottom-btn-icon">
        <Icon name="info" size={14} />
      </span>
      {#if !collapsed}
        <span class="bottom-btn-label">Help & Guides</span>
        <span class="bottom-btn-shortcut">⌘?</span>
      {/if}
    </button>
  </div>
</aside>

{#if lockModalOpen && lockedVolume}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="modal-backdrop" onclick={() => lockModalOpen = false}>
    <div class="modal-card" onclick={(e) => e.stopPropagation()} role="dialog" aria-modal="true" aria-labelledby="lock-modal-title" tabindex="-1">
      <div class="modal-header">
        <div id="lock-modal-title" style="font-size: 15px; font-weight: 700; color: var(--fp-yellow); display: flex; align-items: center; gap: 8px;">
          <Icon name="warning" size={17} />
          <span>Drive Is Currently In Use</span>
        </div>
        <button type="button" class="modal-close" onclick={() => lockModalOpen = false} aria-label="Close">
          <Icon name="close" size={14} />
        </button>
      </div>
      <div class="modal-body">
        <p style="font-size: 13px; color: var(--fp-text); margin-bottom: 10px; line-height: 1.4;">
          <strong>{lockedVolume.name}</strong> cannot be safely removed because {processLocks.length} active process{processLocks.length > 1 ? 'es are' : ' is'} holding files open on this drive:
        </p>

        <div class="lock-list">
          {#each processLocks as lock}
            <div class="lock-item">
              <div style="display: flex; justify-content: space-between; align-items: center;">
                <span class="lock-cmd">{lock.command}</span>
                <span class="lock-pid">PID {lock.pid} ({lock.user})</span>
              </div>
              <div class="lock-file" title={lock.file_path}>{lock.file_path}</div>
            </div>
          {/each}
        </div>

        <p style="font-size: 12px; color: var(--fp-text-muted); margin-top: 12px; line-height: 1.4;">
          Quit the programs or close terminal tabs accessing these paths, then click <strong>Retry Safe Eject</strong>.
        </p>
      </div>
      <div class="modal-footer">
        <button type="button" class="btn-cancel" onclick={() => lockModalOpen = false}>Cancel</button>
        <button type="button" class="btn-retry" onclick={() => handleEject(lockedVolume!)}>Retry Safe Eject</button>
      </div>
    </div>
  </div>
{/if}

<!-- Non-blocking error modal for eject failures — replaces alert() -->
<ConfirmModal
  open={ejectError.open}
  mode="error"
  title={ejectError.title}
  message={ejectError.message}
  confirmLabel="OK"
  onClose={() => ejectError.open = false}
/>

<style>
  .sidebar {
    width: 230px;
    min-width: 230px;
    background: var(--fp-sidebar-bg);
    backdrop-filter: blur(24px);
    -webkit-backdrop-filter: blur(24px);
    border-right: 1px solid var(--fp-border);
    padding: 10px 8px 12px 8px;
    overflow-y: auto;
    overflow-x: hidden;
    display: flex;
    flex-direction: column;
    gap: 6px;
    box-sizing: border-box;
    flex-shrink: 0;
    transition: width 0.28s cubic-bezier(0.16, 1, 0.3, 1), min-width 0.28s cubic-bezier(0.16, 1, 0.3, 1), opacity 0.2s ease, padding 0.2s ease;
  }
  .sidebar.collapsed {
    width: 0 !important;
    min-width: 0 !important;
    max-width: 0 !important;
    padding: 0 !important;
    margin: 0 !important;
    border-right: none !important;
    opacity: 0;
    pointer-events: none;
    overflow: hidden;
  }

  .sidebar-section {
    display: flex;
    flex-direction: column;
  }

  .section-title {
    font-size: 10px;
    font-weight: 700;
    color: var(--fp-text-muted);
    letter-spacing: 0.06em;
    text-transform: uppercase;
    padding: 4px 8px;
    user-select: none;
  }

  .volume-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .no-volumes {
    padding: 12px 8px;
    color: var(--fp-text-muted);
    font-size: 12px;
    font-style: italic;
  }

  .modules-section {
    margin-top: 4px;
    padding-top: 8px;
    border-top: 1px solid var(--fp-border);
  }

  .module-nav {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .module-btn {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 7px 9px;
    border-radius: 8px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--fp-text-muted);
    font-size: 12.5px;
    font-weight: 500;
    cursor: pointer;
    text-align: left;
    width: 100%;
    transition: all 0.14s ease;
    user-select: none;
  }

  .module-btn:hover {
    background: var(--fp-surface2);
    color: var(--fp-text-strong);
  }

  .module-btn.active {
    background: rgba(99, 102, 241, 0.18);
    border-color: rgba(99, 102, 241, 0.38);
    color: var(--fp-text-strong);
    font-weight: 600;
    box-shadow: 0 0 10px rgba(99, 102, 241, 0.18);
  }

  .module-icon {
    display: inline-flex;
    align-items: center;
    line-height: 1;
    flex-shrink: 0;
  }

  .module-name {
    flex: 1;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .module-shortcut {
    font-size: 10px;
    color: var(--fp-text-muted);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-weight: 600;
    padding: 1px 4px;
    background: var(--fp-surface2);
    border-radius: 4px;
    border: 1px solid var(--fp-border);
  }

  .module-btn.active .module-shortcut {
    color: var(--fp-accent-text);
    background: rgba(99, 102, 241, 0.18);
    border-color: rgba(99, 102, 241, 0.38);
  }

  .sidebar-bottom {
    margin-top: auto;
    padding-top: 10px;
    border-top: 1px solid var(--fp-border);
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .sidebar-bottom-btn {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 7px 9px;
    border-radius: 8px;
    border: 1px solid transparent;
    background: var(--fp-surface);
    color: var(--fp-text-muted);
    font-size: 12px;
    font-weight: 500;
    cursor: pointer;
    text-align: left;
    width: 100%;
    transition: all 0.14s ease;
    user-select: none;
  }

  .sidebar-bottom-btn:hover {
    background: var(--fp-surface2);
    color: var(--fp-text-strong);
    border-color: var(--fp-border);
  }

  .sidebar-bottom-btn.jev-trigger-btn {
    background: rgba(6, 182, 212, 0.10);
    border-color: rgba(6, 182, 212, 0.25);
    color: var(--fp-cyan);
  }

  .sidebar-bottom-btn.jev-trigger-btn:hover {
    background: rgba(6, 182, 212, 0.18);
    border-color: rgba(6, 182, 212, 0.45);
    color: var(--fp-text-strong);
  }

  .bottom-btn-icon {
    display: inline-flex;
    align-items: center;
    line-height: 1;
    flex-shrink: 0;
  }

  .bottom-btn-label {
    flex: 1;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .bottom-btn-shortcut {
    font-size: 10px;
    color: var(--fp-text-muted);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  }

  .sidebar-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 0 8px 8px;
    min-height: 24px;
  }

  .sidebar-header-actions {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .sidebar-collapse-inline-btn {
    background: none;
    border: none;
    cursor: pointer;
    color: var(--fp-text-muted);
    font-size: 13px;
    font-weight: 700;
    padding: 2px 5px;
    border-radius: 4px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    transition: all 0.15s;
    line-height: 1;
  }
  .sidebar-collapse-inline-btn:hover {
    color: var(--fp-text-strong);
    background: var(--fp-surface2);
  }

  .refresh-btn {
    background: none;
    border: none;
    cursor: pointer;
    color: var(--fp-text-muted);
    padding: 3px 4px;
    border-radius: 4px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }
  .refresh-btn:hover { color: var(--fp-text-strong); background: var(--fp-surface2); }

  .volume-item {
    display: flex;
    align-items: flex-start;
    gap: 4px;
    padding: 4px;
    border-radius: 10px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--fp-text);
    transition: all 0.15s;
    width: 100%;
  }
  .volume-item:hover { background: var(--fp-surface2); }
  .volume-item.active {
    background: rgba(99, 102, 241, 0.12);
    border-color: rgba(99, 102, 241, 0.32);
  }
  .volume-item.is-scanning {
    border-color: rgba(6, 182, 212, 0.5) !important;
    background: rgba(6, 182, 212, 0.08) !important;
  }

  .volume-select-btn {
    flex: 1;
    min-width: 0;
    display: flex;
    gap: 9px;
    padding: 5px 6px;
    background: transparent;
    border: none;
    text-align: left;
    color: inherit;
    cursor: pointer;
  }

  .vol-scanning-badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 8px;
    font-weight: 700;
    padding: 1px 5px;
    border-radius: 4px;
    background: rgba(6, 182, 212, 0.2);
    border: 1px solid rgba(6, 182, 212, 0.45);
    color: var(--fp-cyan);
    letter-spacing: 0.5px;
    line-height: 1.2;
    flex-shrink: 0;
  }

  .radar-scan-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--fp-cyan);
    box-shadow: 0 0 6px var(--fp-cyan);
    will-change: transform, opacity;
    animation: radar-pulse-dot 1.2s infinite ease-in-out;
  }

  @keyframes radar-pulse-dot {
    0%, 100% { transform: scale(0.8); opacity: 0.6; }
    50%       { transform: scale(1.3); opacity: 1; }
  }

  .vol-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--fp-accent-text);
    margin-top: 2px;
    flex-shrink: 0;
  }

  .vol-info { flex: 1; min-width: 0; }

  .vol-name-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4px;
  }

  .vol-name {
    font-size: 13px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .vol-mount {
    font-size: 11px;
    color: var(--fp-text-muted);
    margin-bottom: 6px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .usage-bar-bg {
    height: 3px;
    background: var(--fp-surface2);
    border-radius: 2px;
    overflow: hidden;
    margin-bottom: 4px;
  }

  .usage-bar-fill {
    height: 100%;
    border-radius: 2px;
    transition: width 0.3s;
  }

  .vol-sizes { font-size: 11px; }

  .collapsed-indicator {
    width: 4px;
    height: 18px;
    border-radius: 2px;
    flex-shrink: 0;
  }

  .eject-btn {
    margin-top: 5px;
    margin-right: 4px;
    padding: 4px;
    border-radius: 5px;
    background: transparent;
    border: 1px solid transparent;
    color: var(--fp-text-muted);
    cursor: pointer;
    line-height: 1;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    transition: all 0.15s;
    flex-shrink: 0;
  }
  .eject-btn:hover {
    background: rgba(239, 68, 68, 0.16);
    color: var(--fp-red);
    border-color: rgba(239, 68, 68, 0.35);
  }
  .eject-btn.loading {
    opacity: 0.5;
    animation: pulse 1s infinite;
  }

  /* Lock Modal Styles */
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.72);
    backdrop-filter: blur(8px);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 9999;
  }
  .modal-card {
    background: var(--fp-surface-elevated);
    border: 1px solid rgba(245, 158, 11, 0.35);
    border-radius: 12px;
    width: 460px;
    max-width: 90vw;
    box-shadow: var(--fp-shadow-modal);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .modal-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 14px 16px;
    border-bottom: 1px solid var(--fp-border);
    background: rgba(245, 158, 11, 0.08);
  }
  .modal-close {
    background: none;
    border: none;
    color: var(--fp-text-muted);
    cursor: pointer;
    padding: 4px;
    border-radius: 4px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }
  .modal-close:hover {
    color: var(--fp-text-strong);
    background: var(--fp-surface2);
  }
  .modal-body {
    padding: 16px;
    max-height: 350px;
    overflow-y: auto;
  }
  .lock-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .lock-item {
    background: var(--fp-surface2);
    border: 1px solid var(--fp-border);
    border-radius: 8px;
    padding: 8px 10px;
  }
  .lock-cmd {
    font-size: 13px;
    font-weight: 700;
    color: var(--fp-text-strong);
  }
  .lock-pid {
    font-size: 11px;
    color: var(--fp-text-muted);
  }
  .lock-file {
    font-size: 11px;
    color: var(--fp-text-muted);
    margin-top: 4px;
    font-family: ui-monospace, SFMono-Regular, monospace;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .modal-footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 12px 16px;
    border-top: 1px solid var(--fp-border);
    background: var(--fp-surface2);
  }
  .btn-cancel {
    background: var(--fp-surface);
    border: 1px solid var(--fp-border);
    color: var(--fp-text);
    padding: 6px 14px;
    border-radius: 6px;
    font-size: 13px;
    cursor: pointer;
  }
  .btn-retry {
    background: #f59e0b;
    border: none;
    color: #000;
    font-weight: 700;
    padding: 6px 14px;
    border-radius: 6px;
    font-size: 13px;
    cursor: pointer;
  }
  .btn-retry:hover {
    background: #fbbf24;
  }
  @keyframes pulse {
    0%, 100% { opacity: 0.5; }
    50% { opacity: 1; }
  }

  @media (prefers-reduced-motion: reduce) {
    .radar-scan-dot,
    .eject-btn.loading {
      animation: none !important;
    }
  }
</style>
