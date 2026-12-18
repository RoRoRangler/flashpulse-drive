// Persistent scan caching and category query helpers.

use crate::types::{
    CachedScan, CachedScanSummary, CategoryItem, CategorySummary, FileCategory, FileKind, FileNode,
};
use std::path::{Path, PathBuf};

// ─── Persistent Scan Caching & Incremental Delta Check ──────────────────────

/// Resolve a persistent JSON cache file path for a given volume mount point
pub fn get_cache_file_path(app_data_dir: &Path, mount_point: &str) -> PathBuf {
    let cache_dir = app_data_dir.join("scan_cache");
    let safe_name = if mount_point == "/" {
        "root".to_string()
    } else {
        mount_point.trim_start_matches('/').replace('/', "_")
    };
    cache_dir.join(format!("{}.json", safe_name))
}

/// Persist a completed scan treemap to disk
pub fn save_scan_to_cache(
    app_data_dir: &Path,
    mount_point: &str,
    root_node: &FileNode,
) -> anyhow::Result<()> {
    let cache_file = get_cache_file_path(app_data_dir, mount_point);
    if let Some(parent) = cache_file.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let cached = CachedScan {
        mount_point: mount_point.to_string(),
        scan_timestamp: crate::commands::util::unix_timestamp_secs(),
        total_bytes: root_node.size,
        file_count: root_node.child_count,
        root_node: root_node.clone(),
    };

    let file = std::fs::File::create(&cache_file)?;
    let writer = std::io::BufWriter::new(file);
    serde_json::to_writer(writer, &cached)?;
    Ok(())
}

/// Load a previously saved scan from disk
pub fn load_scan_from_cache(app_data_dir: &Path, mount_point: &str) -> Option<CachedScan> {
    let cache_file = get_cache_file_path(app_data_dir, mount_point);
    if !cache_file.exists() {
        return None;
    }
    let file = std::fs::File::open(&cache_file).ok()?;
    let reader = std::io::BufReader::new(file);
    serde_json::from_reader(reader).ok()
}

/// Load summary metadata for a previously saved scan without full tree parsing
pub fn load_scan_summary_from_cache(
    app_data_dir: &Path,
    mount_point: &str,
) -> Option<CachedScanSummary> {
    let cached = load_scan_from_cache(app_data_dir, mount_point)?;
    Some(CachedScanSummary {
        mount_point: cached.mount_point,
        scan_timestamp: cached.scan_timestamp,
        total_bytes: cached.total_bytes,
        file_count: cached.file_count,
    })
}

/// Prune orphaned scan cache files for volumes that are no longer mounted.
/// Call this on startup after get_volumes() to prevent unbounded disk accumulation.
/// Converts each active mount point to its expected cache filename and removes any
/// `.json` files in the scan_cache/ directory that don't match any active volume.
pub fn prune_stale_caches(app_data_dir: &Path, active_mount_points: &[&str]) {
    let cache_dir = app_data_dir.join("scan_cache");
    if !cache_dir.exists() {
        return;
    }

    // Build the set of valid cache file names for currently mounted volumes
    let valid_names: std::collections::HashSet<String> = active_mount_points
        .iter()
        .map(|mp| {
            let safe = if *mp == "/" {
                "root".to_string()
            } else {
                mp.trim_start_matches('/').replace('/', "_")
            };
            format!("{}.json", safe)
        })
        .collect();

    // Walk cache dir and remove any .json files not in the valid set
    if let Ok(entries) = std::fs::read_dir(&cache_dir) {
        for entry in entries.flatten() {
            let fname = entry.file_name().to_string_lossy().to_string();
            if fname.ends_with(".json") && !valid_names.contains(&fname) {
                let _ = std::fs::remove_file(entry.path());
                log::debug!("Pruned stale scan cache: {}", fname);
            }
        }
    }
}

/// Query all files and folders of a specific category from the cached scan.
/// Filters, sorts, and limits in pure Rust without loading full tree into WebKit JS memory.
pub fn query_category_files(
    app_data_dir: &Path,
    mount_point: &str,
    target_category: FileCategory,
    kind_filter: Option<&str>,
    sort_by: Option<&str>,
    search_query: Option<&str>,
    limit: usize,
) -> Vec<CategoryItem> {
    let cached = match load_scan_from_cache(app_data_dir, mount_point) {
        Some(c) => c,
        None => return Vec::new(),
    };

    let mut results = Vec::new();
    let query_lower = search_query
        .map(|q| q.trim().to_lowercase())
        .filter(|q| !q.is_empty());

    fn collect_category_items(
        node: &FileNode,
        parent: &str,
        target_cat: FileCategory,
        kind_filter: Option<&str>,
        query: Option<&str>,
        out: &mut Vec<CategoryItem>,
    ) {
        if node.file_type == target_cat {
            let matches_kind = match kind_filter {
                Some("directories") => matches!(node.kind, FileKind::Directory),
                Some("files") => matches!(node.kind, FileKind::File),
                _ => true,
            };

            let matches_search = match query {
                Some(q) => {
                    node.name.to_lowercase().contains(q) || node.path.to_lowercase().contains(q)
                }
                None => true,
            };

            if matches_kind && matches_search {
                out.push(CategoryItem {
                    name: node.name.clone(),
                    path: node.path.clone(),
                    size: node.size,
                    kind: node.kind.clone(),
                    file_type: node.file_type,
                    last_modified: node.last_modified,
                    parent_path: parent.to_string(),
                    child_count: Some(node.child_count),
                });
            }
        }

        if let Some(children) = &node.children {
            for child in children {
                collect_category_items(child, &node.path, target_cat, kind_filter, query, out);
            }
        }
    }

    if let Some(children) = &cached.root_node.children {
        for child in children {
            collect_category_items(
                child,
                &cached.root_node.path,
                target_category,
                kind_filter,
                query_lower.as_deref(),
                &mut results,
            );
        }
    } else if cached.root_node.file_type == target_category {
        collect_category_items(
            &cached.root_node,
            "",
            target_category,
            kind_filter,
            query_lower.as_deref(),
            &mut results,
        );
    }

    // Sort results
    match sort_by.unwrap_or("size") {
        "name" => results.sort_by_key(|a| a.name.to_lowercase()),
        "date" => results.sort_by_key(|b| std::cmp::Reverse(b.last_modified)),
        _ => results.sort_by_key(|b| std::cmp::Reverse(b.size)), // default: largest first
    }

    if limit > 0 && results.len() > limit {
        results.truncate(limit);
    }

    results
}

/// Compute category totals (bytes and file counts) across the active cached scan in pure Rust
pub fn query_category_summary(app_data_dir: &Path, mount_point: &str) -> Vec<CategorySummary> {
    let cached = match load_scan_from_cache(app_data_dir, mount_point) {
        Some(c) => c,
        None => return Vec::new(),
    };

    use std::collections::HashMap;
    let mut map: HashMap<FileCategory, (u64, usize, usize)> = HashMap::new();

    fn traverse_totals(node: &FileNode, map: &mut HashMap<FileCategory, (u64, usize, usize)>) {
        let entry = map.entry(node.file_type).or_insert((0, 0, 0));
        match node.kind {
            FileKind::Directory => {
                entry.2 += 1;
                // Only add size for depth-truncated leaf directories (children: None) whose
                // descendants were collapsed into `node.size`; never double-count directory aggregates.
                if node.children.is_none() {
                    entry.0 += node.size;
                }
            }
            FileKind::File | FileKind::Symlink => {
                entry.0 += node.size;
                entry.1 += 1;
            }
        }

        if let Some(children) = &node.children {
            for child in children {
                traverse_totals(child, map);
            }
        }
    }

    traverse_totals(&cached.root_node, &mut map);

    let mut summaries: Vec<CategorySummary> = map
        .into_iter()
        .map(|(cat, (bytes, files, dirs))| CategorySummary {
            category: cat,
            total_bytes: bytes,
            file_count: files,
            dir_count: dirs,
        })
        .collect();

    summaries.sort_by_key(|b| std::cmp::Reverse(b.total_bytes));
    summaries
}
