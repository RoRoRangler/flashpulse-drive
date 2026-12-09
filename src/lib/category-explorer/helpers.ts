import type { CategoryItem, FileCategory, FileNode } from "../types";

export function collectCategoryItems(start: FileNode | null, category: FileCategory) {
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
}

export function filterAndSortItems(
  allCategoryItems: CategoryItem[],
  kindFilter: "all" | "directories" | "files",
  searchQuery: string,
  sortBy: "size" | "name" | "date",
) {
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
}

export function formatDrivePercent(bytes: number, total: number) {
  return total > 0 ? ((bytes / total) * 100).toFixed(1) : "0.0";
}
