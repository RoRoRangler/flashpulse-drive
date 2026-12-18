// Incremental delta refresh for cached filesystem trees.

use super::{categorize_file, prune_children_if_needed, scan_full, ACTIVE_SCAN_ID};
use crate::types::{CachedScan, FileCategory, FileKind, FileNode, ScanProgress};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::UNIX_EPOCH;

/// Recursively refreshes a directory node using cached subtree where mtime <= scan_ts
pub(super) fn delta_refresh_dir_node<F>(
    dir_path: &Path,
    cached_node: Option<FileNode>,
    scan_ts: i64,
    depth: usize,
    max_depth: usize,
    scan_id: u64,
    progress_cb: &F,
) -> FileNode
where
    F: Fn(ScanProgress) + Send + Sync,
{
    let dir_name = dir_path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "/".to_string());
    let path_str = dir_path.to_string_lossy().to_string();
    // Report progress callback for live UI updates during delta refresh
    progress_cb(ScanProgress {
        scan_id,
        root_path: path_str.clone(),
        files_scanned: 0,
        dirs_scanned: 1,
        bytes_scanned: 0,
        current_path: path_str.clone(),
        is_complete: false,
    });

    let meta = match dir_path.metadata() {
        Ok(m) => m,
        Err(_) => {
            return cached_node.unwrap_or_else(|| FileNode {
                name: dir_name,
                path: path_str,
                size: 0,
                kind: FileKind::Directory,
                file_type: FileCategory::Other,
                children: Some(Vec::new()),
                child_count: 0,
                last_modified: None,
                last_accessed: None,
                is_symlink: false,
            });
        }
    };

    let dir_mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    // If we have reached max_depth, reuse unchanged leaf directory or aggregate via scan_full(0)
    if depth >= max_depth {
        if let Some(existing) = cached_node {
            if dir_mtime <= scan_ts {
                return existing;
            }
        }
        return scan_full(dir_path, 0, 0, scan_id, &|_| {}).unwrap_or(FileNode {
            name: dir_name,
            path: path_str,
            size: 0,
            kind: FileKind::Directory,
            file_type: FileCategory::Other,
            children: None,
            child_count: 0,
            last_modified: Some(dir_mtime),
            last_accessed: None,
            is_symlink: false,
        });
    }

    // If this directory's modification timestamp is <= previous scan timestamp
    // and we already have a cached node with its children, REUSE IT DIRECTLY (0 extra disk I/O)!
    if let Some(mut existing) = cached_node {
        if dir_mtime <= scan_ts && existing.children.is_some() {
            return existing;
        }

        // Directory modified since last scan: inspect direct children and only descend into changed subdirs
        let mut existing_children_map: HashMap<String, FileNode> = existing
            .children
            .take()
            .unwrap_or_default()
            .into_iter()
            .map(|c| (c.name.clone(), c))
            .collect();

        let mut refreshed_children: Vec<FileNode> = Vec::new();

        if let Ok(entries) = std::fs::read_dir(dir_path) {
            for entry_res in entries.flatten() {
                if scan_id > 0 && ACTIVE_SCAN_ID.load(Ordering::Relaxed) > scan_id {
                    break;
                }
                let child_name = entry_res.file_name().to_string_lossy().to_string();
                let child_path = entry_res.path();

                if child_name == "Volumes"
                    || child_name == ".Spotlight-V100"
                    || child_name == ".fseventsd"
                    || child_name == ".DocumentRevisions-V100"
                    || child_name == ".TemporaryItems"
                    || child_name == ".Trashes"
                    || child_name == ".timemachine"
                    || child_name == "MobileBackups"
                    || child_name == ".MobileBackups"
                    || child_name == "Mobile Documents"
                    || child_name == "CloudStorage"
                {
                    continue;
                }

                let child_meta = match entry_res.metadata() {
                    Ok(m) => m,
                    Err(_) => continue,
                };

                let child_mtime = child_meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0);

                if child_meta.is_dir() {
                    let cached_child = existing_children_map.remove(&child_name);
                    if child_mtime <= scan_ts {
                        if let Some(child) = cached_child {
                            refreshed_children.push(child);
                            continue;
                        }
                    }

                    if depth + 1 < max_depth {
                        refreshed_children.push(delta_refresh_dir_node(
                            &child_path,
                            cached_child,
                            scan_ts,
                            depth + 1,
                            max_depth,
                            scan_id,
                            progress_cb,
                        ));
                    } else if let Ok(full_tree) = scan_full(&child_path, 0, 0, scan_id, &|_| {}) {
                        refreshed_children.push(full_tree);
                    }
                } else if child_meta.is_file() {
                    let size = child_meta.len();
                    let cat = categorize_file(&child_path);
                    refreshed_children.push(FileNode {
                        name: child_name,
                        path: child_path.to_string_lossy().to_string(),
                        size,
                        kind: FileKind::File,
                        file_type: cat,
                        children: None,
                        child_count: 0,
                        last_modified: Some(child_mtime),
                        last_accessed: None,
                        is_symlink: child_meta.file_type().is_symlink(),
                    });
                }
            }
        }

        let total_size: u64 = refreshed_children.iter().map(|c| c.size).sum();
        let total_files: usize = refreshed_children
            .iter()
            .map(|c| {
                c.child_count
                    + if matches!(c.kind, FileKind::File) {
                        1
                    } else {
                        0
                    }
            })
            .sum();
        let pruned_children = prune_children_if_needed(&existing.path, refreshed_children);

        FileNode {
            name: existing.name,
            path: existing.path,
            size: total_size,
            kind: FileKind::Directory,
            file_type: existing.file_type,
            children: Some(pruned_children),
            child_count: total_files,
            last_modified: Some(dir_mtime),
            last_accessed: existing.last_accessed,
            is_symlink: existing.is_symlink,
        }
    } else {
        let remaining_depth = max_depth.saturating_sub(depth);
        scan_full(dir_path, 0, remaining_depth, scan_id, &|_| {}).unwrap_or_else(|_| FileNode {
            name: dir_name,
            path: path_str,
            size: 0,
            kind: FileKind::Directory,
            file_type: FileCategory::Other,
            children: if remaining_depth > 0 {
                Some(Vec::new())
            } else {
                None
            },
            child_count: 0,
            last_modified: Some(dir_mtime),
            last_accessed: None,
            is_symlink: false,
        })
    }
}

/// Perform a lightning-fast delta check on an already cached scan.
/// Examines folder mtimes against the previous scan timestamp recursively.
/// Unchanged subtrees are kept instantly without touching disk; only modified directories are refreshed.
pub fn quick_delta_check<F>(
    root: &Path,
    mut cached: CachedScan,
    scan_id: u64,
    progress_cb: &F,
) -> anyhow::Result<FileNode>
where
    F: Fn(ScanProgress) + Send + Sync,
{
    if scan_id > 0 && ACTIVE_SCAN_ID.load(Ordering::Relaxed) > scan_id {
        return Err(anyhow::anyhow!("Scan cancelled"));
    }

    let root_path_str = root.to_string_lossy().to_string();
    let scan_ts = cached.scan_timestamp;

    progress_cb(ScanProgress {
        scan_id,
        root_path: root_path_str.clone(),
        files_scanned: cached.file_count as u64,
        dirs_scanned: 1,
        bytes_scanned: cached.total_bytes,
        current_path: format!(
            "[Quick Check] Verifying {} directory modification timestamps…",
            cached.mount_point
        ),
        is_complete: false,
    });

    let current_children = cached.root_node.children.take().unwrap_or_default();
    let mut refreshed_children: Vec<FileNode> = Vec::new();
    let mut existing_map: HashMap<String, FileNode> = current_children
        .into_iter()
        .map(|node| (node.name.clone(), node))
        .collect();

    if let Ok(entries) = std::fs::read_dir(root) {
        for entry_res in entries.flatten() {
            if scan_id > 0 && ACTIVE_SCAN_ID.load(Ordering::Relaxed) > scan_id {
                return Err(anyhow::anyhow!("Scan cancelled"));
            }

            let file_name = entry_res.file_name().to_string_lossy().to_string();
            let path = entry_res.path();

            if file_name == "Volumes"
                || file_name == ".Spotlight-V100"
                || file_name == ".fseventsd"
                || file_name == ".Trashes"
            {
                continue;
            }

            let metadata = match entry_res.metadata() {
                Ok(m) => m,
                Err(_) => continue,
            };

            let modified_ts = metadata
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);

            if metadata.is_dir() {
                // If directory mtime <= previous scan timestamp and we already have cached subtree, keep it!
                if modified_ts <= scan_ts && existing_map.contains_key(&file_name) {
                    refreshed_children.push(existing_map.remove(&file_name).unwrap());
                } else {
                    // Directory was modified or newly created: refresh with recursive delta check
                    progress_cb(ScanProgress {
                        scan_id,
                        root_path: root_path_str.clone(),
                        files_scanned: cached.file_count as u64,
                        dirs_scanned: refreshed_children.len() as u64,
                        bytes_scanned: cached.total_bytes,
                        current_path: format!(
                            "[Quick Check] Updating changed folder: {}",
                            path.to_string_lossy()
                        ),
                        is_complete: false,
                    });

                    let cached_child = existing_map.remove(&file_name);
                    let refreshed_dir = delta_refresh_dir_node(
                        &path,
                        cached_child,
                        scan_ts,
                        1,
                        5,
                        scan_id,
                        progress_cb,
                    );
                    refreshed_children.push(refreshed_dir);
                }
            } else if metadata.is_file() {
                let size = metadata.len();
                let cat = categorize_file(&path);
                refreshed_children.push(FileNode {
                    name: file_name,
                    path: path.to_string_lossy().to_string(),
                    size,
                    kind: FileKind::File,
                    file_type: cat,
                    children: None,
                    child_count: 0,
                    last_modified: Some(modified_ts),
                    last_accessed: None,
                    is_symlink: metadata.file_type().is_symlink(),
                });
            }
        }
    }

    let total_size: u64 = refreshed_children.iter().map(|c| c.size).sum();
    let total_files: usize = refreshed_children
        .iter()
        .map(|c| {
            c.child_count
                + if matches!(c.kind, FileKind::File) {
                    1
                } else {
                    0
                }
        })
        .sum();
    let pruned_children = prune_children_if_needed(&root_path_str, refreshed_children);

    let updated_root = FileNode {
        name: cached.root_node.name.clone(),
        path: root_path_str.clone(),
        size: total_size,
        kind: FileKind::Directory,
        file_type: FileCategory::Other,
        children: Some(pruned_children),
        child_count: total_files,
        last_modified: Some(crate::commands::util::unix_timestamp_secs()),
        last_accessed: None,
        is_symlink: false,
    };

    progress_cb(ScanProgress {
        scan_id,
        root_path: root_path_str,
        files_scanned: total_files as u64,
        dirs_scanned: 1,
        bytes_scanned: total_size,
        current_path: "Quick Check complete".to_string(),
        is_complete: true,
    });

    Ok(updated_root)
}
