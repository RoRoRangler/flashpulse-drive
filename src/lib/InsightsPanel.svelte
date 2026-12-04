<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import type { Volume } from "./types";
  import { formatBytes } from "./types";
  import ConfirmModal from "./ConfirmModal.svelte";
  import SiliconPulseLoader from "./SiliconPulseLoader.svelte";
  import Icon from "./ui/Icon.svelte";

  let {
    volume = null,
    selectedVolume = $bindable(),
    volumes = [],
    onSwitchTab,
  }: {
    volume?: Volume | null;
    selectedVolume?: Volume | null;
    volumes?: Volume[];
    onSwitchTab?: (tab: "map" | "health" | "hygiene" | "recovery" | "insights") => void;
  } = $props();

  const isExternal = $derived(Boolean(volume && volume.mount_point !== "/"));

  function switchToMacintoshHd() {
    const rootVol = volumes.find(v => v.mount_point === "/") ?? volumes[0];
    if (rootVol) {
      selectedVolume = rootVol;
    }
  }

  interface StorageInsight {
    id: string;
    title: string;
    category: string;
    path: string;
    size_bytes: number;
    description: string;
    dependency_info: string;
    safety_level: "safe" | "caution" | "review";
    exists: boolean;
  }

  let insights = $state<StorageInsight[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let clearingId = $state<string | null>(null);

  // Confirm modal — replaces blocking confirm()
  let confirmModal = $state<{ open: boolean; item: StorageInsight | null }>({ open: false, item: null });
  // Error modal — replaces blocking alert()
  let errorModal = $state<{ open: boolean; message: string }>({ open: false, message: "" });

  async function loadInsights() {
    loading = true;
    error = null;
    try {
      insights = await invoke<StorageInsight[]>("get_storage_insights", {
        mountPoint: volume?.mount_point ?? null,
      });
    } catch (e: any) {
      error = typeof e === "string" ? e : (e.message || JSON.stringify(e));
      console.error("Failed to load storage insights:", e);
    } finally {
      loading = false;
    }
  }

  async function openInFinder(path: string) {
    await invoke("open_in_finder", { path });
  }

  function requestClear(item: StorageInsight) {
    confirmModal = { open: true, item };
  }

  async function executeClear() {
    const item = confirmModal.item;
    if (!item) return;
    confirmModal = { open: false, item: null };
    clearingId = item.id;
    try {
      await invoke("trash_path", { path: item.path });
      await loadInsights();
    } catch (e: any) {
      errorModal = { open: true, message: `Clean failed:\n${e}` };
    } finally {
      clearingId = null;
    }
  }

  function totalReclaimableBytes(): number {
    return insights
      .filter(i => i.safety_level === "safe")
      .reduce((sum, i) => sum + i.size_bytes, 0);
  }

  // P1#8: Re-load when volume changes (onMount alone fires only once, missing subsequent switches)
  let lastVolumeMount = $state<string | null>(null);
  $effect(() => {
    const mount = volume?.mount_point ?? null;
    if (mount !== lastVolumeMount) {
      lastVolumeMount = mount;
      loadInsights();
    }
  });

  onMount(() => {
    loadInsights();
  });
</script>

<div class="insights-container">
  {#if isExternal && volume}
    <!-- Dedicated Storage Insights for Currently Selected Drive -->
    <div class="insights-header">
      <div>
        <div class="vol-scope-badge">
          <span>
            <Icon name={volume.kind === 'sd_card' ? 'sd' : volume.kind === 'usb' ? 'usb' : 'bolt'} size={12} />
            <span>{volume.kind === 'sd_card' ? 'SD Card Intelligence' : volume.kind === 'usb' ? 'USB Flash Intelligence' : 'External Storage Intelligence'}</span>
          </span>
        </div>
        <h2 class="title">Smart Tips & Storage Insights for {volume.name}</h2>
        <p class="subtitle">
          Filesystem formatting efficiency, metadata hygiene, and flash endurance telemetry strictly for <code>{volume.mount_point}</code>.
        </p>
      </div>
      <div class="header-actions">
        <button class="btn-secondary" onclick={switchToMacintoshHd}>
          <Icon name="monitor" size={14} />
          <span>Switch to Macintosh HD</span>
        </button>
      </div>
    </div>

    <!-- Volume Overview & Capacity Footprint Card -->
    <div class="insight-card">
      <div class="card-top">
        <div class="card-title-group">
          <span class="category-pill">Volume Architecture</span>
          <h3 class="card-title">{volume.name} Capacity & Allocation Footprint</h3>
        </div>
        <div class="card-meta">
          <span class="size-tag">{formatBytes(volume.used_space)} / {formatBytes(volume.total_space)}</span>
          <span class="safety-badge safe">{((volume.used_space / (volume.total_space || 1)) * 100).toFixed(0)}% Used</span>
        </div>
      </div>
      <p class="card-desc">
        Volume formatted as <strong>{volume.file_system}</strong> over <strong>{volume.bus_protocol || 'removable flash bus'}</strong>. Available space is <strong>{formatBytes(volume.available_space)}</strong>.
      </p>
      <div class="card-dependency">
        <span class="dep-icon"><Icon name="sliders" size={14} /></span>
        <div class="dep-text">
          {#if volume.kind === "sd_card" || volume.kind === "usb"}
            <strong>Cluster Alignment:</strong> Flash memory writes data in large physical blocks (typically 128KB–4MB). Formatting removable drives with small 4KB clusters forces the on-card controller to execute slow Read-Modify-Write cycles during large video recording, triggering write cliff throttling.
          {:else}
            <strong>Direct Bus Architecture:</strong> This external drive operates via high-speed interface with direct kernel I/O transfer.
          {/if}
        </div>
      </div>
    </div>

    <!-- Cluster Block Size & Flash Alignment Advisor Card -->
    {@const clusterKb = volume.allocation_block_size ? Math.round(volume.allocation_block_size / 1024) : 4}
    {@const isOptimal = clusterKb >= 128}
    <div class="insight-card">
      <div class="card-top">
        <div class="card-title-group">
          <span class="category-pill">Flash Geometry</span>
          <h3 class="card-title">Cluster Block Size & Reformat Advisor</h3>
        </div>
        <div class="card-meta">
          {#if isOptimal}
            <span class="safety-badge safe"><Icon name="check" size={11} /> Optimal Block Size</span>
          {:else}
            <span class="safety-badge caution"><Icon name="bolt" size={11} /> Reformat Recommended</span>
          {/if}
        </div>
      </div>
      <p class="card-desc">
        Current Allocation Size: <strong>{clusterKb >= 1024 ? `${clusterKb / 1024} MB` : `${clusterKb} KB`} {volume.file_system}</strong> (Recommended: <strong>128 KB – 512 KB ExFAT</strong>).
        {#if isOptimal}
          This drive's cluster geometry is already hardware-aligned to physical NAND erase blocks ({clusterKb >= 1024 ? `${clusterKb / 1024} MB` : `${clusterKb} KB`}). Reformatting is <strong>not needed</strong> as it already runs at physical silicon speed without write cliff penalties.
        {:else}
          Your drive is currently formatted with small {clusterKb} KB chunks (standard macOS default). Flash memory controllers write and erase in 128 KB+ blocks, which forces the drive into slow Read-Modify-Write cycles. Reformatting to <strong>128 KB+ ExFAT</strong> can speed up write throughput by <strong>up to 2.5× (+120%)</strong> and prevent camera buffer stalls.
        {/if}
      </p>
      <div class="card-dependency">
        <span class="dep-icon"><Icon name="info" size={14} /></span>
        <div class="dep-text">
          <strong>Is it worth reformatting?</strong> {#if isOptimal}No — your drive is already in the hardware sweet spot. Keep your current files intact.{:else}Yes — if you record 4K/8K video, shoot high-speed burst RAW photos, or transfer large files. Drive space waste (slack space) is negligible (&lt;0.2% on large files) while speed gains are dramatic.{/if}
        </div>
      </div>
      <div class="card-actions">
        {#if onSwitchTab}
          <button class="btn-clean-safe" onclick={() => onSwitchTab("health")}>
            <Icon name="bolt" size={13} />
            <span>Open Cluster Sweep Lab in Health Dashboard</span>
          </button>
        {/if}
      </div>
    </div>

    <!-- Camera & Removable Metadata Hygiene Card -->
    <div class="insight-card">
      <div class="card-top">
        <div class="card-title-group">
          <span class="category-pill">Metadata Hygiene</span>
          <h3 class="card-title">macOS Hidden Indexing & Cross-Platform Compatibility</h3>
        </div>
        <div class="card-meta">
          <span class="safety-badge caution"><Icon name="warning" size={11} /> Removable Media Impact</span>
        </div>
      </div>
      <p class="card-desc">
        macOS Finder and Spotlight automatically write hidden index caches (<code>.Spotlight-V100</code>, <code>.DS_Store</code>, <code>.fseventsd</code>) and AppleDouble resource forks (<code>._*</code> dot-underscore files) onto external media. These invisible files confuse digital cameras, automotive car stereos, and 3D printers.
      </p>
      <div class="card-actions">
        {#if onSwitchTab}
          <button class="btn-clean-safe" onclick={() => onSwitchTab("hygiene")}>
            <Icon name="hygiene" size={13} />
            <span>Open Camera Ghost Cleaner for {volume.name}</span>
          </button>
        {/if}
      </div>
    </div>

    <!-- Cold Storage & Unpowered Retention Insight -->
    <div class="insight-card">
      <div class="card-top">
        <div class="card-title-group">
          <span class="category-pill">Flash Physics</span>
          <h3 class="card-title">Cold Storage & Unpowered Data Retention</h3>
        </div>
        <div class="card-meta">
          <span class="safety-badge review">Durability Telemetry</span>
        </div>
      </div>
      <p class="card-desc">
        Solid-state cells store digital bits as subatomic electrons trapped in floating gates or charge-trap insulators. When left unpowered in cold storage, electrons gradually escape via Stress-Induced Leakage Current (SILC). High temperatures (e.g. car gloveboxes in summer) accelerate charge decay.
      </p>
      <div class="card-dependency">
        <span class="dep-icon"><Icon name="info" size={14} /></span>
        <div class="dep-text">
          <strong>Best Practice:</strong> Read or rewrite long-term archives on {volume.name} at least once every 12 to 24 months to restore floating gate voltage levels and verify parity with FlashPulse's First-Aid check.
        </div>
      </div>
    </div>

    <!-- Mac Host Developer Build Caches Switcher Card -->
    <div class="insight-card host-switcher-card">
      <div class="card-top">
        <div class="card-title-group">
          <span class="category-pill host">macOS Host Scope</span>
          <h3 class="card-title">Looking for macOS Developer Build Caches?</h3>
        </div>
      </div>
      <p class="card-desc">
        Xcode DerivedData, Cargo build targets, Docker VM disks, and Homebrew caches live in your user home directory on your Mac's internal drive (<strong>Macintosh HD</strong>), not on {volume.name}.
      </p>
      <div class="card-actions">
        <button class="btn-secondary" onclick={switchToMacintoshHd}>
          <Icon name="monitor" size={14} />
          <span>Switch to Macintosh HD Insights</span>
        </button>
      </div>
    </div>
  {:else}
    <!-- Internal Boot Volume (Macintosh HD) Developer Build Insights -->
    <div class="insights-header">
      <div>
        <h2 class="title">Smart Tips & Storage Dependencies (Macintosh HD)</h2>
        <p class="subtitle">
          Understand what is consuming internal boot storage, what tools depend on these files, and what can be safely deleted.
        </p>
      </div>
      <div class="header-actions">
        <button class="btn-refresh" onclick={loadInsights} disabled={loading}>
          <Icon name="refresh" size={13} />
          <span>{loading ? "Analyzing…" : "Refresh"}</span>
        </button>
      </div>
    </div>

    {#if loading}
      <div class="loading-box">
        <SiliconPulseLoader size="hero" label="Analyzing developer build caches, system dependencies, and backups…" />
      </div>
    {:else if error}
      <div class="error-box">
        <Icon name="warning" size={15} />
        <span>Failed to load storage insights: {error}</span>
      </div>
    {:else}
    <!-- Summary Banner -->
    <div class="reclaim-banner">
      <div class="reclaim-info">
        <span class="reclaim-badge">
          <Icon name="hygiene" size={12} />
          <span>Safe Cleanup Opportunity</span>
        </span>
        <div class="reclaim-amount">
          {formatBytes(totalReclaimableBytes())}
        </div>
        <div class="reclaim-desc">
          Can be safely cleared right now with zero data loss. Tools like Xcode, Cargo, and Homebrew will simply rebuild or redownload when needed.
        </div>
      </div>
    </div>

    <!-- Insights List -->
    <div class="insights-list">
      {#each insights as item (item.id)}
        <div class="insight-card">
          <div class="card-top">
            <div class="card-title-group">
              <span class="category-pill">{item.category}</span>
              <h3 class="card-title">{item.title}</h3>
            </div>
            <div class="card-meta">
              <span class="size-tag">{formatBytes(item.size_bytes)}</span>
              {#if item.safety_level === "safe"}
                <span class="safety-badge safe"><Icon name="check" size={11} /> Safe to Clear</span>
              {:else if item.safety_level === "caution"}
                <span class="safety-badge caution"><Icon name="warning" size={11} /> Caution</span>
              {:else}
                <span class="safety-badge review"><Icon name="eye" size={11} /> Review First</span>
              {/if}
            </div>
          </div>

          <div class="card-path">
            <code>{item.path}</code>
          </div>

          <div class="card-desc">
            {item.description}
          </div>

          <div class="card-dependency">
            <span class="dep-icon"><Icon name="info" size={14} /></span>
            <div class="dep-text">
              <strong>Dependency Impact:</strong> {item.dependency_info}
            </div>
          </div>

          <div class="card-actions">
            <button class="btn-secondary" onclick={() => openInFinder(item.path)}>
              <Icon name="folder" size={13} />
              <span>Reveal in Finder</span>
            </button>
            {#if item.size_bytes > 0}
              <button
                class={item.safety_level === "safe" ? "btn-clean-safe" : "btn-clean-caution"}
                onclick={() => requestClear(item)}
                disabled={clearingId === item.id}
              >
                <Icon name={item.safety_level === "safe" ? "hygiene" : "trash"} size={13} />
                <span>{clearingId === item.id ? "Cleaning…" : item.safety_level === "safe" ? "Clean Cache" : "Clear"}</span>
              </button>
            {/if}
          </div>
        </div>
      {/each}

      {#if insights.length === 0}
        <div class="empty-state">
          No large dependency bloat found on your system!
        </div>
      {/if}
    </div>
  {/if}
  {/if}
</div>

<!-- Confirm clean modal — replaces blocking confirm() -->
<ConfirmModal
  open={confirmModal.open}
  mode="confirm"
  title={confirmModal.item ? `Clean "${confirmModal.item.title}"?` : ""}
  message={confirmModal.item ? `This will move the following path to Trash:\n\n${confirmModal.item.path}\n\n${confirmModal.item.dependency_info}` : ""}
  confirmLabel="Move to Trash"
  cancelLabel="Cancel"
  dangerous={true}
  onConfirm={executeClear}
  onClose={() => confirmModal = { open: false, item: null }}
/>

<!-- Error modal — replaces blocking alert() -->
<ConfirmModal
  open={errorModal.open}
  mode="error"
  title="Clean Failed"
  message={errorModal.message}
  confirmLabel="OK"
  onClose={() => errorModal.open = false}
/>

<style>
  .insights-container {
    height: 100%;
    overflow-y: auto;
    padding: 20px 28px 40px;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: 16px;
    max-width: 1350px;
    margin: 0 auto;
    width: 100%;
    container-type: inline-size;
    container-name: insights-container;
  }

  .insights-header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 16px;
    flex-wrap: wrap;
  }

  .title {
    font-size: 20px;
    font-weight: 700;
    color: var(--fp-text-primary);
    margin: 0;
  }

  .vol-scope-badge {
    display: inline-flex;
    margin-bottom: 6px;
  }
  .vol-scope-badge > span {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--fp-cyan-text);
    background: var(--fp-cyan-soft);
    border: 1px solid rgba(56, 189, 248, 0.30);
    padding: 3px 8px;
    border-radius: 5px;
  }

  .host-switcher-card {
    background: var(--fp-accent-soft);
    border: 1px dashed rgba(99, 102, 241, 0.35);
  }

  .subtitle {
    font-size: 13px;
    color: var(--fp-text-muted);
    margin: 4px 0 0 0;
  }

  .subtitle code,
  .card-desc code,
  .card-path code {
    background: var(--fp-code-bg);
    color: var(--fp-text-primary);
    padding: 1px 5px;
    border-radius: 4px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  }

  .btn-refresh {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: var(--fp-bg-subtle);
    border: 1px solid var(--fp-border);
    color: var(--fp-text-primary);
    padding: 6px 14px;
    border-radius: 8px;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s;
    white-space: nowrap;
  }
  .btn-refresh:hover {
    background: var(--fp-surface-hover);
    border-color: var(--fp-border-strong);
  }

  .reclaim-banner {
    background: linear-gradient(135deg, var(--fp-cyan-soft), var(--fp-accent-soft));
    border: 1px solid rgba(6, 182, 212, 0.30);
    border-radius: 12px;
    padding: 16px 20px;
    box-shadow: var(--fp-shadow-card);
  }

  .reclaim-badge {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--fp-cyan-text);
  }

  .reclaim-amount {
    font-size: 28px;
    font-weight: 800;
    color: var(--fp-text-primary);
    margin: 4px 0;
  }

  .reclaim-desc {
    font-size: 12px;
    color: var(--fp-text-secondary);
    max-width: 680px;
    line-height: 1.5;
  }

  .insights-list {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 540px), 1fr));
    gap: 12px;
  }

  .insight-card {
    background: var(--fp-bg-card);
    border: 1px solid var(--fp-border);
    border-radius: 12px;
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    box-shadow: var(--fp-shadow-card);
    transition: border-color 0.15s;
  }
  .insight-card:hover {
    border-color: var(--fp-border-strong);
  }

  .card-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }

  .card-title-group {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .category-pill {
    background: var(--fp-bg-subtle);
    color: var(--fp-text-muted);
    border: 1px solid var(--fp-border);
    padding: 2px 8px;
    border-radius: 4px;
    font-size: 10px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }
  .category-pill.host {
    color: var(--fp-accent-text);
    background: var(--fp-accent-soft);
    border: 1px solid rgba(99, 102, 241, 0.35);
  }

  .card-title {
    font-size: 15px;
    font-weight: 600;
    color: var(--fp-text-primary);
    margin: 0;
  }

  .card-meta {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .size-tag {
    font-size: 15px;
    font-weight: 700;
    color: var(--fp-accent-text);
    font-variant-numeric: tabular-nums;
  }

  .safety-badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 10px;
    font-weight: 700;
    padding: 2px 8px;
    border-radius: 4px;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  .safety-badge.safe {
    background: var(--fp-green-soft);
    color: var(--fp-green-text);
    border: 1px solid rgba(16, 185, 129, 0.30);
  }
  .safety-badge.caution {
    background: var(--fp-yellow-soft);
    color: var(--fp-yellow-text);
    border: 1px solid rgba(245, 158, 11, 0.30);
  }
  .safety-badge.review {
    background: var(--fp-accent-soft);
    color: var(--fp-accent-text);
    border: 1px solid rgba(99, 102, 241, 0.30);
  }

  .card-path {
    font-size: 11px;
    color: var(--fp-text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .card-desc {
    font-size: 13px;
    color: var(--fp-text-secondary);
    line-height: 1.45;
  }

  .card-dependency {
    display: flex;
    gap: 8px;
    background: var(--fp-bg-subtle);
    border: 1px solid var(--fp-border);
    border-radius: 8px;
    padding: 8px 12px;
    font-size: 12px;
    line-height: 1.45;
    color: var(--fp-text-secondary);
  }

  .dep-icon {
    display: inline-flex;
    align-items: center;
    color: var(--fp-accent-text);
    flex-shrink: 0;
    margin-top: 2px;
  }

  .card-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 4px;
  }

  .btn-secondary {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: var(--fp-bg-subtle);
    border: 1px solid var(--fp-border);
    color: var(--fp-text-primary);
    padding: 6px 12px;
    border-radius: 7px;
    font-size: 12px;
    font-weight: 500;
    cursor: pointer;
    transition: all 0.15s;
  }
  .btn-secondary:hover {
    background: var(--fp-surface-hover);
    border-color: var(--fp-border-strong);
  }

  .btn-clean-safe {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: var(--fp-green-soft);
    border: 1px solid rgba(16, 185, 129, 0.38);
    color: var(--fp-green-text);
    padding: 6px 14px;
    border-radius: 7px;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s;
  }
  .btn-clean-safe:hover {
    background: rgba(16, 185, 129, 0.25);
    border-color: rgba(16, 185, 129, 0.55);
  }

  .btn-clean-caution {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: var(--fp-yellow-soft);
    border: 1px solid rgba(245, 158, 11, 0.38);
    color: var(--fp-yellow-text);
    padding: 6px 14px;
    border-radius: 7px;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s;
  }
  .btn-clean-caution:hover {
    background: rgba(245, 158, 11, 0.25);
    border-color: rgba(245, 158, 11, 0.55);
  }

  .loading-box {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 60px 20px;
    gap: 16px;
    color: var(--fp-text-muted);
  }

  .error-box {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 16px;
    background: var(--fp-red-soft);
    border: 1px solid rgba(239, 68, 68, 0.30);
    border-radius: 8px;
    color: var(--fp-red-text);
    font-size: 13px;
  }

  .empty-state {
    text-align: center;
    padding: 40px;
    color: var(--fp-text-muted);
    font-size: 14px;
  }
</style>
