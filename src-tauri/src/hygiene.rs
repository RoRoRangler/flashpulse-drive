// Hygiene module — duplicate finder, cache scanner, large file finder

use std::collections::HashMap;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
#[cfg(target_os = "macos")]
use std::process::Command;

use jwalk::WalkDir;
use rayon::prelude::*;
use sha2::{Digest, Sha256};
use xxhash_rust::xxh3::xxh3_64;

use crate::scanner::categorize_file;
use crate::types::{CacheEntry, DuplicateGroup, LargeFile};

const LARGE_FILE_DEFAULT_BYTES: u64 = 100 * 1024 * 1024; // 100 MB
const CHUNK_SIZE: usize = 64 * 1024; // 64 KB chunks for hashing

// ─── Large File Finder ──────────────────────────────────────────────────────

pub fn find_large_files(
    root: &Path,
    min_size_bytes: u64,
    max_results: usize,
) -> anyhow::Result<Vec<LargeFile>> {
    let threshold = if min_size_bytes == 0 {
        LARGE_FILE_DEFAULT_BYTES
    } else {
        min_size_bytes
    };

    let walker = WalkDir::new(root).skip_hidden(false).process_read_dir(
        move |_depth, dir_path, _state, children| {
            children.retain(|res| {
                if let Ok(entry) = res {
                    let file_name = entry.file_name();
                    let name = file_name.to_string_lossy();
                    let parent: &Path = dir_path;

                    if name == "Volumes" {
                        return false;
                    }
                    if parent == Path::new("/")
                        && (name == "dev"
                            || name == "net"
                            || name == "home"
                            || name == "cores"
                            || name == ".vol")
                    {
                        return false;
                    }
                    if parent == Path::new("/System") && name == "Volumes" {
                        return false;
                    }
                    if parent.starts_with("/System/Volumes") {
                        return false;
                    }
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
                    if name == "Mobile Documents" || name == "CloudStorage" {
                        return false;
                    }
                    // TCC safe skip when scanning host root to avoid system permission popups
                    if parent.starts_with("/Users")
                        && (name == "Desktop"
                            || name == "Documents"
                            || name == "Downloads"
                            || name == "Pictures"
                            || name == "Music"
                            || name == "Movies")
                    {
                        return false;
                    }
                    true
                } else {
                    false
                }
            });
        },
    );

    let files: Vec<LargeFile> = walker
        .into_iter()
        .par_bridge()
        .filter_map(|entry| {
            let entry = entry.ok()?;
            if !entry.file_type().is_file() {
                return None;
            }
            let meta = entry.metadata().ok()?;
            let size = meta.len();
            if size < threshold {
                return None;
            }

            let path = entry.path();
            let category = categorize_file(&path);

            // Skip symlinks
            if meta.is_symlink() {
                return None;
            }

            Some(LargeFile {
                path: path.to_string_lossy().to_string(),
                size,
                category,
                last_accessed: meta
                    .accessed()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs() as i64),
                last_modified: meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs() as i64),
            })
        })
        .collect();

    let mut sorted = files;
    sorted.sort_by_key(|b| std::cmp::Reverse(b.size));
    sorted.truncate(max_results);
    Ok(sorted)
}

// ─── Duplicate Finder ───────────────────────────────────────────────────────

/// Two-phase approach: fast xxHash first, SHA-256 confirmation for true duplicates
pub fn find_duplicates(root: &Path, min_size_bytes: u64) -> anyhow::Result<Vec<DuplicateGroup>> {
    let threshold = min_size_bytes.max(1024); // ignore tiny files

    // Phase 1: group by file size (free — no I/O)
    let mut size_groups: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    let walker = WalkDir::new(root).skip_hidden(false).process_read_dir(
        move |_depth, dir_path, _state, children| {
            children.retain(|res| {
                if let Ok(entry) = res {
                    let file_name = entry.file_name();
                    let name = file_name.to_string_lossy();
                    let parent: &Path = dir_path;

                    if name == "Volumes" {
                        return false;
                    }
                    if parent == Path::new("/")
                        && (name == "dev"
                            || name == "net"
                            || name == "home"
                            || name == "cores"
                            || name == ".vol")
                    {
                        return false;
                    }
                    if parent == Path::new("/System") && name == "Volumes" {
                        return false;
                    }
                    if parent.starts_with("/System/Volumes") {
                        return false;
                    }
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
                    if name == "Mobile Documents" || name == "CloudStorage" {
                        return false;
                    }
                    if parent.starts_with("/Users")
                        && (name == "Desktop"
                            || name == "Documents"
                            || name == "Downloads"
                            || name == "Pictures"
                            || name == "Music"
                            || name == "Movies")
                    {
                        return false;
                    }
                    true
                } else {
                    false
                }
            });
        },
    );

    for e in walker.into_iter().flatten() {
        if e.file_type().is_file() {
            if let Ok(meta) = e.metadata() {
                let size = meta.len();
                if size >= threshold {
                    size_groups
                        .entry(size)
                        .or_default()
                        .push(e.path().to_path_buf());
                }
            }
        }
    }

    // Only groups with 2+ files at same size are candidates
    let candidates: Vec<(u64, Vec<PathBuf>)> = size_groups
        .into_iter()
        .filter(|(_, paths)| paths.len() >= 2)
        .collect();

    // Phase 2: xxHash the first 64KB + last 64KB (fast de-dup)
    let mut hash_groups: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    for (_size, paths) in &candidates {
        for path in paths {
            if let Ok(hash) = quick_hash(path) {
                hash_groups.entry(hash).or_default().push(path.clone());
            }
        }
    }

    // Phase 3: SHA-256 full hash to confirm true duplicates
    let mut confirmed: HashMap<String, Vec<PathBuf>> = HashMap::new();
    for (_, paths) in hash_groups.iter().filter(|(_, p)| p.len() >= 2) {
        for path in paths {
            if let Ok(hash) = sha256_hash(path) {
                confirmed.entry(hash).or_default().push(path.clone());
            }
        }
    }

    let groups: Vec<DuplicateGroup> = confirmed
        .into_iter()
        .filter(|(_, paths)| paths.len() >= 2)
        .filter_map(|(hash, paths)| {
            let size = paths
                .first()
                .and_then(|p| std::fs::metadata(p).ok())
                .map(|m| m.len())?;
            let wasted = size * (paths.len() as u64 - 1);
            let file_strs: Vec<String> = paths
                .iter()
                .map(|p| p.to_string_lossy().to_string())
                .collect();
            Some(DuplicateGroup {
                size,
                hash,
                files: file_strs,
                wasted_space: wasted,
            })
        })
        .collect();

    let mut sorted = groups;
    sorted.sort_by_key(|b| std::cmp::Reverse(b.wasted_space));
    Ok(sorted)
}

/// Quick partial hash: first + last 64KB of file using xxHash
fn quick_hash(path: &Path) -> anyhow::Result<u64> {
    let mut file = std::fs::File::open(path)?;
    let meta = file.metadata()?;
    let size = meta.len() as usize;

    let mut buf = vec![0u8; (CHUNK_SIZE * 2).min(size)];
    use std::io::{Read, Seek, SeekFrom};

    if size <= CHUNK_SIZE * 2 {
        file.read_exact(&mut buf[..size])?;
    } else {
        file.read_exact(&mut buf[..CHUNK_SIZE])?;
        file.seek(SeekFrom::End(-(CHUNK_SIZE as i64)))?;
        file.read_exact(&mut buf[CHUNK_SIZE..])?;
    }

    Ok(xxh3_64(&buf))
}

/// Full SHA-256 hash of entire file
fn sha256_hash(path: &Path) -> anyhow::Result<String> {
    let file = std::fs::File::open(path)?;
    let mut reader = BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; CHUNK_SIZE];

    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }

    Ok(hex::encode(hasher.finalize()))
}

// ─── Cache Scanner ──────────────────────────────────────────────────────────

/// Known safe app cache paths relative to ~/Library/Caches
const SAFE_CACHE_PATTERNS: &[&str] = &[
    "com.apple.dt.Xcode",
    "com.spotify.client",
    "com.google.chrome",
    "com.microsoft.teams",
    "io.cursor",
    "com.figma.desktop",
    "com.slack.slack",
    "com.discord",
    "com.adobe",
    "JetBrains",
    "CocoaPods",
    "Homebrew",
    "pip",
    "yarn",
    "npm",
    "com.apple.Safari",
    "com.apple.mail",
    "com.apple.music",
];

pub fn scan_caches(home_dir: &Path) -> anyhow::Result<Vec<CacheEntry>> {
    let caches_dir = home_dir.join("Library/Caches");
    if !caches_dir.exists() {
        return Ok(vec![]);
    }

    let entries: Vec<CacheEntry> = std::fs::read_dir(&caches_dir)?
        .filter_map(|e| e.ok())
        .par_bridge()
        .filter_map(|entry| {
            let path = entry.path();
            if !path.is_dir() {
                return None;
            }

            let name = entry.file_name().to_string_lossy().to_string();
            let size = dir_size(&path);
            if size < 1024 * 1024 {
                return None;
            } // skip < 1MB

            let is_safe = SAFE_CACHE_PATTERNS.iter().any(|pat| name.contains(pat));

            // Extract human-readable app name from bundle ID
            let app_name = if name.contains('.') {
                name.split('.').next_back().unwrap_or(&name).to_string()
            } else {
                name.clone()
            };

            Some(CacheEntry {
                app_name: capitalize(&app_name),
                path: path.to_string_lossy().to_string(),
                size,
                is_safe_to_delete: is_safe,
            })
        })
        .collect();

    let mut sorted = entries;
    sorted.sort_by_key(|b| std::cmp::Reverse(b.size));
    Ok(sorted)
}

fn dir_size(path: &Path) -> u64 {
    WalkDir::new(path)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum()
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        None => String::new(),
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
    }
}

// ─── Time Machine Snapshots ─────────────────────────────────────────────────

use crate::types::SnapshotInfo;

fn validate_tm_snapshot_name(name: &str) -> anyhow::Result<&str> {
    flashpulse_core::validation::validate_tm_snapshot_name(name).map_err(|e| anyhow::anyhow!(e))
}

pub fn list_time_machine_snapshots() -> anyhow::Result<Vec<SnapshotInfo>> {
    #[cfg(target_os = "macos")]
    {
        let output = Command::new("tmutil")
            .args(["listlocalsnapshots", "/"])
            .output()?;

        let text = String::from_utf8_lossy(&output.stdout);
        let snapshots: Vec<SnapshotInfo> = text
            .lines()
            .filter(|l| l.contains("com.apple.TimeMachine"))
            .map(|line| {
                let name = line.trim().to_string();
                // Extract date from name like: com.apple.TimeMachine.2024-11-15-143000
                let date = name.split('.').next_back().unwrap_or("unknown").to_string();
                SnapshotInfo {
                    name: name.clone(),
                    date,
                    size_bytes: None, // tmutil doesn't easily provide this
                }
            })
            .collect();

        Ok(snapshots)
    }

    #[cfg(not(target_os = "macos"))]
    {
        Ok(vec![])
    }
}

pub fn delete_time_machine_snapshot(name: &str) -> anyhow::Result<()> {
    let validated = validate_tm_snapshot_name(name)?;
    #[cfg(target_os = "macos")]
    {
        let output = Command::new("tmutil")
            .args(["deletelocalsnapshots", validated])
            .output()?;

        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow::anyhow!("Failed to delete snapshot: {}", err));
        }
        Ok(())
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = validated;
        Err(anyhow::anyhow!(
            "Time Machine snapshots are only available on macOS"
        ))
    }
}

// ─── Old Downloads ──────────────────────────────────────────────────────────

pub fn find_old_downloads(home_dir: &Path, older_than_days: u64) -> anyhow::Result<Vec<LargeFile>> {
    let downloads_dir = home_dir.join("Downloads");
    if !downloads_dir.exists() {
        return Ok(vec![]);
    }

    let cutoff_secs = older_than_days.saturating_mul(24 * 3600);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let mut files: Vec<LargeFile> = WalkDir::new(&downloads_dir)
        .skip_hidden(true)
        .max_depth(2)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|entry| {
            let meta = entry.metadata().ok()?;
            let accessed = meta
                .accessed()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())?;

            if now.saturating_sub(accessed) < cutoff_secs {
                return None;
            }

            let path = entry.path();
            Some(LargeFile {
                path: path.to_string_lossy().to_string(),
                size: meta.len(),
                category: categorize_file(&path),
                last_accessed: Some(accessed as i64),
                last_modified: meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs() as i64),
            })
        })
        .collect();

    files.sort_by_key(|b| std::cmp::Reverse(b.size));
    Ok(files)
}

// ─── Storage Insights & Dependency Intelligence ────────────────────────────

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct StorageInsight {
    pub id: String,
    pub title: String,
    pub category: String,
    pub path: String,
    pub size_bytes: u64,
    pub description: String,
    pub dependency_info: String,
    pub safety_level: String, // "safe", "caution", "review"
    pub exists: bool,
}

pub fn get_storage_insights(
    home_dir: &Path,
    target_mount: Option<&str>,
) -> anyhow::Result<Vec<StorageInsight>> {
    let mut check_targets = Vec::new();

    // Check if target mount is an external volume (starts with /Volumes/ or is not "/")
    if let Some(mount) = target_mount {
        if mount != "/" {
            let m_path = Path::new(mount);
            if m_path.exists() {
                check_targets.push((
                    "volume_spotlight",
                    "Spotlight Volume Search Index",
                    "System Cache",
                    m_path.join(".Spotlight-V100"),
                    "Metadata index built by macOS Spotlight for searching external volumes.",
                    "Safe to purge. Spotlight will re-index when search is requested, freeing external flash capacity.",
                    "safe",
                ));
                check_targets.push((
                    "volume_fsevents",
                    "File System Events Journal",
                    "System Logs",
                    m_path.join(".fseventsd"),
                    "Change journal tracking file modification history across macOS boots.",
                    "Used by macOS backup daemons. Safe to clear on removable camera/media cards.",
                    "caution",
                ));
                check_targets.push((
                    "volume_trashes",
                    "Volume Trash Bin (.Trashes)",
                    "User Files",
                    m_path.join(".Trashes"),
                    "Deleted items from previous macOS user sessions retained on this removable drive.",
                    "Files in this folder still consume physical drive capacity. Review or permanently empty.",
                    "review",
                ));
                check_targets.push((
                    "volume_revisions",
                    "Document Auto-Save Database (.DocumentRevisions)",
                    "System Cache",
                    m_path.join(".DocumentRevisions-V100"),
                    "Version history and auto-save snapshots for documents edited on this volume.",
                    "Contains previous versions of documents. Review before clearing.",
                    "caution",
                ));
                check_targets.push((
                    "volume_lostdir",
                    "Recovered File Fragments (LOST.DIR)",
                    "Recovered Files",
                    m_path.join("LOST.DIR"),
                    "Orphaned file clusters created by camera or Android file system checks.",
                    "Safe to delete if all important media has already been copied.",
                    "safe",
                ));
            }
        }
    }

    // Default home directory / system insights (always included or primary on root)
    if check_targets.is_empty() || target_mount.map(|m| m == "/").unwrap_or(true) {
        check_targets.extend(vec![
            (
                "xcode_derived_data",
                "Xcode DerivedData Build Cache",
                "Developer",
                home_dir.join("Library/Developer/Xcode/DerivedData"),
                "Intermediate build artifacts, compiler index caches, and module symbols.",
                "Xcode generates this on every project compile. 100% safe to clear — Xcode automatically rebuilds cleanly on next run.",
                "safe",
            ),
            (
                "xcode_simulators",
                "iOS Simulator Caches & Devices",
                "Developer",
                home_dir.join("Library/Developer/CoreSimulator/Devices"),
                "Simulated iPhone & iPad disk images and installed test app containers.",
                "Contains installed sandbox apps inside simulators. Can be pruned or reset via Xcode or 'xcrun simctl erase all'.",
                "caution",
            ),
            (
                "homebrew_cache",
                "Homebrew Bottle Downloads Cache",
                "Package Managers",
                home_dir.join("Library/Caches/Homebrew"),
                "Downloaded tarballs and source archives from previous 'brew install' runs.",
                "Installed packages do not depend on this cache. 100% safe to clear (identical to 'brew cleanup').",
                "safe",
            ),
            (
                "npm_cache",
                "Node / NPM Global Cache",
                "Package Managers",
                home_dir.join(".npm"),
                "Cached tarballs of npm packages downloaded across projects.",
                "Safe to purge. Any missing packages will simply be fetched from npmjs.org on next 'npm install'.",
                "safe",
            ),
            (
                "cargo_cache",
                "Rust / Cargo Registry Cache",
                "Package Managers",
                home_dir.join(".cargo/registry/cache"),
                "Downloaded crate .crate tarballs from crates.io.",
                "Safe to delete. Cargo automatically re-downloads any needed crates from crates.io on next build.",
                "safe",
            ),
            (
                "ios_backups",
                "iOS / iPadOS Local Device Backups",
                "Backups",
                home_dir.join("Library/Application Support/MobileSync/Backup"),
                "Full device image backups of iPhones or iPads made via Finder or iTunes.",
                "Caution: Contains personal iOS device backups. Review if you already back up to iCloud before deleting.",
                "caution",
            ),
            (
                "diagnostic_reports",
                "macOS System Crash & Hang Logs",
                "System Logs",
                home_dir.join("Library/Logs/DiagnosticReports"),
                "Automatic system crash logs (.ips, .crash, .diag) saved by macOS when apps crash.",
                "100% safe to delete. Diagnostic reports are only used for debugging crashed applications.",
                "safe",
            ),
            (
                "docker_data",
                "Docker Virtual Disk & Containers",
                "Virtualization",
                home_dir.join("Library/Containers/com.docker.docker/Data/vms"),
                "Docker virtual machine disk image (qcow2 / raw) containing all containers and images.",
                "Deleting this resets Docker storage. Run 'docker system prune' or delete only if you don't need local images.",
                "caution",
            ),
            (
                "user_trash",
                "macOS Trash Bin",
                "User Files",
                home_dir.join(".Trash"),
                "Files you previously moved to Trash that have not been permanently erased.",
                "Review files before permanently emptying.",
                "review",
            ),
        ]);
    }

    let mut insights = Vec::new();
    for (id, title, cat, path, desc, dep, safety) in check_targets {
        if path.exists() {
            let (size_bytes, _) = crate::scanner::dir_size_fast(&path);
            insights.push(StorageInsight {
                id: id.to_string(),
                title: title.to_string(),
                category: cat.to_string(),
                path: path.to_string_lossy().to_string(),
                size_bytes,
                description: desc.to_string(),
                dependency_info: dep.to_string(),
                safety_level: safety.to_string(),
                exists: true,
            });
        }
    }

    insights.sort_by_key(|b| std::cmp::Reverse(b.size_bytes));
    Ok(insights)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_tm_snapshot_name() {
        assert!(validate_tm_snapshot_name("com.apple.TimeMachine.2024-11-15-143000").is_ok());
        assert!(validate_tm_snapshot_name("com.apple.TimeMachine.2024-11-15-143000.local").is_ok());
        assert!(validate_tm_snapshot_name("2024-11-15-143000").is_ok());
        assert!(validate_tm_snapshot_name("2024-11-15-143000.local").is_ok());

        // Rejections
        assert!(validate_tm_snapshot_name("").is_err());
        assert!(validate_tm_snapshot_name("-rf /").is_err());
        assert!(validate_tm_snapshot_name("com.apple.TimeMachine.2024-11-15-143000; id").is_err());
        assert!(validate_tm_snapshot_name("../../etc/passwd").is_err());
        assert!(validate_tm_snapshot_name("2024-11-15-143000\n").is_err());
    }
}
