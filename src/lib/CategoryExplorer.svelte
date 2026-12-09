<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { formatBytes, formatDate, FILE_COLORS, CATEGORY_INFO, extractContainerInfo, evaluateFileSafety } from "./types";
  import type { FileNode, FileCategory, Volume, CategoryItem } from "./types";
  import ConfirmModal from "./ConfirmModal.svelte";
  import Icon from "./ui/Icon.svelte";
  import { collectCategoryItems, filterAndSortItems, formatDrivePercent } from "./category-explorer/helpers";

  let {
    category = null,
    rootNode = null,
    currentNode = null,
    volume = null,
    isOpen = false,
    onClose,
    onSelectCategory,
    onNavigateToItem,
    onTrashItem,
    onRevealInFinder,
  }: {
    category: FileCategory | null;
    rootNode: FileNode | null;
    currentNode: FileNode | null;
    volume: Volume | null;
    isOpen: boolean;
    onClose: () => void;
    onSelectCategory: (cat: FileCategory | null) => void;
    onNavigateToItem: (item: CategoryItem) => void;
    onTrashItem: (item: CategoryItem) => Promise<void>;
    onRevealInFinder: (path: string) => void;
  } = $props();

  let scope = $state<"drive" | "current_folder">("drive");
  let kindFilter = $state<"all" | "directories" | "files">("all");
  let searchQuery = $state("");
  let sortBy = $state<"size" | "name" | "date">("size");
  let trashConfirmItem = $state<CategoryItem | null>(null);
  let trashing = $state(false);

  // Active category metadata
  const currentMeta = $derived(category ? CATEGORY_INFO[category] : null);
  const categoryColor = $derived(category ? FILE_COLORS[category] ?? "#94a3b8" : "#94a3b8");

  // Collect all items of this category recursively
  const allCategoryItems = $derived.by<CategoryItem[]>(() => {
    if (!category) return [];
    const start = scope === "current_folder" ? (currentNode ?? rootNode) : rootNode;
    return collectCategoryItems(start, category);
  });

  // Category aggregate metrics
  const totalCategoryBytes = $derived(allCategoryItems.reduce((acc, item) => acc + item.size, 0));
  const folderCount = $derived(allCategoryItems.filter(i => i.kind === "directory").length);
  const fileCount = $derived(allCategoryItems.filter(i => i.kind === "file").length);
  const driveTotalBytes = $derived(rootNode?.size ?? volume?.total_space ?? 1);
  const percentOfDrive = $derived(formatDrivePercent(totalCategoryBytes, driveTotalBytes));

  let rustCategoryItems = $state<CategoryItem[] | null>(null);
  let loadingRustItems = $state(false);

  $effect(() => {
    const mount = volume?.mount_point ?? null;
    const cat = category;
    if (isOpen && mount && cat && scope === "drive") {
      loadingRustItems = true;
      invoke<CategoryItem[]>("get_category_files", {
        mountPoint: mount,
        category: cat,
        kindFilter: kindFilter === "all" ? null : kindFilter,
        sortBy: sortBy,
        searchQuery: searchQuery.trim() ? searchQuery.trim() : null,
        limit: 500,
      })
      .then(items => {
        rustCategoryItems = items;
      })
      .catch(e => {
        console.warn("Rust category query fallback:", e);
        rustCategoryItems = null;
      })
      .finally(() => {
        loadingRustItems = false;
      });
    } else {
      rustCategoryItems = null;
    }
  });

  // Filter and sort items for display
  const displayedItems = $derived.by<CategoryItem[]>(() => {
    if (scope === "drive" && rustCategoryItems) {
      return rustCategoryItems;
    }
    return filterAndSortItems(allCategoryItems, kindFilter, searchQuery, sortBy);
  });

  async function handleConfirmTrash() {
    if (!trashConfirmItem) return;
    trashing = true;
    try {
      await onTrashItem(trashConfirmItem);
    } finally {
      trashing = false;
      trashConfirmItem = null;
    }
  }

  onMount(() => {
    function handleEsc(e: KeyboardEvent) {
      if (e.key === "Escape" && isOpen) {
        onClose();
      }
    }
    window.addEventListener("keydown", handleEsc);
    return () => window.removeEventListener("keydown", handleEsc);
  });
</script>

{#if isOpen && category && currentMeta}
  <button
    type="button"
    class="drawer-backdrop"
    aria-label="Close Category Explorer"
    onclick={onClose}
  ></button>
  <div class="category-explorer-drawer" role="dialog" aria-modal="true" aria-label="{currentMeta.label} Explorer">
    <!-- Header -->
    <div class="drawer-header" style="--cat-accent: {categoryColor}">
      <div class="header-left">
        <div class="category-icon-badge" style="background: {categoryColor}25; border-color: {categoryColor}55;">
          <span class="category-icon">{currentMeta.icon}</span>
        </div>
        <div>
          <div class="category-title-row">
            <h3 class="category-title">{currentMeta.label}</h3>
            <span class="category-tag" style="background: {categoryColor}22; color: {categoryColor}; border-color: {categoryColor}44;">
              {category}
            </span>
          </div>
          <div class="category-desc">{currentMeta.description}</div>
        </div>
      </div>

      <div class="header-right">
        <div class="category-stat-pill">
          <span class="stat-num">{formatBytes(totalCategoryBytes)}</span>
          <span class="stat-sub">({percentOfDrive}% of drive · {allCategoryItems.length} items)</span>
        </div>
        <button type="button" class="close-btn" onclick={onClose} aria-label="Close Category Explorer" title="Close Category Explorer (Esc)">
          <Icon name="close" size={13} />
        </button>
      </div>
    </div>

    {#if currentMeta.safetyAdvice}
      <div class="category-safety-advice-banner" role="alert">
        <span class="safety-advice-icon"><Icon name="info" size={14} /></span>
        <span class="safety-advice-text">{currentMeta.safetyAdvice}</span>
      </div>
    {/if}

    <!-- Toolbar: Scope, Kind Filter, Search, Sort -->
    <div class="drawer-toolbar">
      <div class="toolbar-group">
        <!-- Scope toggle -->
        <div class="scope-pill-group">
          <button
            class="scope-pill"
            class:active={scope === "drive"}
            aria-pressed={scope === "drive"}
            onclick={() => scope = "drive"}
            title="Scan entire drive"
          >
            Entire Drive
          </button>
          <button
            class="scope-pill"
            class:active={scope === "current_folder"}
            aria-pressed={scope === "current_folder"}
            onclick={() => scope = "current_folder"}
            title="Scan only within currently drilled folder"
          >
            Current Folder
          </button>
        </div>

        <!-- Kind filter -->
        <div class="kind-pill-group">
          <button
            class="kind-pill"
            class:active={kindFilter === "all"}
            aria-pressed={kindFilter === "all"}
            onclick={() => kindFilter = "all"}
          >
            All ({allCategoryItems.length})
          </button>
          {#if folderCount > 0}
            <button
              class="kind-pill"
              class:active={kindFilter === "directories"}
              aria-pressed={kindFilter === "directories"}
              onclick={() => kindFilter = "directories"}
            >
              📁 Folders ({folderCount})
            </button>
          {/if}
          <button
            class="kind-pill"
            class:active={kindFilter === "files"}
            aria-pressed={kindFilter === "files"}
            onclick={() => kindFilter = "files"}
          >
            📄 Files ({fileCount})
          </button>
        </div>
      </div>

      <div class="toolbar-group">
        <!-- Live search input -->
        <div class="search-box">
          <span class="search-icon">🔍</span>
          <input
            type="text"
            bind:value={searchQuery}
            placeholder="Search in {currentMeta.shortLabel}..."
            class="search-input" aria-label="Search in {currentMeta.shortLabel}"
          />
          {#if searchQuery}
            <button class="clear-search-btn" aria-label="Clear search" onclick={() => searchQuery = ""}>✕</button>
          {/if}
        </div>

        <!-- Sort dropdown -->
        <div class="sort-select-wrap">
          <label for="cat-sort-select" class="sort-label">Sort:</label>
          <select id="cat-sort-select" bind:value={sortBy} class="sort-select">
            <option value="size">Largest First</option>
            <option value="name">Name (A-Z)</option>
            <option value="date">Recently Modified</option>
          </select>
        </div>
      </div>
    </div>

    <!-- Items List -->
    <div class="drawer-list-wrap">
      {#if displayedItems.length === 0}
        <div class="empty-state">
          <span class="empty-icon">{searchQuery ? "🔍" : currentMeta.icon}</span>
          <div class="empty-title">
            {searchQuery ? `No matches for "${searchQuery}"` : `No ${currentMeta.label} items found`}
          </div>
          <div class="empty-sub">
            {searchQuery
              ? "Try adjusting your search query or switching scope to Entire Drive."
              : `This ${scope === "current_folder" ? "folder" : "drive"} has no files categorized as ${currentMeta.shortLabel}.`}
          </div>
        </div>
      {:else}
        <div class="items-list">
          {#each displayedItems as item (item.path)}
            {@const propPercent = totalCategoryBytes > 0 ? (item.size / totalCategoryBytes) * 100 : 0}
            {@const containerInfo = extractContainerInfo(item.path)}
            {@const itemSafety = evaluateFileSafety(item.path, item.file_type)}
            <div class="item-card" class:is-dir={item.kind === "directory"}>
              <!-- Kind Icon -->
              <div class="item-icon-wrap" style="background: {categoryColor}18; color: {categoryColor}">
                {item.kind === "directory" ? "📁" : currentMeta.icon}
              </div>

              <!-- Main Info -->
              <div class="item-main">
                <div class="item-title-row">
                  <span class="item-name" title={item.name}>{item.name}</span>
                  {#if item.kind === "directory" && item.child_count}
                    <span class="item-badge dir-badge">{item.child_count.toLocaleString()} items</span>
                  {/if}
                  <button
                    class="item-container-pill"
                    onclick={() => onNavigateToItem({
                      name: containerInfo.name,
                      path: containerInfo.path,
                      size: item.size,
                      kind: "directory",
                      file_type: item.file_type,
                      last_modified: null,
                      parent_path: null,
                      child_count: null,
                    })}
                    title="Jump to enclosing folder in Treemap: {containerInfo.path}"
                  >
                    <span>{containerInfo.icon}</span>
                    <span>{containerInfo.name}</span>
                  </button>
                  <span class="safety-micro-pill {itemSafety.tier}">
                    {itemSafety.badgeIcon} {itemSafety.badgeLabel}
                  </span>
                </div>
                <div class="item-path" title={item.path}>
                  {item.path}
                </div>
              </div>

              <!-- Size & Bar -->
              <div class="item-size-wrap">
                <div class="item-size" style="color: {categoryColor}">
                  {formatBytes(item.size)}
                </div>
                <div class="size-bar-track" title="{propPercent.toFixed(1)}% of {currentMeta.shortLabel}">
                  <div
                    class="size-bar-fill"
                    style="width: {Math.max(propPercent, 3)}%; background: {categoryColor};"
                  ></div>
                </div>
                {#if item.last_modified}
                  <div class="item-date">{formatDate(item.last_modified)}</div>
                {/if}
              </div>

              <!-- Action buttons -->
              <div class="item-actions">
                <button
                  type="button"
                  class="action-btn finder-btn"
                  onclick={() => onRevealInFinder(item.path)}
                  title="Reveal in macOS Finder"
                >
                  <Icon name="folder" size={12} />
                  <span>Finder</span>
                </button>
                <button
                  type="button"
                  class="action-btn treemap-btn"
                  onclick={() => onNavigateToItem(item)}
                  title="Jump directly to this item in Treemap"
                >
                  <Icon name="map" size={12} />
                  <span>Treemap</span>
                </button>
                <button
                  type="button"
                  class="action-btn trash-btn"
                  onclick={() => trashConfirmItem = item}
                  aria-label="Move {item.name} to Trash"
                  title="Move this file or folder to macOS Trash"
                >
                  <Icon name="trash" size={13} />
                </button>
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </div>

    <!-- Drawer Footer -->
    <div class="drawer-footer">
      <div class="footer-left">
        <span class="footer-chip">
          Showing <strong>{displayedItems.length}</strong> of <strong>{allCategoryItems.length}</strong> items
        </span>
        <span class="footer-dot">·</span>
        <span class="footer-chip">
          Scope: <strong>{scope === "drive" ? "Entire Drive" : "Current Folder"}</strong>
        </span>
      </div>
      <div class="footer-right">
        <button class="footer-close-btn" onclick={onClose}>
          Done
        </button>
      </div>
    </div>
  </div>
{/if}

<!-- Trash Confirmation Modal -->
<ConfirmModal
  open={Boolean(trashConfirmItem)}
  title="Move to macOS Trash?"
  message="Are you sure you want to move '{trashConfirmItem?.name}' ({trashConfirmItem ? formatBytes(trashConfirmItem.size) : ''}) to the Trash?\n\nPath: {trashConfirmItem?.path}\n\nYou can recover it from the Trash if needed."
  confirmLabel={trashing ? "Moving..." : "Move to Trash"}
  cancelLabel="Keep File"
  dangerous={true}
  onConfirm={handleConfirmTrash}
  onClose={() => trashConfirmItem = null}
/>

<style lang="postcss">
  @import "./category-explorer/categoryExplorer.css";
</style>
