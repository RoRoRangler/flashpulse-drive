<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { formatBytes, formatDate, FILE_COLORS, CATEGORY_INFO, extractContainerInfo, evaluateFileSafety } from "./types";
  import type { FileNode, FileCategory, Volume, CategoryItem } from "./types";
  import ConfirmModal from "./ConfirmModal.svelte";
  import Icon from "./ui/Icon.svelte";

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
    if (!start) return [];

    const result: CategoryItem[] = [];
    const visited = new Set<string>();

    function walk(node: FileNode, parentPath: string) {
      if (visited.has(node.path)) return;
      visited.add(node.path);

      if (node.file_type === category) {
        result.push({
          name: node.name,
          path: node.path,
          size: node.size,
          kind: node.kind,
          file_type: node.file_type,
          last_modified: node.last_modified,
          parent_path: parentPath,
          child_count: node.child_count,
        });
      }

      if (node.children && node.children.length > 0) {
        for (const child of node.children) {
          walk(child, node.path);
        }
      }
    }

    if (start.children) {
      for (const child of start.children) {
        walk(child, start.path);
      }
    } else if (start.file_type === category) {
      walk(start, "");
    }

    return result;
  });

  // Category aggregate metrics
  const totalCategoryBytes = $derived(allCategoryItems.reduce((acc, item) => acc + item.size, 0));
  const folderCount = $derived(allCategoryItems.filter(i => i.kind === "directory").length);
  const fileCount = $derived(allCategoryItems.filter(i => i.kind === "file").length);
  const driveTotalBytes = $derived(rootNode?.size ?? volume?.total_space ?? 1);
  const percentOfDrive = $derived(
    driveTotalBytes > 0 ? ((totalCategoryBytes / driveTotalBytes) * 100).toFixed(1) : "0.0"
  );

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
    let items = allCategoryItems;

    // Filter by kind
    if (kindFilter === "directories") {
      items = items.filter(i => i.kind === "directory");
    } else if (kindFilter === "files") {
      items = items.filter(i => i.kind === "file");
    }

    // Filter by search query
    const q = searchQuery.trim().toLowerCase();
    if (q) {
      items = items.filter(i =>
        i.name.toLowerCase().includes(q) || i.path.toLowerCase().includes(q)
      );
    }

    // Sort
    const sorted = [...items];
    if (sortBy === "size") {
      sorted.sort((a, b) => b.size - a.size);
    } else if (sortBy === "name") {
      sorted.sort((a, b) => a.name.localeCompare(b.name));
    } else if (sortBy === "date") {
      sorted.sort((a, b) => (b.last_modified ?? 0) - (a.last_modified ?? 0));
    }

    return sorted;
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
      <div class="category-safety-advice-banner">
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
            onclick={() => scope = "drive"}
            title="Scan entire drive"
          >
            Entire Drive
          </button>
          <button
            class="scope-pill"
            class:active={scope === "current_folder"}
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
            onclick={() => kindFilter = "all"}
          >
            All ({allCategoryItems.length})
          </button>
          {#if folderCount > 0}
            <button
              class="kind-pill"
              class:active={kindFilter === "directories"}
              onclick={() => kindFilter = "directories"}
            >
              📁 Folders ({folderCount})
            </button>
          {/if}
          <button
            class="kind-pill"
            class:active={kindFilter === "files"}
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
            class="search-input"
          />
          {#if searchQuery}
            <button class="clear-search-btn" onclick={() => searchQuery = ""}>✕</button>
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

<style>
  .drawer-backdrop {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    border: none;
    padding: 0;
    margin: 0;
    background: var(--fp-scrim);
    backdrop-filter: blur(4px);
    -webkit-backdrop-filter: blur(4px);
    z-index: 45;
    cursor: default;
  }

  .category-explorer-drawer {
    position: absolute;
    bottom: 0;
    left: 0;
    right: 0;
    height: 68%;
    min-height: 380px;
    max-height: 82%;
    background: var(--fp-bg-elevated);
    backdrop-filter: blur(28px);
    -webkit-backdrop-filter: blur(28px);
    border-top: 1px solid var(--fp-border-strong);
    border-top-left-radius: 16px;
    border-top-right-radius: 16px;
    box-shadow: var(--fp-shadow-modal);
    z-index: 50;
    display: flex;
    flex-direction: column;
    animation: drawer-slide-up 0.25s cubic-bezier(0.16, 1, 0.3, 1);
  }

  @keyframes drawer-slide-up {
    from {
      transform: translateY(100%);
      opacity: 0;
    }
    to {
      transform: translateY(0);
      opacity: 1;
    }
  }

  /* Header */
  .drawer-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 14px 20px;
    border-bottom: 1px solid var(--fp-border);
    position: relative;
  }
  .drawer-header::before {
    content: "";
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    height: 3px;
    background: linear-gradient(90deg, transparent, var(--cat-accent, #6366f1), transparent);
    border-top-left-radius: 16px;
    border-top-right-radius: 16px;
  }

  .header-left {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }
  .category-icon-badge {
    width: 38px;
    height: 38px;
    border-radius: 10px;
    display: flex;
    align-items: center;
    justify-content: center;
    border: 1px solid;
    flex-shrink: 0;
  }
  .category-icon {
    font-size: 20px;
  }
  .category-title-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .category-title {
    font-size: 15px;
    font-weight: 700;
    color: var(--fp-text-primary);
    margin: 0;
  }
  .category-tag {
    font-size: 10.5px;
    font-weight: 700;
    padding: 1px 7px;
    border-radius: 9999px;
    border: 1px solid;
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  }
  .category-desc {
    font-size: 11.5px;
    color: var(--fp-text-muted);
    margin-top: 2px;
    max-width: 600px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .header-right {
    display: flex;
    align-items: center;
    gap: 14px;
    flex-shrink: 0;
  }
  .category-stat-pill {
    display: flex;
    align-items: baseline;
    gap: 6px;
    background: var(--fp-bg-subtle);
    border: 1px solid var(--fp-border);
    padding: 6px 12px;
    border-radius: 8px;
  }
  .stat-num {
    font-size: 14px;
    font-weight: 800;
    color: var(--fp-text-primary);
  }
  .stat-sub {
    font-size: 11px;
    color: var(--fp-text-muted);
  }

  .close-btn {
    background: var(--fp-bg-subtle);
    border: 1px solid var(--fp-border);
    color: var(--fp-text-muted);
    width: 30px;
    height: 30px;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: all 0.15s ease;
  }
  .close-btn:hover {
    background: var(--fp-red-soft);
    border-color: rgba(239, 68, 68, 0.4);
    color: var(--fp-red-text);
  }

  /* Toolbar */
  .drawer-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 20px;
    background: var(--fp-bg-card);
    border-bottom: 1px solid var(--fp-border);
    gap: 12px;
    flex-wrap: wrap;
  }
  .toolbar-group {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }

  /* Scope pills */
  .scope-pill-group,
  .kind-pill-group {
    display: inline-flex;
    background: var(--fp-bg-subtle);
    border: 1px solid var(--fp-border);
    border-radius: 8px;
    padding: 2px;
  }
  .scope-pill,
  .kind-pill {
    background: transparent;
    border: none;
    color: var(--fp-text-muted);
    font-size: 11px;
    font-weight: 600;
    padding: 4px 10px;
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.15s ease;
    white-space: nowrap;
  }
  .scope-pill:hover,
  .kind-pill:hover {
    color: var(--fp-text-primary);
  }
  .scope-pill.active,
  .kind-pill.active {
    background: var(--fp-bg-elevated);
    color: var(--fp-text-primary);
    box-shadow: var(--fp-shadow-card);
  }

  /* Search */
  .search-box {
    position: relative;
    display: flex;
    align-items: center;
  }
  .search-icon {
    position: absolute;
    left: 9px;
    font-size: 11px;
    pointer-events: none;
    opacity: 0.6;
  }
  .search-input {
    background: var(--fp-bg-card);
    border: 1px solid var(--fp-border);
    border-radius: 8px;
    padding: 5px 28px 5px 28px;
    font-size: 11.5px;
    color: var(--fp-text-primary);
    width: 200px;
    outline: none;
    transition: all 0.15s ease;
  }
  .search-input:focus {
    border-color: var(--fp-accent);
    width: 250px;
    box-shadow: 0 0 0 2px var(--fp-accent-soft);
  }
  .clear-search-btn {
    position: absolute;
    right: 8px;
    background: none;
    border: none;
    color: var(--fp-text-muted);
    font-size: 11px;
    cursor: pointer;
    padding: 0;
  }

  /* Sort */
  .sort-select-wrap {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .sort-label {
    font-size: 11px;
    color: var(--fp-text-muted);
  }
  .sort-select {
    background: var(--fp-bg-card);
    border: 1px solid var(--fp-border);
    color: var(--fp-text-primary);
    font-size: 11px;
    border-radius: 6px;
    padding: 4px 8px;
    outline: none;
    cursor: pointer;
  }

  /* Items list */
  .drawer-list-wrap {
    flex: 1;
    overflow-y: auto;
    padding: 10px 20px;
  }
  .items-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .item-card {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 12px;
    background: var(--fp-bg-card);
    border: 1px solid var(--fp-border);
    border-radius: 10px;
    transition: all 0.15s ease;
  }
  .item-card:hover {
    background: var(--fp-surface-hover);
    border-color: var(--fp-border-strong);
    transform: translateY(-1px);
  }
  .item-card.is-dir {
    border-left: 3px solid var(--fp-accent);
  }

  .item-icon-wrap {
    width: 32px;
    height: 32px;
    border-radius: 8px;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 16px;
    flex-shrink: 0;
  }

  .item-main {
    flex: 1;
    min-width: 0;
  }
  .item-title-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .item-name {
    font-size: 13px;
    font-weight: 700;
    color: var(--fp-text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .item-badge.dir-badge {
    font-size: 9.5px;
    font-weight: 600;
    padding: 1px 5px;
    border-radius: 4px;
    background: var(--fp-accent-soft);
    color: var(--fp-accent-text);
    border: 1px solid rgba(99, 102, 241, 0.3);
  }
  .item-container-pill {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    background: var(--fp-bg-subtle);
    border: 1px solid var(--fp-border);
    color: var(--fp-text-secondary);
    font-size: 10px;
    padding: 1px 7px;
    border-radius: 5px;
    cursor: pointer;
    transition: all 0.12s ease;
    white-space: nowrap;
    line-height: 1.4;
    flex-shrink: 0;
  }
  .item-container-pill:hover {
    background: var(--fp-accent-soft);
    border-color: rgba(99, 102, 241, 0.45);
    color: var(--fp-text-primary);
    transform: translateY(-1px);
  }
  .item-path {
    font-size: 10.5px;
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    color: var(--fp-text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    margin-top: 2px;
  }

  .item-size-wrap {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 3px;
    min-width: 95px;
    flex-shrink: 0;
  }
  .item-size {
    font-size: 13px;
    font-weight: 700;
  }
  .size-bar-track {
    width: 75px;
    height: 4px;
    background: var(--fp-meter-track);
    border-radius: 2px;
    overflow: hidden;
  }
  .size-bar-fill {
    height: 100%;
    border-radius: 2px;
    transition: width 0.3s ease;
  }
  .item-date {
    font-size: 9.5px;
    color: var(--fp-text-muted);
    opacity: 0.85;
  }

  .item-actions {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }
  .action-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 5px 9px;
    border-radius: 6px;
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
    border: 1px solid transparent;
    transition: all 0.15s ease;
    white-space: nowrap;
  }
  .finder-btn {
    background: var(--fp-bg-subtle);
    color: var(--fp-text-secondary);
    border-color: var(--fp-border);
  }
  .finder-btn:hover {
    background: var(--fp-surface-hover);
    color: var(--fp-text-primary);
    border-color: var(--fp-border-strong);
  }
  .treemap-btn {
    background: var(--fp-accent-soft);
    color: var(--fp-accent-text);
    border-color: rgba(99, 102, 241, 0.3);
  }
  .treemap-btn:hover {
    background: var(--fp-accent);
    color: #ffffff;
    border-color: var(--fp-accent);
  }
  .trash-btn {
    background: var(--fp-red-soft);
    color: var(--fp-red-text);
    border-color: rgba(239, 68, 68, 0.25);
    padding: 5px 8px;
  }
  .trash-btn:hover {
    background: rgba(239, 68, 68, 0.25);
    border-color: rgba(239, 68, 68, 0.5);
  }

  /* Empty state */
  .empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 48px 20px;
    text-align: center;
  }
  .empty-icon {
    font-size: 36px;
    margin-bottom: 12px;
    opacity: 0.8;
  }
  .empty-title {
    font-size: 14px;
    font-weight: 700;
    color: var(--fp-text-primary);
    margin-bottom: 4px;
  }
  .empty-sub {
    font-size: 12px;
    color: var(--fp-text-muted);
    max-width: 420px;
    line-height: 1.45;
  }

  /* Footer */
  .drawer-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 20px;
    background: var(--fp-bg-card);
    border-top: 1px solid var(--fp-border);
  }
  .footer-left {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11px;
    color: var(--fp-text-muted);
  }
  .footer-chip strong {
    color: var(--fp-text-primary);
  }
  .footer-dot {
    opacity: 0.4;
  }
  .footer-close-btn {
    background: var(--fp-bg-subtle);
    border: 1px solid var(--fp-border);
    color: var(--fp-text-primary);
    font-size: 11.5px;
    font-weight: 600;
    padding: 4px 14px;
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.15s ease;
  }
  .footer-close-btn:hover {
    background: var(--fp-surface-hover);
    border-color: var(--fp-border-strong);
  }

  /* Safety Advice Banner */
  .category-safety-advice-banner {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 18px;
    background: var(--fp-yellow-soft);
    border-bottom: 1px solid rgba(245, 158, 11, 0.22);
    font-size: 11.5px;
    color: var(--fp-yellow-text);
  }
  .safety-advice-icon {
    display: inline-flex;
    align-items: center;
    flex-shrink: 0;
  }
  .safety-advice-text {
    line-height: 1.4;
  }

  .safety-micro-pill {
    font-size: 9px;
    font-weight: 600;
    padding: 1px 5px;
    border-radius: 3px;
    white-space: nowrap;
    border: 1px solid transparent;
  }
  .safety-micro-pill.safe_to_purge {
    background: var(--fp-green-soft);
    color: var(--fp-green-text);
    border-color: rgba(34, 197, 94, 0.28);
  }
  .safety-micro-pill.review_contents {
    background: var(--fp-yellow-soft);
    color: var(--fp-yellow-text);
    border-color: rgba(245, 158, 11, 0.28);
  }
  .safety-micro-pill.high_caution {
    background: var(--fp-red-soft);
    color: var(--fp-red-text);
    border-color: rgba(239, 68, 68, 0.28);
  }
</style>
