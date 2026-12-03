<script lang="ts">
  import { onMount, onDestroy } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { listen } from "@tauri-apps/api/event";
  let appWindow: any = null;
  try {
    if (typeof window !== "undefined" && (window as any).__TAURI_INTERNALS__?.plugins?.window) {
      appWindow = getCurrentWindow();
    }
  } catch {
    appWindow = null;
  }
  import { capabilities } from "./lib/capabilities";
  import Sidebar from "./lib/Sidebar.svelte";
  import StorageMap from "./lib/StorageMap.svelte";
  import HealthDashboard from "./lib/HealthDashboard.svelte";
  import HygieneTools from "./lib/HygieneTools.svelte";
  import InsightsPanel from "./lib/InsightsPanel.svelte";
  import HelpModal from "./lib/HelpModal.svelte";
  import ResearchLibraryModal from "./lib/ResearchLibraryModal.svelte";
  import SecurityAuditModal from "./lib/SecurityAuditModal.svelte";
  import TextContextMenu from "./lib/TextContextMenu.svelte";
  import SiliconPulseLoader from "./lib/SiliconPulseLoader.svelte";
  import RetroMuseumModal from "./lib/RetroMuseumModal.svelte";
  import DielectricEvidenceModal from "./lib/DielectricEvidenceModal.svelte";
  import JevModal from "./lib/JevModal.svelte";
  import OverviewLanding from "./lib/OverviewLanding.svelte";
  import FileRecoveryLab from "./lib/FileRecoveryLab.svelte";
  import TabBoundary from "./lib/TabBoundary.svelte";
  import Icon from "./lib/ui/Icon.svelte";
  import Modal from "./lib/ui/Modal.svelte";
  import type { Volume, UpdateInfo, DriveHealth } from "./lib/types";
  import { formatBytes } from "./lib/types";

  // Theme appearance: System (macOS auto) | Dark | Light
  type ThemeMode = "system" | "dark" | "light";
  let themeMode = $state<ThemeMode>("system");

  function applyTheme(mode: ThemeMode) {
    themeMode = mode;
    if (typeof document !== "undefined") {
      if (mode === "system") {
        document.documentElement.removeAttribute("data-theme");
      } else {
        document.documentElement.setAttribute("data-theme", mode);
      }
    }
    try {
      localStorage.setItem("flashpulse-theme", mode);
    } catch {
      // Ignore storage errors in restricted environments
    }
    if (typeof window !== "undefined") {
      window.dispatchEvent(new CustomEvent("fp-theme-changed", { detail: { mode } }));
    }
  }

  function cycleTheme() {
    const next: ThemeMode = themeMode === "system" ? "dark" : themeMode === "dark" ? "light" : "system";
    applyTheme(next);
  }

  function volumeIconName(kind?: string | null): string {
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

  // Active tab — defaults to welcoming Overview Landing
  let activeTab = $state<"overview" | "health" | "map" | "hygiene" | "recovery" | "insights">("overview");
  let healthRequestedSubTab = $state<"stress" | "format_lab" | "intel" | "diagnostics" | "benchmark" | "filesystem" | null>(null);
  let hygieneRequestedSubTab = $state<string | null>(null);
  let isToolsMenuOpen = $state(false);
  let ejectingVolume = $state(false);
  let volumes = $state<Volume[]>([]);
  let selectedVolume = $state<Volume | null>(null);
  let loading = $state(true);

  // Help, Research, Security, Museum, Physics & Updates
  let isHelpOpen = $state(false);
  let isResearchLibraryOpen = $state(false);
  let isSecurityAuditOpen = $state(false);
  let isMuseumOpen = $state(false);
  let isDielectricEvidenceOpen = $state(false);
  let helpInitialTab = $state<string>("quickstart");
  let jevInitialTab = $state<"setup" | "telemetry">("setup");
  let advisorOpenCount = $state(0);
  let helpOpenCount = $state(0);
  function openAdvisor(tab: "setup" | "telemetry" = "setup") {
    if (isJevModalOpen) advisorOpenCount++;
    jevInitialTab = tab;
    isJevModalOpen = true;
  }
  function openHelp(tab = "quickstart") {
    if (isHelpOpen) helpOpenCount++;
    helpInitialTab = tab;
    isHelpOpen = true;
  }
  let isJevModalOpen = $state(false);
  let dielectricModalHealth = $state<DriveHealth | null>(null);
  let updateInfo = $state<UpdateInfo | null>(null);
  let checkingUpdate = $state(false);
  let updateModalOpen = $state(false);
  let sidebarCollapsed = $state(false);
  let scanningMount = $state<string | null>(null);
  let isDriveDropdownOpen = $state(false);

  const activeModuleName = $derived(
    activeTab === "overview" ? "Overview" :
    activeTab === "health" ? "Drive Health" :
    activeTab === "map" ? "Storage Map" :
    activeTab === "hygiene" ? "Deep Clean" :
    activeTab === "recovery" ? "File Recovery" :
    activeTab === "insights" ? "Smart Tips" : "Overview"
  );

  // Drive-type accent theming — maps kind → color theme so the header tints per drive
  const driveAccent = $derived(
    selectedVolume?.kind === "sd_card"      ? { label: "SD CARD",     hex: "#f59e0b", glow: "rgba(245,158,11,0.22)"  } :
    selectedVolume?.kind === "usb"          ? { label: "USB",         hex: "#06b6d4", glow: "rgba(6,182,212,0.22)"   } :
    selectedVolume?.kind === "external_ssd" ? { label: "EXT SSD",     hex: "#10b981", glow: "rgba(16,185,129,0.22)"  } :
    selectedVolume?.kind === "external"     ? { label: "EXTERNAL",    hex: "#10b981", glow: "rgba(16,185,129,0.22)"  } :
    selectedVolume?.kind === "time_machine" ? { label: "TIME MACHINE",hex: "#f97316", glow: "rgba(249,115,22,0.22)"  } :
                                             { label: "INTERNAL",    hex: "#6366f1", glow: "rgba(99,102,241,0.22)"  }
  );

  function findBestInitialVolume(volList: Volume[]): Volume | null {
    if (volList.length === 0) return null;
    const removable = volList.find(v => v.is_removable || v.kind === "sd_card" || v.kind === "usb" || v.kind === "external" || v.kind === "external_ssd");
    return removable ?? (volList.find(v => v.mount_point === "/") ?? volList[0]);
  }

  async function loadVolumes() {
    try {
      volumes = await invoke<Volume[]>("get_volumes");
      if (volumes.length > 0 && (!selectedVolume || selectedVolume.mount_point === "/")) {
        selectedVolume = findBestInitialVolume(volumes);
      }
      // P0#6: Prune orphaned scan cache files for drives no longer connected
      invoke("prune_scan_caches").catch(() => {});
    } catch (e) {
      console.error("Failed to load volumes:", e);
    } finally {
      loading = false;
    }
  }

  async function checkUpdates(interactive: boolean = false) {
    if ($capabilities?.is_app_sandboxed !== false) return;
    checkingUpdate = true;
    try {
      updateInfo = await invoke<UpdateInfo>("check_for_updates");
      if (interactive) {
        updateModalOpen = true;
      }
    } catch (e) {
      console.error("Failed to check for updates:", e);
      if (interactive) {
        updateModalOpen = true;
      }
    } finally {
      checkingUpdate = false;
    }
  }

  function selectTab(
    tab: "overview" | "health" | "map" | "hygiene" | "recovery" | "insights",
    subtab?: string
  ) {
    isToolsMenuOpen = false;
    activeTab = tab;
    if (tab === "health" && subtab) {
      healthRequestedSubTab = subtab as any;
    }
    if (tab === "hygiene" && subtab) {
      hygieneRequestedSubTab = subtab;
    }
    // When switching to map, trigger a gentle resize event so ECharts updates seamlessly to current container size
    if (tab === "map") {
      setTimeout(() => {
        window.dispatchEvent(new Event("resize"));
      }, 50);
    }
  }

  async function handleEjectCurrentVolume(vol?: Volume | null) {
    const target = vol || selectedVolume;
    if (!target || !target.is_removable || ejectingVolume) return;
    ejectingVolume = true;
    try {
      await invoke("eject_volume", { mountPoint: target.mount_point });
      await loadVolumes();
    } catch (e) {
      console.error("Eject volume error:", e);
    } finally {
      ejectingVolume = false;
    }
  }

  const menuSubscriptions: Promise<() => void>[] = [];
  onDestroy(() => {
    for (const subscription of menuSubscriptions) void subscription.then(unlisten => unlisten());
  });

  onMount(() => {
    void invoke<import("./lib/types").RuntimeCapabilities>("get_runtime_capabilities")
      .then(value => { capabilities.set(value); if (!value.is_app_sandboxed) void checkUpdates(false); }).catch(() => capabilities.set(null));
    for (const subscription of [
      listen<string>("menu-open-help", event => openHelp(event.payload || "quickstart")),
      listen("menu-open-security", () => { isSecurityAuditOpen = true; }),
      listen("menu-open-advisor-telemetry", () => openAdvisor("telemetry")),
    ]) {
      menuSubscriptions.push(subscription.catch(err => {
        console.warn("Menu listener unavailable", err);
        return () => {};
      }));
    }
    try {
      const saved = localStorage.getItem("flashpulse-theme");
      if (saved === "light" || saved === "dark" || saved === "system") {
        applyTheme(saved);
      }
    } catch {
      // Ignore storage read errors
    }

    loadVolumes();
    // Silently check for updates on launch


    // Auto-collapse sidebar on compact displays (< 950px)
    let prevWidth = typeof window !== "undefined" ? window.innerWidth : 1200;
    if (prevWidth < 950) {
      sidebarCollapsed = true;
    }

    const handleWindowResize = () => {
      if (typeof window !== "undefined") {
        if (window.innerWidth < 950 && prevWidth >= 950) {
          sidebarCollapsed = true;
        }
        prevWidth = window.innerWidth;
      }
    };
    window.addEventListener("resize", handleWindowResize);

    function handleKeyDown(e: KeyboardEvent) {
      const key = (e.key || "").toLowerCase();
      if ((e.metaKey || e.ctrlKey) && key === "b") {
        e.preventDefault();
        sidebarCollapsed = !sidebarCollapsed;
      } else if ((e.metaKey || e.ctrlKey) && e.key === "1") {
        e.preventDefault();
        selectTab("overview");
      } else if ((e.metaKey || e.ctrlKey) && e.key === "2") {
        e.preventDefault();
        selectTab("health");
      } else if ((e.metaKey || e.ctrlKey) && e.key === "3") {
        e.preventDefault();
        selectTab("map");
      } else if ((e.metaKey || e.ctrlKey) && e.key === "4") {
        e.preventDefault();
        selectTab("hygiene");
      } else if ((e.metaKey || e.ctrlKey) && e.key === "5") {
        e.preventDefault();
        selectTab("recovery");
      } else if ((e.metaKey || e.ctrlKey) && e.key === "6") {
        e.preventDefault();
        selectTab("insights");
      } else if ((e.metaKey || e.ctrlKey) && key === "e") {
        e.preventDefault();
        handleEjectCurrentVolume();
      } else if ((e.metaKey || e.ctrlKey) && e.key === "0") {
        e.preventDefault();
        isSecurityAuditOpen = !isSecurityAuditOpen;
      } else if ((e.metaKey || e.ctrlKey) && e.shiftKey && key === "r") {
        e.preventDefault();
        selectTab("recovery");
      } else if ((e.metaKey || e.ctrlKey) && e.shiftKey && key === "g") {
        e.preventDefault();
        selectTab("hygiene", "camera_ghost");
      } else if ((e.metaKey || e.ctrlKey) && !e.shiftKey && key === "r") {
        e.preventDefault();
        loadVolumes();
      } else if ((e.metaKey || e.ctrlKey) && e.shiftKey && key === "m") {
        e.preventDefault();
        isMuseumOpen = !isMuseumOpen;
      } else if ((e.metaKey || e.ctrlKey) && key === "p") {
        e.preventDefault();
        isDielectricEvidenceOpen = !isDielectricEvidenceOpen;
      } else if ((e.metaKey || e.ctrlKey) && key === "j") {
        e.preventDefault();
        jevInitialTab = "setup";
        isJevModalOpen = !isJevModalOpen;
      } else if (e.key === "?" || ((e.metaKey || e.ctrlKey) && e.key === "/")) {
        // Only trigger if not typing in an input
        const tag = (e.target as HTMLElement)?.tagName;
        if (tag !== "INPUT" && tag !== "TEXTAREA") {
          e.preventDefault();
          helpInitialTab = "quickstart";
          isHelpOpen = !isHelpOpen;
        }
      }
    }
    window.addEventListener("keydown", handleKeyDown);

    const handleOpenDielectricEvidence = (e: any) => {
      if (e?.detail) {
        dielectricModalHealth = e.detail;
      }
      isDielectricEvidenceOpen = true;
    };
    window.addEventListener("open-dielectric-evidence", handleOpenDielectricEvidence as EventListener);

    const handleOpenStorageMuseum = () => {
      isMuseumOpen = true;
    };
    window.addEventListener("open-storage-museum", handleOpenStorageMuseum);

    // Dynamic volume hotplug detection: poll every 3 seconds for newly inserted/ejected volumes
    let missingPollCount = 0;
    const interval = setInterval(async () => {
      try {
        const freshVolumes = await invoke<Volume[]>("get_volumes");
        volumes = freshVolumes;

        // Match existing selected volume either by mount_point or by device_name (handles remounts & renames)
        const currentDev = selectedVolume?.device_name;
        const currentMount = selectedVolume?.mount_point;
        const matched = freshVolumes.find(v => 
          (currentDev && v.device_name === currentDev) ||
          (currentMount && v.mount_point === currentMount)
        );

        if (matched) {
          missingPollCount = 0;
          if (matched.used_space !== selectedVolume?.used_space || 
              matched.total_space !== selectedVolume?.total_space || 
              matched.mount_point !== selectedVolume?.mount_point ||
              matched.name !== selectedVolume?.name) {
            selectedVolume = matched;
          }
        } else if (selectedVolume) {
          // Grace period: allow 40 consecutive missing polls (120s) for format/remount cycles before falling back
          missingPollCount++;
          if (missingPollCount >= 40) {
            selectedVolume = freshVolumes.find(v => v.mount_point === "/") ?? freshVolumes[0] ?? null;
            missingPollCount = 0;
          }
        } else if (!selectedVolume && freshVolumes.length > 0) {
          selectedVolume = freshVolumes.find(v => v.mount_point === "/") ?? freshVolumes[0];
        }
      } catch (err) {
        // Silently ignore periodic check errors
      }
    }, 3000);

    let unlistenVolumesChanged: (() => void) | null = null;
    listen("volumes-changed", async () => {
      try {
        const fresh = await invoke<Volume[]>("get_volumes");
        volumes = fresh;
        const currentDev = selectedVolume?.device_name;
        const matched = fresh.find(v => 
          (currentDev && v.device_name === currentDev) ||
          (selectedVolume && v.mount_point === selectedVolume.mount_point)
        );
        if (matched) {
          selectedVolume = matched;
          missingPollCount = 0;
        }
      } catch (e) {
        console.warn("volumes-changed handler error:", e);
      }
    }).then(unlisten => { unlistenVolumesChanged = unlisten; });

    const colorSchemeMedia =
      typeof window !== "undefined" && window.matchMedia
        ? window.matchMedia("(prefers-color-scheme: light)")
        : null;
    const handleSystemThemeChange = () => {
      if (themeMode === "system" && typeof window !== "undefined") {
        window.dispatchEvent(new CustomEvent("fp-theme-changed", { detail: { mode: "system" } }));
      }
    };
    colorSchemeMedia?.addEventListener?.("change", handleSystemThemeChange);

    return () => {
      clearInterval(interval);
      if (unlistenVolumesChanged) unlistenVolumesChanged();
      colorSchemeMedia?.removeEventListener?.("change", handleSystemThemeChange);
      window.removeEventListener("keydown", handleKeyDown);
      window.removeEventListener("open-dielectric-evidence", handleOpenDielectricEvidence as EventListener);
      window.removeEventListener("open-storage-museum", handleOpenStorageMuseum);
      window.removeEventListener("resize", handleWindowResize);
    };
  });

  function handleTitlebarMouseDown(e: MouseEvent) {
    if (e.button !== 0) return;
    const target = e.target as HTMLElement | null;
    if (!target) return;
    if (target.closest("button, a, input, select, textarea, .no-drag, [role='button'], .tools-dropdown, .tools-menu-container")) {
      return;
    }

    try {
      if (e.detail === 2) {
        appWindow?.toggleMaximize().catch(() => {});
      } else {
        appWindow?.startDragging().catch(() => {});
      }
    } catch {
      // Graceful fallback
    }
  }
</script>

<div class="app-layout">
  <!-- Custom title bar (macOS overlay style) — tints by selected drive type -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="titlebar"
    data-tauri-drag-region
    onmousedown={handleTitlebarMouseDown}
    style="--drive-accent: {driveAccent.hex}; --drive-glow: {driveAccent.glow};"
  >
    <div class="titlebar-left" data-tauri-drag-region>
      <button
        class="sidebar-toggle-btn no-drag"
        class:active={!sidebarCollapsed}
        onclick={() => sidebarCollapsed = !sidebarCollapsed}
        title={sidebarCollapsed ? "Show Sidebar (⌘B)" : "Hide Sidebar (⌘B)"}
        aria-label={sidebarCollapsed ? "Show Sidebar (⌘B)" : "Hide Sidebar (⌘B)"}
      >
        <svg
          class="sidebar-sf-icon"
          viewBox="0 0 16 16"
          width="15"
          height="15"
          fill="none"
          stroke="currentColor"
          stroke-width="1.25"
          stroke-linecap="round"
          stroke-linejoin="round"
        >
          <rect x="1.5" y="2.5" width="13" height="11" rx="2" />
          <line x1="5.5" y1="2.5" x2="5.5" y2="13.5" />
          {#if !sidebarCollapsed}
            <rect x="1.5" y="2.5" width="4" height="11" rx="1.5" fill="currentColor" fill-opacity="0.28" stroke="none" />
          {/if}
        </svg>
      </button>

      <!-- Clean Drive Breadcrumb with interactive volume switcher -->
      <div class="drive-breadcrumb-nav no-drag">
        <div class="drive-switcher-container">
          <button
            type="button"
            class="drive-switcher-btn"
            class:open={isDriveDropdownOpen}
            onclick={() => isDriveDropdownOpen = !isDriveDropdownOpen}
            title="Switch active storage drive (current: {selectedVolume?.name ?? 'Select Volume'})"
          >
            <span class="drive-crumb-icon">
              <Icon name={volumeIconName(selectedVolume?.kind)} size={14} />
            </span>
            <span class="drive-crumb-name">{selectedVolume?.name ?? "Select Drive"}</span>
            <span class="drive-crumb-chevron">▾</span>
          </button>

          {#if isDriveDropdownOpen}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div class="drive-backdrop" onclick={() => isDriveDropdownOpen = false}></div>
            <div class="drive-dropdown-menu" role="menu">
              <div class="dropdown-header">Connected Volumes</div>
              {#each volumes as vol}
                <button
                  type="button"
                  class="drive-dropdown-item"
                  class:active={selectedVolume?.mount_point === vol.mount_point}
                  onclick={() => { selectedVolume = vol; isDriveDropdownOpen = false; }}
                >
                  <span class="vol-item-icon">
                    <Icon name={volumeIconName(vol.kind)} size={16} />
                  </span>
                  <div class="vol-item-info">
                    <div class="vol-item-row">
                      <span class="vol-item-name">{vol.name}</span>
                      {#if vol.kind === 'sd_card'}
                        <span class="badge-mini sd">SD</span>
                      {:else if vol.kind === 'usb'}
                        <span class="badge-mini usb">USB</span>
                      {:else if vol.kind === 'external_ssd'}
                        <span class="badge-mini ssd">SSD</span>
                      {/if}
                    </div>
                    <span class="vol-item-sub">
                      {formatBytes(vol.total_space - vol.used_space)} free of {formatBytes(vol.total_space)} · {$capabilities?.platform === "ios" || $capabilities?.is_app_sandboxed ? "App Container" : vol.mount_point}
                    </span>
                  </div>
                  {#if selectedVolume?.mount_point === vol.mount_point}
                    <span class="vol-item-check">
                      <Icon name="check" size={14} />
                    </span>
                  {/if}
                </button>
              {/each}
            </div>
          {/if}
        </div>

        <span class="breadcrumb-sep">›</span>
        <span class="breadcrumb-module-label">{activeModuleName}</span>
      </div>
    </div>

    <!-- Draggable center area -->
    <div class="titlebar-center" data-tauri-drag-region></div>

    <!-- Right-aligned action buttons -->
    <div class="titlebar-right" data-tauri-drag-region>
      <!-- Live Background Scan Badge — visible anywhere in the app -->
      {#if scanningMount}
        <button
          type="button"
          class="header-scan-badge no-drag"
          onclick={() => selectTab("map")}
          title="Background scan in progress for {scanningMount} — Click to view Map"
        >
          <span class="scan-pulse-dot"></span>
          <span class="scan-badge-label">
            Indexing {volumes.find(v => v.mount_point === scanningMount)?.name ?? "Drive"}…
          </span>
        </button>
      {/if}

      <!-- Theme Toggle (System / Dark / Light) -->
      <button
        type="button"
        class="header-action-btn theme-toggle-btn no-drag"
        onclick={cycleTheme}
        title="Appearance: {themeMode === 'system' ? 'System (macOS Auto)' : themeMode === 'dark' ? 'Dark' : 'Light'} — Click to switch"
        aria-label="Toggle theme appearance"
      >
        <span class="action-btn-icon">
          <Icon name={themeMode === "light" ? "sun" : themeMode === "dark" ? "moon" : "monitor"} size={13} />
        </span>
        <span class="action-btn-text">{themeMode === "system" ? "Auto" : themeMode === "dark" ? "Dark" : "Light"}</span>
      </button>

      <!-- JEV System One / BYOK Decision Advisor Button -->
      <button
        type="button"
        class="header-action-btn jev-header-btn no-drag"
        onclick={() => openAdvisor()}
        title="BYOK Decision Advisor (JEV System One, ⌘J)"
      >
        <span class="action-btn-icon">
          <Icon name="bolt" size={13} />
        </span>
        <span class="action-btn-text">Advisor</span>
      </button>

      <!-- Clean Tools & Labs Dropdown menu -->
      <div class="tools-menu-container no-drag">
        <button
          type="button"
          class="header-action-btn tools-trigger-btn"
          class:active={isToolsMenuOpen}
          onclick={() => isToolsMenuOpen = !isToolsMenuOpen}
          title="Utilities, Security & Optional Silicon Labs"
          aria-haspopup="true"
          aria-expanded={isToolsMenuOpen}
        >
          <span class="action-btn-icon">
            <Icon name="sliders" size={13} />
          </span>
          <span class="action-btn-text">Tools & Labs</span>
          {#if updateInfo?.update_available}
            <span class="badge-dot-tiny"></span>
          {/if}
        </button>

        {#if isToolsMenuOpen}
          <!-- Backdrop to close dropdown on click outside -->
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div class="tools-backdrop" onclick={() => isToolsMenuOpen = false}></div>
          <div class="tools-dropdown" role="menu">
            <div class="dropdown-header">Core Utilities</div>
            <button class="dropdown-item" role="menuitem" onclick={() => { openAdvisor("telemetry"); isToolsMenuOpen = false; }}>
              <Icon name="bolt" size={15} /> Advisor Telemetry Log (Sent &amp; Received)
            </button>
            <button
              type="button"
              class="dropdown-item"
              role="menuitem"
              onclick={() => { openAdvisor(); isToolsMenuOpen = false; }}
            >
              <span class="dropdown-icon"><Icon name="bolt" size={15} /></span>
              <div class="dropdown-label-group">
                <span class="dropdown-label">BYOK Decision Advisor…</span>
                <span class="dropdown-desc">Optional JEV System One telemetry & cluster advisor</span>
              </div>
              <span class="dropdown-shortcut">⌘J</span>
            </button>
            <button
              type="button"
              class="dropdown-item"
              role="menuitem"
              onclick={() => { isSecurityAuditOpen = true; isToolsMenuOpen = false; }}
            >
              <span class="dropdown-icon"><Icon name="shield" size={15} /></span>
              <div class="dropdown-label-group">
                <span class="dropdown-label">Security & Permissions Audit</span>
                <span class="dropdown-desc">Privacy controls & revoke steps</span>
              </div>
              <span class="dropdown-shortcut">⌘0</span>
            </button>
            {#if $capabilities?.is_app_sandboxed === false}
<button
              type="button"
              class="dropdown-item"
              role="menuitem"
              onclick={() => { checkUpdates(true); isToolsMenuOpen = false; }}
            >
              <span class="dropdown-icon"><Icon name="refresh" size={15} /></span>
              <div class="dropdown-label-group">
                <span class="dropdown-label">Check for Updates…</span>
                <span class="dropdown-desc">Current version v{updateInfo?.current_version || "2026.12.0"}</span>
              </div>
              {#if updateInfo?.update_available}
                <span class="dropdown-badge">New</span>
              {/if}
            </button>
            {/if}

            <div class="dropdown-divider"></div>
            <div class="dropdown-header">Silicon Lab & Heritage (Optional)</div>
            <button
              type="button"
              class="dropdown-item"
              role="menuitem"
              onclick={() => { isDielectricEvidenceOpen = true; isToolsMenuOpen = false; }}
            >
              <span class="dropdown-icon"><Icon name="cpu" size={15} /></span>
              <div class="dropdown-label-group">
                <span class="dropdown-label">Hardware Physics & Registers</span>
                <span class="dropdown-desc">CID registers, Fowler-Nordheim wear & fatigue</span>
              </div>
              <span class="dropdown-shortcut">⌘P</span>
            </button>
            <button
              type="button"
              class="dropdown-item"
              role="menuitem"
              onclick={() => { isResearchLibraryOpen = true; isToolsMenuOpen = false; }}
            >
              <span class="dropdown-icon"><Icon name="lab" size={15} /></span>
              <div class="dropdown-label-group">
                <span class="dropdown-label">Flash Research Library</span>
                <span class="dropdown-desc">Direct-I/O whitepapers & cluster benchmarks</span>
              </div>
            </button>
            <button
              type="button"
              class="dropdown-item"
              role="menuitem"
              onclick={() => { isMuseumOpen = true; isToolsMenuOpen = false; }}
            >
              <span class="dropdown-icon"><Icon name="museum" size={15} /></span>
              <div class="dropdown-label-group">
                <span class="dropdown-label">Vintage Mechanical Museum</span>
                <span class="dropdown-desc">Acoustics & specs of IBM RAMAC to ST-506</span>
              </div>
              <span class="dropdown-shortcut">⌘M</span>
            </button>
          </div>
        {/if}
      </div>

      <!-- Quick Help & Guide Button -->
      <button
        type="button"
        class="header-action-btn help-btn no-drag"
        onclick={() => openHelp()}
        title="Plain-Language Guide, Shortcuts & About (⌘?)"
      >
        <span class="action-btn-icon">
          <Icon name="info" size={13} />
        </span>
        <span class="action-btn-text">Help</span>
      </button>
    </div>
  </div>



  <div class="main-content">
    {#if sidebarCollapsed}
      <button
        type="button"
        class="edge-expand-handle no-drag"
        onclick={() => sidebarCollapsed = false}
        title="Show Sidebar (⌘B)"
        aria-label="Show Sidebar"
      >
        <span class="edge-expand-arrow">»</span>
      </button>
    {/if}

    <!-- Sidebar: volume list & modules navigation -->
    <Sidebar
      {volumes}
      bind:selectedVolume
      bind:collapsed={sidebarCollapsed}
      {scanningMount}
      {activeTab}
      onSelectTab={(tab) => selectTab(tab)}
      onOpenJev={() => openAdvisor()}
      onOpenHelp={() => openHelp()}
      onRefresh={loadVolumes}
    />

    <!-- Main panel with all tab panes preserved in memory to prevent scan cancellation and DOM thrash -->
    <div class="panel">
      {#if loading}
        <div class="loading-state">
          <SiliconPulseLoader size="hero" label="Scanning storage architecture & physical media…" />
        </div>
      {:else}
        <div class="tab-content-wrapper" class:hidden-tab={activeTab !== "overview"}>
          <TabBoundary tabName="Storage Overview" icon="overview">
            <OverviewLanding
              volume={selectedVolume}
              {volumes}
              onNavigate={(tab, subtab) => selectTab(tab, subtab)}
              onEjectVolume={handleEjectCurrentVolume}
            />
          </TabBoundary>
        </div>
        <div class="tab-content-wrapper" class:hidden-tab={activeTab !== "map"}>
          <TabBoundary tabName="Storage Map" icon="map">
            <StorageMap
              volume={selectedVolume}
              bind:scanningMount
              onOpenResearchLibrary={() => isResearchLibraryOpen = true}
            />
          </TabBoundary>
        </div>
        <div class="tab-content-wrapper" class:hidden-tab={activeTab !== "health"}>
          <TabBoundary tabName="Silicon Health & Stress Labs" icon="health">
            <HealthDashboard
              volume={selectedVolume}
              requestedSubTab={healthRequestedSubTab}
              onOpenResearchLibrary={() => isResearchLibraryOpen = true}
            />
          </TabBoundary>
        </div>
        <div class="tab-content-wrapper" class:hidden-tab={activeTab !== "hygiene"}>
          <TabBoundary tabName="Hygiene Tools" icon="hygiene">
            <HygieneTools volume={selectedVolume} requestedTool={hygieneRequestedSubTab as any} />
          </TabBoundary>
        </div>
        <div class="tab-content-wrapper" class:hidden-tab={activeTab !== "recovery"}>
          <TabBoundary tabName="File Recovery Lab" icon="recovery">
            <FileRecoveryLab volume={selectedVolume} onNavigateToGhosts={() => selectTab("hygiene", "camera_ghost")} />
          </TabBoundary>
        </div>
        <div class="tab-content-wrapper" class:hidden-tab={activeTab !== "insights"}>
          <TabBoundary tabName="Storage Insights" icon="insights">
            <InsightsPanel
              volume={selectedVolume}
              bind:selectedVolume
              {volumes}
              onSwitchTab={(tab) => selectTab(tab)}
            />
          </TabBoundary>
        </div>
      {/if}
    </div>
  </div>

  <!-- Update status modal (powered by shared Modal primitive) -->
  <Modal
    open={updateModalOpen}
    title={updateInfo?.update_available ? "New Version Available!" : "FlashPulse Drive is Up to Date"}
    subtitle="Current: v{updateInfo?.current_version || '2026.12.0'} (CalVer)"
    maxWidth="440px"
    onClose={() => updateModalOpen = false}
  >
    {#if updateInfo?.update_available}
      <p class="update-desc">
        A newer release <strong>v{updateInfo.latest_version}</strong> is available on GitHub with updated features, speed enhancements, and drive health fixes.
      </p>
    {:else}
      <p class="update-desc">
        You are running the latest version of FlashPulse Drive. Your storage visualizer and drive health monitors are completely up to date.
      </p>
    {/if}

    {#snippet footer()}
      {#if updateInfo?.update_available}
        <button type="button" class="btn-update-dismiss" onclick={() => updateModalOpen = false}>Later</button>
        <a href={updateInfo.release_url} target="_blank" rel="noreferrer" class="btn-update-download">View Release ↗</a>
      {:else}
        <button type="button" class="btn-update-download" onclick={() => updateModalOpen = false}>Done</button>
      {/if}
    {/snippet}
  </Modal>


  <!-- Plain-Language Help Guide Modal -->
  {#key helpOpenCount}
  <HelpModal
    initialTab={helpInitialTab}
    isOpen={isHelpOpen}
    onClose={() => isHelpOpen = false}
    onOpenSecurityAudit={() => { isHelpOpen = false; isSecurityAuditOpen = true; }}
  />

  {/key}

  <!-- Security Defense Shield & Audit Modal -->
  <SecurityAuditModal isOpen={isSecurityAuditOpen} onClose={() => isSecurityAuditOpen = false} />

  <!-- Research Library & Documentation Modal -->
  <ResearchLibraryModal bind:isOpen={isResearchLibraryOpen} />

  <!-- Retro Mechanical Storage Museum Modal -->
  <RetroMuseumModal bind:isOpen={isMuseumOpen} />

  <!-- Dielectric Fatigue & Quantum Tunneling Evidence Modal -->
  <DielectricEvidenceModal bind:isOpen={isDielectricEvidenceOpen} health={dielectricModalHealth} />

  <!-- TypeSafe JEV System One Modal -->
  {#key advisorOpenCount}
  <JevModal initialTab={jevInitialTab} bind:isOpen={isJevModalOpen} volume={selectedVolume} />
  {/key}

  <!-- Global Text Selection Context Menu & Copy Feedback -->
  <TextContextMenu />
</div>

<style>
  .app-layout {
    display: flex;
    flex-direction: column;
    height: 100vh;
    height: 100dvh;
    box-sizing: border-box;
    padding: env(safe-area-inset-top, 0px) env(safe-area-inset-right, 0px) env(safe-area-inset-bottom, 0px) env(safe-area-inset-left, 0px);
    overflow: hidden;
    position: relative;
    border-radius: 12px;
    border: 1px solid var(--fp-border);
    box-shadow: var(--fp-shadow-card);
    background: var(--fp-app-bg);
    color: var(--fp-text);
    backdrop-filter: blur(24px);
    -webkit-backdrop-filter: blur(24px);
  }

  .titlebar {
    height: 44px;
    min-height: 44px;
    max-height: 44px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    background: var(--fp-titlebar-bg);
    backdrop-filter: blur(28px);
    -webkit-backdrop-filter: blur(28px);
    border-bottom: 1px solid var(--fp-border);
    position: relative;
    z-index: 1000;
    padding: 0 10px 0 74px; /* Room for macOS traffic lights */
    overflow: visible;
    user-select: none;
    -webkit-user-select: none;
    cursor: default;
    gap: 6px;
  }

  .titlebar-left {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    flex: 0 1 auto;
    position: relative;
    z-index: 20;
    flex-wrap: nowrap;
  }

  .sidebar-toggle-btn {
    background: transparent;
    border: 1px solid transparent;
    color: var(--fp-text-muted);
    font-size: 15px;
    cursor: pointer;
    padding: 4px 6px;
    border-radius: 6px;
    display: flex;
    align-items: center;
    justify-content: center;
    transition: all 0.15s ease;
    line-height: 1;
    -webkit-app-region: no-drag;
    flex-shrink: 0;
  }
  .sidebar-toggle-btn:hover {
    color: var(--fp-text-strong);
    background: var(--fp-surface2);
    border-color: var(--fp-border);
  }
  .sidebar-toggle-btn.active {
    color: var(--fp-text-strong);
    background: var(--fp-surface2);
    border-color: var(--fp-border-highlight);
  }
  .sidebar-sf-icon {
    display: inline-block;
    transition: transform 0.15s ease;
  }

  .titlebar-center {
    flex: 1 1 0;
    display: flex;
    align-items: center;
    justify-content: center;
    min-width: 4px;
    overflow: hidden;
    height: 100%;
    cursor: default;
  }

  /* Drive Breadcrumb & Interactive Switcher in Top Bar */
  .drive-breadcrumb-nav {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    flex: 1 1 auto;
    font-size: 13px;
    position: relative;
    user-select: none;
    -webkit-user-select: none;
  }

  .drive-switcher-container {
    position: relative;
    min-width: 0;
    flex: 0 1 auto;
  }

  .drive-switcher-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 8px;
    max-width: 100%;
    min-width: 0;
    background: var(--fp-surface2);
    border: 1px solid var(--fp-border);
    border-radius: 8px;
    color: var(--fp-text-strong);
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .drive-switcher-btn:hover,
  .drive-switcher-btn.open {
    background: var(--fp-surface);
    border-color: var(--fp-accent);
    box-shadow: 0 0 10px rgba(99, 102, 241, 0.2);
  }

  .drive-crumb-icon {
    display: inline-flex;
    align-items: center;
    line-height: 1;
    flex-shrink: 0;
  }

  .drive-crumb-name {
    min-width: 0;
    max-width: 150px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .drive-crumb-chevron {
    font-size: 10px;
    opacity: 0.6;
    margin-left: 1px;
    flex-shrink: 0;
  }

  .breadcrumb-sep {
    color: var(--fp-text-muted);
    font-size: 13px;
    font-weight: 600;
    opacity: 0.6;
    flex-shrink: 0;
  }

  .breadcrumb-module-label {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--fp-text);
    letter-spacing: 0.01em;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    flex-shrink: 1;
  }

  /* Drive Switcher Dropdown */
  .drive-backdrop {
    position: fixed;
    inset: 0;
    z-index: 998;
    background: transparent;
  }

  .drive-dropdown-menu {
    position: absolute;
    top: calc(100% + 6px);
    left: 0;
    z-index: 999;
    min-width: 290px;
    background: var(--fp-surface-elevated);
    border: 1px solid var(--fp-border-highlight);
    border-radius: 12px;
    padding: 6px;
    box-shadow: var(--fp-shadow-modal);
    backdrop-filter: blur(24px);
    -webkit-backdrop-filter: blur(24px);
    animation: dropdownIn 0.15s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .drive-dropdown-item {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border-radius: 8px;
    background: transparent;
    border: 1px solid transparent;
    color: var(--fp-text);
    cursor: pointer;
    width: 100%;
    text-align: left;
    transition: all 0.12s ease;
  }

  .drive-dropdown-item:hover {
    background: var(--fp-surface2);
  }

  .drive-dropdown-item.active {
    background: rgba(99, 102, 241, 0.16);
    border-color: rgba(99, 102, 241, 0.35);
  }

  .vol-item-icon {
    display: inline-flex;
    align-items: center;
    flex-shrink: 0;
  }

  .vol-item-info {
    flex: 1;
    min-width: 0;
  }

  .vol-item-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .vol-item-name {
    font-size: 13px;
    font-weight: 600;
    color: var(--fp-text-strong);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .vol-item-sub {
    font-size: 11px;
    color: var(--fp-text-muted);
    display: block;
    margin-top: 2px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .vol-item-check {
    font-size: 14px;
    font-weight: 700;
    color: #818cf8;
    flex-shrink: 0;
  }

  .badge-mini {
    font-size: 9px;
    font-weight: 700;
    padding: 1px 4px;
    border-radius: 4px;
    letter-spacing: 0.5px;
    line-height: 1.2;
    flex-shrink: 0;
  }
  .badge-mini.sd {
    background: rgba(236, 72, 153, 0.18);
    color: #f472b6;
    border: 1px solid rgba(236, 72, 153, 0.35);
  }
  .badge-mini.usb {
    background: rgba(59, 130, 246, 0.18);
    color: #60a5fa;
    border: 1px solid rgba(59, 130, 246, 0.35);
  }
  .badge-mini.ssd {
    background: rgba(16, 185, 129, 0.18);
    color: #34d399;
    border: 1px solid rgba(16, 185, 129, 0.35);
  }

  .jev-header-btn {
    background: var(--fp-cyan-soft) !important;
    border-color: rgba(6, 182, 212, 0.35) !important;
    color: var(--fp-cyan-text) !important;
    font-weight: 600;
  }
  .jev-header-btn:hover {
    background: rgba(6, 182, 212, 0.22) !important;
    border-color: rgba(6, 182, 212, 0.55) !important;
    color: var(--fp-text-primary) !important;
    box-shadow: 0 0 12px rgba(6, 182, 212, 0.22);
  }

  /* Left-edge expand handle for collapsed sidebar */
  .edge-expand-handle {
    position: absolute;
    left: 0;
    top: 50%;
    transform: translateY(-50%);
    z-index: 50;
    width: 18px;
    height: 52px;
    background: var(--fp-bg-elevated);
    backdrop-filter: blur(14px);
    -webkit-backdrop-filter: blur(14px);
    border: 1px solid var(--fp-border-strong);
    border-left: none;
    border-radius: 0 8px 8px 0;
    color: var(--fp-text-muted);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    padding: 0;
    opacity: 0.65;
    transition: all 0.22s cubic-bezier(0.16, 1, 0.3, 1);
    box-shadow: var(--fp-shadow-card);
  }

  .edge-expand-handle:hover {
    opacity: 1;
    width: 22px;
    background: var(--fp-bg-card);
    border-color: var(--fp-accent);
    color: var(--fp-cyan-text);
    box-shadow: 2px 0 16px rgba(6, 182, 212, 0.25);
  }

  .edge-expand-arrow {
    font-size: 13px;
    font-weight: 700;
    line-height: 1;
    transition: transform 0.15s ease;
  }

  .edge-expand-handle:hover .edge-expand-arrow {
    transform: translateX(1px);
  }

  .titlebar-right {
    display: flex;
    align-items: center;
    gap: 5px;
    flex-shrink: 0;
    flex-wrap: nowrap;
  }

  .main-content {
    display: flex;
    flex: 1;
    overflow: hidden;
    position: relative;
    z-index: 3;
  }

  .panel {
    flex: 1;
    overflow: hidden;
    position: relative;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .tab-content-wrapper {
    width: 100%;
    height: 100%;
    flex: 1;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    position: relative;
  }

  .tab-content-wrapper.hidden-tab {
    display: none !important;
  }

  .header-scan-badge {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 9px;
    background: var(--fp-accent-soft);
    border: 1px solid rgba(99, 102, 241, 0.42);
    border-radius: 20px;
    color: var(--fp-accent-text);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s ease;
    box-shadow: 0 0 10px rgba(99, 102, 241, 0.18);
    font-family: inherit;
    flex-shrink: 0;
  }

  .header-scan-badge .scan-badge-label {
    max-width: 130px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .header-scan-badge:hover {
    background: rgba(99, 102, 241, 0.25);
    border-color: var(--fp-accent);
    color: var(--fp-text-primary);
  }

  .scan-pulse-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--fp-cyan);
    box-shadow: 0 0 8px var(--fp-cyan);
    animation: scan-dot-pulse 1.4s infinite ease-in-out;
    flex-shrink: 0;
  }

  @keyframes scan-dot-pulse {
    0%, 100% { transform: scale(0.85); opacity: 0.6; }
    50% { transform: scale(1.25); opacity: 1; box-shadow: 0 0 12px #22d3ee; }
  }

  .loading-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    height: 100%;
    gap: 16px;
    color: var(--fp-text-muted);
  }

  .header-action-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 5px 10px;
    font-size: 11.5px;
    font-weight: 500;
    line-height: 1.2;
    color: var(--fp-text-secondary);
    background: var(--fp-bg-subtle);
    border: 1px solid var(--fp-border);
    border-radius: 7px;
    cursor: pointer;
    transition: all 0.15s;
    -webkit-app-region: no-drag;
    white-space: nowrap;
    flex-shrink: 0;
  }
  .header-action-btn:hover {
    color: var(--fp-text-primary);
    background: var(--fp-bg-card);
    border-color: var(--fp-border-strong);
  }
  .action-btn-icon {
    display: inline-flex;
    align-items: center;
    line-height: 1;
    flex-shrink: 0;
  }

  /* Responsive Media Queries */
  @media (max-width: 920px) {
    .drive-crumb-name { max-width: 115px; }
    .header-scan-badge .scan-badge-label { max-width: 85px; }
  }

  @media (max-width: 720px) {
    .action-btn-text { display: none !important; }
    .header-action-btn { padding: 5px 8px; }
    .panel { overflow-y: auto; }
  }

  @media (max-width: 640px) {
    .titlebar { padding-left: 68px; padding-right: 6px; gap: 4px; }
    .header-scan-badge { padding: 3px 6px; }
    .header-scan-badge .scan-badge-label { display: none; }
    .drive-crumb-name { max-width: 90px; }
  }

  .help-btn {
    background: var(--fp-accent-soft);
    border-color: rgba(99, 102, 241, 0.30);
    color: var(--fp-accent-text);
    font-weight: 600;
  }
  .help-btn:hover {
    background: rgba(99, 102, 241, 0.20);
    border-color: rgba(99, 102, 241, 0.50);
    color: var(--fp-text-primary);
  }

  /* Tools & Labs Dropdown Menu */
  .tools-menu-container {
    position: relative;
    display: inline-flex;
    flex-shrink: 0;
  }

  .tools-trigger-btn.active {
    background: var(--fp-accent-soft);
    border-color: rgba(99, 102, 241, 0.45);
    color: var(--fp-text-primary);
  }

  .badge-dot-tiny {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: #10b981;
    box-shadow: 0 0 6px #10b981;
    display: inline-block;
    margin-left: 2px;
  }

  .tools-backdrop {
    position: fixed;
    inset: 0;
    z-index: 999998;
    background: transparent;
  }

  .tools-dropdown {
    position: absolute;
    top: calc(100% + 8px);
    right: 0;
    width: 330px;
    background: var(--fp-surface-elevated);
    border: 1px solid var(--fp-border-highlight);
    border-radius: 12px;
    padding: 8px;
    box-shadow: var(--fp-shadow-modal);
    backdrop-filter: blur(28px);
    -webkit-backdrop-filter: blur(28px);
    z-index: 999999;
    animation: fadeInDropdown 0.14s cubic-bezier(0.16, 1, 0.3, 1);
  }

  @keyframes fadeInDropdown {
    from { opacity: 0; transform: translateY(-4px); }
    to { opacity: 1; transform: translateY(0); }
  }

  .dropdown-header {
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--fp-text-muted);
    padding: 6px 10px 4px 10px;
  }

  .dropdown-item {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 10px;
    background: transparent;
    border: none;
    border-radius: 6px;
    color: var(--fp-text);
    cursor: pointer;
    text-align: left;
    transition: background 0.12s ease;
    font-family: inherit;
  }

  .dropdown-item:hover {
    background: var(--fp-surface2);
  }

  .dropdown-icon {
    display: inline-flex;
    align-items: center;
    color: var(--fp-accent-text);
    flex-shrink: 0;
    line-height: 1;
  }

  .dropdown-label-group {
    display: flex;
    flex-direction: column;
    gap: 1px;
    flex: 1;
    min-width: 0;
  }

  .dropdown-label {
    font-size: 12px;
    font-weight: 600;
    color: var(--fp-text-strong);
  }

  .dropdown-desc {
    font-size: 10px;
    color: var(--fp-text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .dropdown-shortcut {
    font-size: 10px;
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    background: var(--fp-surface2);
    border: 1px solid var(--fp-border);
    border-radius: 4px;
    padding: 1px 5px;
    color: var(--fp-text-muted);
    flex-shrink: 0;
  }

  .dropdown-badge {
    font-size: 9px;
    font-weight: 700;
    background: #10b981;
    color: #041f14;
    border-radius: 4px;
    padding: 1px 5px;
    text-transform: uppercase;
    letter-spacing: 0.03em;
    flex-shrink: 0;
  }

  .dropdown-divider {
    height: 1px;
    background: var(--fp-border);
    margin: 5px 6px;
  }



  .update-desc {
    font-size: 13px;
    line-height: 1.55;
    color: var(--fp-text-secondary);
    margin: 0;
  }

  .btn-update-download {
    background: var(--fp-accent);
    color: #fff;
    padding: 6px 14px;
    border-radius: 7px;
    font-size: 12px;
    font-weight: 600;
    text-decoration: none;
    border: none;
    cursor: pointer;
    transition: opacity 0.15s;
  }
  .btn-update-download:hover { opacity: 0.9; }

  .btn-update-dismiss {
    background: transparent;
    color: var(--fp-text-muted);
    padding: 6px 12px;
    border-radius: 7px;
    font-size: 12px;
    border: 1px solid var(--fp-border);
    cursor: pointer;
  }
  .btn-update-dismiss:hover {
    color: var(--fp-text-primary);
    background: var(--fp-bg-subtle);
  }
  @media (max-width: 768px) {
    .app-layout { max-width: 100vw; }
    .titlebar { overflow-x: auto; padding-left: 8px; }
    .app-layout :global(button) { min-height: 44px; }
    .main-content :global(.sidebar:not(.collapsed)) { position: absolute; inset: 0 auto 0 0; z-index: 8; max-width: 85vw; overflow-y: auto; }
    .panel :global(.hero-card) { flex-wrap: wrap; }
    .panel :global(.overview-container) { min-width: 0; padding-inline: 12px; }
  }
</style>
