// Scanner module — parallel filesystem traversal using jwalk + rayon

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(any(target_os = "macos", target_os = "linux"))]
use std::os::unix::fs::MetadataExt;

use jwalk::WalkDir;

use crate::types::{
    CachedScan, CachedScanSummary, CategoryItem, CategorySummary, FileCategory, FileKind, FileNode,
    ScanProgress,
};

/// Shared dedicated thread pool for filesystem traversal.
/// Tuned specifically for Apple Silicon and Intel MacBook Pros:
/// Intel Core i7/i9 models feature 8-16 threads which, if pegged unthrottled by jwalk,
/// cause rapid thermal throttling and 6000 RPM fan noise.
/// Capping crawl concurrency to min(4, available_cores) yields peak NVMe/SATA I/O throughput
/// while maintaining thermal headroom and silent operation.
static SCAN_POOL: once_cell::sync::Lazy<Arc<rayon::ThreadPool>> =
    once_cell::sync::Lazy::new(|| {
        let cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        let threads = std::cmp::min(4, cores);
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .thread_name(|idx| format!("flashpulse-crawler-{}", idx))
            .build()
            .expect("Failed to initialize scanner thread pool");
        Arc::new(pool)
    });

/// Global cancel flag — set to true to abort an in-progress scan
static CANCEL_FLAG: std::sync::OnceLock<Arc<AtomicBool>> = std::sync::OnceLock::new();

pub fn cancel_flag() -> Arc<AtomicBool> {
    CANCEL_FLAG
        .get_or_init(|| Arc::new(AtomicBool::new(false)))
        .clone()
}

/// Global atomic scan generation counter. Incrementing this counter instantly invalidates any running scan.
static ACTIVE_SCAN_ID: AtomicU64 = AtomicU64::new(0);

pub fn next_scan_id() -> u64 {
    ACTIVE_SCAN_ID.fetch_add(1, Ordering::SeqCst) + 1
}

#[allow(dead_code)]
pub fn current_scan_id() -> u64 {
    ACTIVE_SCAN_ID.load(Ordering::Relaxed)
}

pub fn cancel_all_scans() {
    ACTIVE_SCAN_ID.fetch_add(1, Ordering::SeqCst);
}

/// Categorize a file based on its extension, path, and magic bytes
pub fn categorize_file(path: &Path) -> FileCategory {
    let path_str = path.to_string_lossy();

    // High-priority directory heuristics
    if path_str.contains("/Developer/Xcode/DerivedData")
        || path_str.contains("/Developer/CoreSimulator")
    {
        return FileCategory::XcodeData;
    }
    if path_str.contains("node_modules")
        || path_str.contains("/target/debug")
        || path_str.contains("/target/release")
        || path_str.contains("/.venv")
        || path_str.contains("/venv/")
        || path_str.contains("/site-packages")
        || path_str.contains("/.git/")
        || path_str.contains("/Pods/")
    {
        return FileCategory::Developer;
    }
    if path_str.contains("/Docker") || path_str.contains("/Parallels") || path_str.contains("/UTM")
    {
        return FileCategory::Virtualization;
    }
    if path_str.contains("/Library/Caches")
        || path_str.contains("/.cache")
        || path_str.contains("/Homebrew/downloads")
    {
        return FileCategory::SystemCache;
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    match ext.as_str() {
        // Developer & Code
        "rs" | "py" | "js" | "ts" | "jsx" | "tsx" | "go" | "c" | "cpp" | "h" | "hpp" | "java"
        | "kt" | "swift" | "rb" | "php" | "html" | "css" | "scss" | "json" | "toml" | "yaml"
        | "yml" | "xml" | "sh" | "bash" | "zsh" | "lock" => FileCategory::Developer,

        // Virtualization & Container Images
        "iso" | "vmdk" | "qcow2" | "vdi" | "pvm" | "utm" | "vagrant" => {
            FileCategory::Virtualization
        }

        // Camera RAW & ProRes
        "raw" | "arw" | "cr2" | "cr3" | "nef" | "dng" | "braw" | "r3d" | "raf" | "orf" => {
            FileCategory::MediaRaw
        }

        // Creative 3D & Design
        "blend" | "fbx" | "obj" | "stl" | "c4d" | "3ds" | "dae" | "psd" | "ai" | "sketch"
        | "fig" | "prproj" | "aep" | "indd" => FileCategory::Creative3D,

        // Databases & System Logs
        "sqlite" | "sqlite3" | "db" | "realm" | "log" | "ips" | "crash" | "diag" | "trace" => {
            FileCategory::DatabaseLog
        }

        // Applications
        "app" | "pkg" | "ipa" => FileCategory::Application,

        // Documents
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "pages" | "numbers" | "key"
        | "txt" | "rtf" | "md" | "csv" => FileCategory::Document,

        // Images
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "tiff" | "tif" | "heic" | "heif" | "webp"
        | "svg" | "ico" => FileCategory::Image,

        // Video
        "mp4" | "mov" | "avi" | "mkv" | "m4v" | "wmv" | "flv" | "webm" | "mpg" | "mpeg" => {
            FileCategory::Video
        }

        // Audio
        "mp3" | "aac" | "m4a" | "flac" | "wav" | "ogg" | "aiff" | "wma" | "opus" | "logicx"
        | "aup3" => FileCategory::Audio,

        // Archives
        "zip" | "tar" | "gz" | "bz2" | "xz" | "7z" | "rar" | "tgz" | "tbz" | "dmg" => {
            FileCategory::Archive
        }

        _ => {
            if path_str.contains("/System/") || path_str.contains("/usr/") {
                FileCategory::SystemCache
            } else {
                FileCategory::Other
            }
        }
    }
}

fn unix_ts(time: Option<SystemTime>) -> Option<i64> {
    time.and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
}

/// Fast recursive directory size using jwalk parallel walker
pub fn dir_size_fast(dir: &Path) -> (u64, usize) {
    let cancel = cancel_flag();
    let mut total_size = 0u64;
    let mut count = 0usize;

    for entry in WalkDir::new(dir)
        .skip_hidden(false)
        .follow_links(false)
        .process_read_dir(|_, _, _, children| {
            children.retain(|e| e.is_ok());
        })
    {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if let Ok(entry) = entry {
            if entry.file_type().is_file() {
                if let Ok(meta) = entry.metadata() {
                    #[cfg(any(target_os = "macos", target_os = "linux"))]
                    let file_size = (meta.blocks() * 512).min(meta.len());
                    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
                    let file_size = meta.len();

                    total_size += file_size;
                    count += 1;
                }
            }
        }
    }

    (total_size, count)
}

use std::collections::HashMap;

struct IntermediateNode {
    name: String,
    path: String,
    size: u64,
    kind: FileKind,
    file_type: FileCategory,
    child_count: usize,
    last_modified: Option<i64>,
    last_accessed: Option<i64>,
    is_symlink: bool,
    children: Option<HashMap<String, IntermediateNode>>,
}

const MAX_DIRECT_CHILDREN: usize = 120;
const KEEP_TOP_CHILDREN: usize = 100;

/// Cap maximum direct serialized children per directory to prevent gigantic JSON payloads
/// and UI main-thread blocking, aggregating the tail into a synthetic `__smaller_items__` node.
fn prune_children_if_needed(dir_path: &str, mut children: Vec<FileNode>) -> Vec<FileNode> {
    children.sort_by_key(|b| std::cmp::Reverse(b.size));
    if children.len() > MAX_DIRECT_CHILDREN {
        let mut top = children;
        let remainder = top.split_off(KEEP_TOP_CHILDREN);
        let remainder_size: u64 = remainder.iter().map(|c| c.size).sum::<u64>();
        let remainder_count: usize =
            remainder.iter().map(|c| c.child_count).sum::<usize>() + remainder.len();

        top.push(FileNode {
            name: format!("... and {} smaller items", remainder.len()),
            path: format!("{}/__smaller_items__", dir_path.trim_end_matches('/')),
            size: remainder_size,
            kind: FileKind::File,
            file_type: FileCategory::Other,
            children: None,
            child_count: remainder_count,
            last_modified: None,
            last_accessed: None,
            is_symlink: false,
        });
        top
    } else {
        children
    }
}

fn convert_intermediate(node: IntermediateNode) -> FileNode {
    if let Some(map) = node.children {
        let children: Vec<FileNode> = map.into_values().map(convert_intermediate).collect();
        let total_size: u64 = children.iter().map(|c| c.size).sum();
        let direct_count = children.len();
        let recursive_count: usize = children.iter().map(|c| c.child_count).sum();

        let pruned_children = prune_children_if_needed(&node.path, children);

        FileNode {
            name: node.name,
            path: node.path,
            size: total_size,
            kind: node.kind,
            file_type: node.file_type,
            children: Some(pruned_children),
            child_count: recursive_count + direct_count,
            last_modified: node.last_modified,
            last_accessed: node.last_accessed,
            is_symlink: node.is_symlink,
        }
    } else {
        FileNode {
            name: node.name,
            path: node.path,
            size: node.size,
            kind: node.kind,
            file_type: node.file_type,
            children: None,
            child_count: node.child_count,
            last_modified: node.last_modified,
            last_accessed: node.last_accessed,
            is_symlink: node.is_symlink,
        }
    }
}

/// Single-pass parallel scan returning a complete tree up to max_depth, streaming atomic progress
pub fn scan_full<F>(
    root: &Path,
    _depth: usize,
    max_depth: usize,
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
    let root_name = if root == Path::new("/") {
        if cfg!(target_os = "macos") {
            "Macintosh HD".to_string()
        } else {
            "System Root".to_string()
        }
    } else {
        root.file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| root_path_str.clone())
    };

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    let root_dev = std::fs::metadata(root).ok().map(|m| m.dev());

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    let mut seen_inodes: std::collections::HashSet<(u64, u64)> = std::collections::HashSet::new();

    let mut root_node = IntermediateNode {
        name: root_name,
        path: root_path_str.clone(),
        size: 0,
        kind: FileKind::Directory,
        file_type: FileCategory::Other,
        child_count: 0,
        last_modified: None,
        last_accessed: None,
        is_symlink: false,
        children: if max_depth > 0 {
            Some(HashMap::new())
        } else {
            None
        },
    };

    let walker = WalkDir::new(root)
        .parallelism(jwalk::Parallelism::RayonExistingPool {
            pool: SCAN_POOL.clone(),
            busy_timeout: Some(std::time::Duration::from_secs(5)),
        })
        .follow_links(false)
        .skip_hidden(false)
        .process_read_dir(move |_depth, dir_path, _state, children| {
            if scan_id > 0 && ACTIVE_SCAN_ID.load(Ordering::Relaxed) > scan_id {
                children.clear();
                return;
            }
            children.retain(|res| {
                if let Ok(entry) = res {
                    let file_name = entry.file_name();
                    let name = file_name.to_string_lossy();
                    let parent: &Path = dir_path;

                    // 1. Never traverse into "Volumes" directory anywhere in the tree.
                    // This prevents recursing into mounted DMGs, external cards, or circular root symlinks.
                    if name == "Volumes" {
                        return false;
                    }

                    // 2. Never traverse into system virtual or autofs mounts
                    if parent == Path::new("/")
                        && (name == "dev"
                            || name == "net"
                            || name == "home"
                            || name == "cores"
                            || name == ".vol")
                    {
                        return false;
                    }

                    // 3. Exclude /System/Volumes completely.
                    // On modern macOS APFS, all user data, applications, and libraries are already exposed
                    // through firmlinks at /Users, /Applications, /Library, /private.
                    // Scanning /System/Volumes/Data causes double-counting of every file and recursing into /System/Volumes/Data/Volumes!
                    if parent == Path::new("/System") && name == "Volumes" {
                        return false;
                    }
                    if parent.starts_with("/System/Volumes") {
                        return false;
                    }

                    // 4. Exclude metadata and snapshot directories
                    if name == ".Spotlight-V100"
                        || name == ".fseventsd"
                        || name == ".DocumentRevisions-V100"
                        || name == ".TemporaryItems"
                        || name == ".Trashes"
                        || name == ".timemachine"
                        || name == "MobileBackups"
                        || name == ".MobileBackups"
                    {
                        return false;
                    }

                    // 5. Exclude cloud-only dataless stubs that report remote sizes without local disk allocation
                    if name == "Mobile Documents" || name == "CloudStorage" {
                        return false;
                    }

                    true
                } else {
                    false
                }
            });
        });

    let mut files_scanned: u64 = 0;
    let mut dirs_scanned: u64 = 0;
    let mut bytes_scanned: u64 = 0;
    let mut last_emit = std::time::Instant::now();

    for entry_res in walker {
        if scan_id > 0 && ACTIVE_SCAN_ID.load(Ordering::Relaxed) > scan_id {
            return Err(anyhow::anyhow!("Scan cancelled"));
        }

        let entry = match entry_res {
            Ok(e) => e,
            Err(_) => continue,
        };

        let entry_path = entry.path();
        if entry_path == root {
            continue;
        }

        let rel = match entry_path.strip_prefix(root) {
            Ok(r) => r,
            Err(_) => continue,
        };

        let components: Vec<String> = rel
            .components()
            .filter_map(|c| c.as_os_str().to_str().map(|s| s.to_string()))
            .collect();

        if components.is_empty() {
            continue;
        }

        let depth = components.len();
        let is_dir = entry.file_type().is_dir();
        let is_symlink = entry.file_type().is_symlink();

        let meta = entry.metadata().ok();

        // Check filesystem device boundary: do not cross onto external disks or mounted DMGs
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        if let Some(rdev) = root_dev {
            if let Some(m) = meta.as_ref() {
                // Same-filesystem check (allows firmlinks which share rdev, skips external mounts)
                if m.dev() != rdev && !is_symlink {
                    continue;
                }
            }
        }

        // Calculate accurate physical disk storage consumed:
        let size = if is_dir || is_symlink {
            0
        } else if let Some(m) = meta.as_ref() {
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            {
                // Hard link deduplication: if nlink > 1 and already counted, size = 0
                let nlink = m.nlink();
                if nlink > 1 && !seen_inodes.insert((m.dev(), m.ino())) {
                    0
                } else {
                    // Physical allocated bytes (blocks * 512) clamped by logical length:
                    // Resolves sparse files (e.g. 64TB Docker / VM images reporting huge sizes)
                    let logical = m.len();
                    let physical = m.blocks() * 512;
                    physical.min(logical)
                }
            }
            #[cfg(not(any(target_os = "macos", target_os = "linux")))]
            {
                m.len()
            }
        } else {
            0
        };

        if is_dir {
            dirs_scanned += 1;
        } else {
            files_scanned += 1;
            bytes_scanned += size;
        }

        // Throttle progress events to ~7 fps (150ms) to prevent saturating the WebKit IPC bridge and freezing the UI
        if last_emit.elapsed() >= std::time::Duration::from_millis(150) {
            last_emit = std::time::Instant::now();
            progress_cb(ScanProgress {
                scan_id,
                root_path: root_path_str.clone(),
                files_scanned,
                dirs_scanned,
                bytes_scanned,
                current_path: entry_path.to_string_lossy().to_string(),
                is_complete: false,
            });
        }

        if depth > max_depth {
            // Aggregate size & count into the ancestor at max_depth
            let mut curr = &mut root_node;
            for (i, comp) in components[0..max_depth].iter().enumerate() {
                if curr.children.is_none() {
                    curr.children = Some(HashMap::new());
                }
                let children = curr.children.as_mut().unwrap();
                let intermediate = children.entry(comp.clone()).or_insert_with(|| {
                    let path_buf = if root == Path::new("/") {
                        format!("/{}", components[0..=i].join("/"))
                    } else {
                        format!(
                            "{}/{}",
                            root.to_string_lossy().trim_end_matches('/'),
                            components[0..=i].join("/")
                        )
                    };
                    IntermediateNode {
                        name: comp.clone(),
                        path: path_buf,
                        size: 0,
                        kind: FileKind::Directory,
                        file_type: FileCategory::Other,
                        child_count: 0,
                        last_modified: None,
                        last_accessed: None,
                        is_symlink: false,
                        children: if i + 1 < max_depth {
                            Some(HashMap::new())
                        } else {
                            None
                        },
                    }
                });
                curr = intermediate;
            }
            curr.size += size;
            if !is_dir {
                curr.child_count += 1;
            }
        } else {
            // Depth <= max_depth: traverse down and insert the node
            let mut curr = &mut root_node;
            let target_idx = depth - 1;

            for (i, comp) in components.iter().enumerate() {
                if i == target_idx {
                    if curr.children.is_none() {
                        curr.children = Some(HashMap::new());
                    }
                    let children = curr.children.as_mut().unwrap();
                    let entry_node = children.entry(comp.clone()).or_insert_with(|| {
                        let path_buf = if root == Path::new("/") {
                            format!("/{}", components[0..=i].join("/"))
                        } else {
                            format!(
                                "{}/{}",
                                root.to_string_lossy().trim_end_matches('/'),
                                components[0..=i].join("/")
                            )
                        };
                        let category = if is_dir {
                            FileCategory::Other
                        } else {
                            categorize_file(&entry_path)
                        };
                        let kind = if is_dir {
                            FileKind::Directory
                        } else if is_symlink {
                            FileKind::Symlink
                        } else {
                            FileKind::File
                        };

                        IntermediateNode {
                            name: comp.clone(),
                            path: path_buf,
                            size,
                            kind,
                            file_type: category,
                            child_count: if is_dir { 0 } else { 1 },
                            last_modified: meta.as_ref().and_then(|m| unix_ts(m.modified().ok())),
                            last_accessed: meta.as_ref().and_then(|m| unix_ts(m.accessed().ok())),
                            is_symlink,
                            children: if is_dir && depth < max_depth {
                                Some(HashMap::new())
                            } else {
                                None
                            },
                        }
                    });

                    if !is_dir {
                        entry_node.size = size;
                        entry_node.kind = if is_symlink {
                            FileKind::Symlink
                        } else {
                            FileKind::File
                        };
                        entry_node.file_type = categorize_file(&entry_path);
                        entry_node.last_modified =
                            meta.as_ref().and_then(|m| unix_ts(m.modified().ok()));
                        entry_node.last_accessed =
                            meta.as_ref().and_then(|m| unix_ts(m.accessed().ok()));
                    }
                } else {
                    if curr.children.is_none() {
                        curr.children = Some(HashMap::new());
                    }
                    let children = curr.children.as_mut().unwrap();
                    let intermediate = children.entry(comp.clone()).or_insert_with(|| {
                        let path_buf = if root == Path::new("/") {
                            format!("/{}", components[0..=i].join("/"))
                        } else {
                            format!(
                                "{}/{}",
                                root.to_string_lossy().trim_end_matches('/'),
                                components[0..=i].join("/")
                            )
                        };
                        IntermediateNode {
                            name: comp.clone(),
                            path: path_buf,
                            size: 0,
                            kind: FileKind::Directory,
                            file_type: FileCategory::Other,
                            child_count: 0,
                            last_modified: None,
                            last_accessed: None,
                            is_symlink: false,
                            children: Some(HashMap::new()),
                        }
                    });
                    curr = intermediate;
                }
            }
        }
    }

    if scan_id > 0 && ACTIVE_SCAN_ID.load(Ordering::Relaxed) > scan_id {
        return Err(anyhow::anyhow!("Scan cancelled"));
    }

    let final_node = convert_intermediate(root_node);

    progress_cb(ScanProgress {
        scan_id,
        root_path: root_path_str,
        files_scanned,
        dirs_scanned,
        bytes_scanned,
        current_path: root.to_string_lossy().to_string(),
        is_complete: true,
    });

    Ok(final_node)
}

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
        scan_timestamp: chrono::Utc::now().timestamp(),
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

/// Recursively refreshes a directory node using cached subtree where mtime <= scan_ts
fn delta_refresh_dir_node<F>(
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
        last_modified: Some(chrono::Utc::now().timestamp()),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_single_pass_scanner() {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let progress_events = std::sync::Mutex::new(Vec::new());
        let result = scan_full(manifest_dir, 0, 3, 0, &|p: ScanProgress| {
            progress_events.lock().unwrap().push(p);
        });

        assert!(result.is_ok(), "Scan should succeed");
        let root_node = result.unwrap();
        assert!(root_node.size > 0, "Root node should have non-zero size");
        assert!(
            root_node.children.is_some(),
            "Root node should have children"
        );
        let events = progress_events.lock().unwrap();
        assert!(!events.is_empty(), "Should have received progress events");
        assert!(
            events.last().unwrap().is_complete,
            "Final event should be complete"
        );
    }

    #[test]
    fn test_scan_workspace() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let start = std::time::Instant::now();
        let result = scan_full(root, 0, 5, 0, &|_| {});
        let duration = start.elapsed();

        assert!(result.is_ok(), "Scan should succeed");
        let root_node = result.unwrap();
        println!(
            "Scanned workspace in {:?}: {} files, {} bytes",
            duration, root_node.child_count, root_node.size
        );
        assert!(root_node.size > 0);
    }

    #[test]
    fn test_scan_cancellation() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let scan_id = next_scan_id();
        // Cancel the scan immediately
        cancel_all_scans();
        let result = scan_full(root, 0, 5, scan_id, &|_| {});
        assert!(result.is_err(), "Scan should be cancelled");
    }

    #[test]
    fn test_persistent_scan_cache_and_quick_delta_check() {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let temp_dir = std::env::temp_dir().join("flashpulse_test_cache");
        std::fs::create_dir_all(&temp_dir).unwrap();

        // 1. Initial scan
        let root_node = scan_full(manifest_dir, 0, 3, 0, &|_| {}).unwrap();
        let mount_point = manifest_dir.to_string_lossy().to_string();

        // 2. Save to cache
        let save_res = save_scan_to_cache(&temp_dir, &mount_point, &root_node);
        assert!(save_res.is_ok(), "Saving scan to cache should succeed");

        // 3. Load from cache
        let loaded = load_scan_from_cache(&temp_dir, &mount_point);
        assert!(loaded.is_some(), "Cache should be loadable from disk");
        let cached = loaded.unwrap();
        assert_eq!(cached.mount_point, mount_point);
        assert_eq!(cached.total_bytes, root_node.size);
        assert_eq!(cached.file_count, root_node.child_count);

        // 4. Quick delta check
        let delta_res = quick_delta_check(manifest_dir, cached, 0, &|_| {});
        assert!(delta_res.is_ok(), "Quick delta check should succeed");
        let delta_node = delta_res.unwrap();
        assert_eq!(delta_node.name, root_node.name);
        assert!(delta_node.size > 0);

        // 5. Test pure Rust category query and summary
        let dev_files = query_category_files(
            &temp_dir,
            &mount_point,
            FileCategory::Developer,
            None,
            Some("size"),
            None,
            100,
        );
        assert!(!dev_files.is_empty(), "Should find Developer files in repo");
        assert_eq!(dev_files[0].file_type, FileCategory::Developer);

        let summary = query_category_summary(&temp_dir, &mount_point);
        assert!(
            !summary.is_empty(),
            "Should compute non-empty category summary"
        );
        assert!(summary
            .iter()
            .any(|s| s.category == FileCategory::Developer));
        assert_eq!(
            summary.iter().map(|s| s.total_bytes).sum::<u64>(),
            root_node.size,
            "Category summary total_bytes must equal root_node.size (no double counting)"
        );

        // Cleanup
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_query_category_summary_no_directory_double_counting() {
        let temp_root = tempfile::tempdir().unwrap();
        let scan_root = temp_root.path().join("scan_root");
        let deep = scan_root.join("a/b/c/d");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(scan_root.join("top.rs"), vec![b'x'; 1024]).unwrap();
        std::fs::write(deep.join("deep.mp4"), vec![b'y'; 4096]).unwrap();

        let root_node = scan_full(&scan_root, 0, 5, 0, &|_| {}).unwrap();
        let mount_point = scan_root.to_string_lossy().to_string();
        let cache_dir = temp_root.path().join("cache");
        save_scan_to_cache(&cache_dir, &mount_point, &root_node).unwrap();

        let summaries = query_category_summary(&cache_dir, &mount_point);
        let summed: u64 = summaries.iter().map(|s| s.total_bytes).sum();
        assert_eq!(summed, root_node.size);
    }

    #[test]
    fn test_delta_refresh_prunes_direct_children_and_respects_max_depth() {
        let temp_root = tempfile::tempdir().unwrap();
        let scan_dir = temp_root.path().join("many_files");
        let nested = scan_dir.join("lvl1/lvl2/lvl3");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join("leaf.txt"), vec![b'z'; 512]).unwrap();

        // Create 130 direct files (> MAX_DIRECT_CHILDREN = 120)
        for i in 0..130 {
            std::fs::write(scan_dir.join(format!("file_{:03}.txt", i)), vec![b'a'; 16]).unwrap();
        }

        let cached_empty = FileNode {
            name: "many_files".to_string(),
            path: scan_dir.to_string_lossy().to_string(),
            size: 0,
            kind: FileKind::Directory,
            file_type: FileCategory::Other,
            children: Some(Vec::new()),
            child_count: 0,
            last_modified: Some(0),
            last_accessed: None,
            is_symlink: false,
        };

        // scan_ts = 0 forces delta_refresh_dir_node to refresh
        let refreshed = delta_refresh_dir_node(&scan_dir, Some(cached_empty), 0, 0, 2, 0, &|_| {});
        let children = refreshed.children.as_ref().expect("root has children");
        assert_eq!(
            children.len(),
            KEEP_TOP_CHILDREN + 1,
            "delta_refresh_dir_node must prune > MAX_DIRECT_CHILDREN into KEEP_TOP_CHILDREN + 1"
        );
        assert!(
            children
                .iter()
                .any(|c| c.path.ends_with("__smaller_items__")),
            "Must include synthetic __smaller_items__ node"
        );

        // Verify max_depth = 2 stops expanding children at depth 2 (lvl1 is depth 1, lvl2 is depth 2)
        let lvl1 = children.iter().find(|c| c.name == "lvl1").expect("lvl1");
        let lvl2 = lvl1
            .children
            .as_ref()
            .and_then(|v| v.iter().find(|c| c.name == "lvl2"))
            .expect("lvl2");
        assert!(
            lvl2.children.is_none(),
            "Node at max_depth (2) must not expand children"
        );
    }
}
