// Scanner Tauri commands

use std::path::PathBuf;
use sysinfo::Disks;
use tauri::{AppHandle, Emitter, Manager};

use crate::scanner;
use crate::types::{
    CachedScan, CachedScanSummary, CategoryItem, CategorySummary, FileCategory, FileNode,
    ScanProgress, Volume,
};

/// List all mounted volumes asynchronously without blocking the Tauri main thread
#[tauri::command]
pub async fn get_volumes(app: AppHandle) -> Result<Vec<Volume>, String> {
    tokio::task::spawn_blocking(move || {
        if crate::security::get_runtime_capabilities().is_app_sandboxed {
            let path = app
                .path()
                .app_data_dir()
                .map_err(|e| e.to_string())?
                .join("Storage");
            return Ok(vec![sandbox_volume(path)?]);
        }
        Ok(mounted_volumes())
    })
    .await
    .map_err(|e| e.to_string())?
}

fn sandbox_volume(path: PathBuf) -> Result<Volume, String> {
    std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    let path = path.canonicalize().map_err(|e| e.to_string())?;
    let cpath =
        std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).map_err(|e| e.to_string())?;
    let mut stat = std::mem::MaybeUninit::uninit();
    // statvfs initializes the output only on success.
    if unsafe { libc::statvfs(cpath.as_ptr(), stat.as_mut_ptr()) } != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let stat = unsafe { stat.assume_init() };
    #[allow(clippy::unnecessary_cast)]
    let total_space = (stat.f_blocks as u64).saturating_mul(stat.f_frsize as u64);
    #[allow(clippy::unnecessary_cast)]
    let available_space = (stat.f_bavail as u64).saturating_mul(stat.f_frsize as u64);
    let mount_point = path.to_string_lossy().into_owned();
    crate::security::SANDBOX_VOLUME.get_or_init(|| path);
    Ok(Volume {
        name: "App Sandbox Storage".into(),
        mount_point,
        total_space,
        available_space,
        used_space: total_space.saturating_sub(available_space),
        kind: crate::types::VolumeKind::Internal,
        file_system: "Local".into(),
        is_removable: false,
        is_read_only: false,
        device_name: None,
        bus_protocol: None,
        media_name: None,
        allocation_block_size: None,
    })
}

fn mounted_volumes() -> Vec<Volume> {
    let disks = Disks::new_with_refreshed_list();
    disks
        .iter()
        .filter_map(|disk| {
            let mount = disk.mount_point().to_string_lossy().to_string();

            // Filter internal APFS sub-volume mounts, simulator mounts, and virtual dev mounts.
            // On macOS, "/" already presents the unified firmlinked view of the drive.
            if mount.starts_with("/System/Volumes")
                || mount == "/System/Volumes/Data"
                || mount.starts_with("/Library/Developer")
                || mount.starts_with("/private/var/run")
                || mount.contains("/Developer/CoreDevice")
                || mount == "/dev"
                || mount == "/net"
                || (cfg!(target_os = "macos") && mount == "/home")
                || (cfg!(target_os = "linux")
                    && (mount == "/boot"
                        || mount == "/boot/efi"
                        || mount.starts_with("/snap")
                        || mount.starts_with("/proc")
                        || mount.starts_with("/sys")
                        || mount.starts_with("/var/lib/docker")
                        || (mount == "/run"
                            || (mount.starts_with("/run/") && !mount.starts_with("/run/media")))))
            {
                return None;
            }

            // Strictly filter network & pseudo virtual file systems
            let fs_str = disk
                .file_system()
                .to_string_lossy()
                .to_string()
                .to_lowercase();
            if fs_str.contains("smbfs")
                || fs_str.contains("nfs")
                || fs_str.contains("afp")
                || fs_str.contains("cifs")
                || fs_str.contains("autofs")
                || fs_str.contains("webdav")
                || mount.starts_with("/Volumes/.timemachine")
                || (cfg!(target_os = "linux")
                    && matches!(
                        fs_str.as_str(),
                        "tmpfs"
                            | "devtmpfs"
                            | "squashfs"
                            | "overlay"
                            | "proc"
                            | "sysfs"
                            | "cgroup"
                            | "cgroup2"
                            | "tracefs"
                            | "fuse.portal"
                            | "efivarfs"
                            | "ramfs"
                            | "securityfs"
                            | "debugfs"
                            | "pstore"
                    ))
            {
                return None;
            }

            let name = disk.name().to_string_lossy().to_string();
            let total = disk.total_space();
            let avail = disk.available_space();

            let (bus_protocol, media_name, kind, device_name, allocation_block_size) =
                crate::health::inspect_volume_protocol(&mount);

            Some(Volume {
                name: if name.is_empty() {
                    "Unnamed".into()
                } else {
                    name
                },
                mount_point: mount,
                total_space: total,
                available_space: avail,
                used_space: total.saturating_sub(avail),
                file_system: disk.file_system().to_string_lossy().to_string(),
                is_removable: disk.is_removable(),
                is_read_only: disk.available_space() == 0 && disk.total_space() > 0,
                device_name,
                kind,
                bus_protocol,
                media_name,
                allocation_block_size,
            })
        })
        .collect()
}

// Prune stale caches for volumes no longer mounted — runs on background thread pool
#[tauri::command]
pub async fn prune_scan_caches(app: tauri::AppHandle) {
    if let Ok(app_data_dir) = app.path().app_data_dir() {
        let _ = tokio::task::spawn_blocking(move || {
            if crate::security::get_runtime_capabilities().is_app_sandboxed {
                if let Some(storage) = crate::security::SANDBOX_VOLUME.get() {
                    scanner::prune_stale_caches(&app_data_dir, &[&storage.to_string_lossy()]);
                }
                return;
            }
            let disks = sysinfo::Disks::new_with_refreshed_list();
            let mounts: Vec<String> = disks
                .iter()
                .filter_map(|d| {
                    let mount = d.mount_point().to_string_lossy().to_string();
                    let fs_str = d.file_system().to_string_lossy().to_string().to_lowercase();
                    if mount.starts_with("/net")
                        || mount.starts_with("//")
                        || mount.starts_with("/Volumes/.timemachine")
                        || (cfg!(target_os = "linux")
                            && (mount == "/boot"
                                || mount == "/boot/efi"
                                || mount.starts_with("/snap")
                                || mount.starts_with("/proc")
                                || mount.starts_with("/sys")))
                        || fs_str.contains("smbfs")
                        || fs_str.contains("nfs")
                        || fs_str.contains("afp")
                        || fs_str.contains("cifs")
                        || fs_str.contains("autofs")
                        || fs_str.contains("webdav")
                        || (cfg!(target_os = "linux")
                            && matches!(
                                fs_str.as_str(),
                                "tmpfs" | "devtmpfs" | "squashfs" | "overlay" | "proc" | "sysfs"
                            ))
                    {
                        None
                    } else {
                        Some(mount)
                    }
                })
                .collect();
            let refs: Vec<&str> = mounts.iter().map(|s| s.as_str()).collect();
            scanner::prune_stale_caches(&app_data_dir, &refs);
        })
        .await;
    }
}

/// Scan a directory, emitting progress events and returning the full tree
#[tauri::command]
pub async fn scan_directory(
    app: AppHandle,
    path: String,
    max_depth: Option<usize>,
) -> Result<FileNode, String> {
    let root = PathBuf::from(&path);
    if !root.exists() {
        return Err(format!("Path does not exist: {}", path));
    }

    // Allocate a new unique monotonic scan ID. This immediately cancels any prior running scan!
    let scan_id = scanner::next_scan_id();

    let app_clone = app.clone();
    let result = tokio::task::spawn_blocking(move || {
        scanner::scan_full(
            &root,
            0,
            max_depth.unwrap_or(6),
            scan_id,
            &|progress: ScanProgress| {
                let _ = app_clone.emit("scan-progress", &progress);
            },
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;

    // Automatically persist completed scan to disk cache asynchronously
    if let Ok(app_data_dir) = app.path().app_data_dir() {
        let _ = scanner::save_scan_to_cache(&app_data_dir, &path, &result);
    }

    Ok(result)
}

/// Get a previously saved scan from disk cache
#[tauri::command]
pub async fn get_cached_scan(
    app: AppHandle,
    mount_point: String,
) -> Result<Option<CachedScan>, String> {
    let app_data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let cached = tokio::task::spawn_blocking(move || {
        scanner::load_scan_from_cache(&app_data_dir, &mount_point)
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(cached)
}

/// Get summary metadata for a previously saved scan
#[tauri::command]
pub async fn get_cached_scan_summary(
    app: AppHandle,
    mount_point: String,
) -> Result<Option<CachedScanSummary>, String> {
    let app_data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let summary = tokio::task::spawn_blocking(move || {
        scanner::load_scan_summary_from_cache(&app_data_dir, &mount_point)
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(summary)
}

/// Perform a rapid delta check verifying only modified folders against the cached scan
#[tauri::command]
pub async fn quick_check_directory(app: AppHandle, path: String) -> Result<FileNode, String> {
    let root = PathBuf::from(&path);
    if !root.exists() {
        return Err(format!("Path does not exist: {}", path));
    }

    let app_data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let mount_point = path.clone();
    let cached = scanner::load_scan_from_cache(&app_data_dir, &mount_point);

    let scan_id = scanner::next_scan_id();
    let app_clone = app.clone();

    let result = if let Some(cached_data) = cached {
        tokio::task::spawn_blocking(move || {
            scanner::quick_delta_check(&root, cached_data, scan_id, &|progress: ScanProgress| {
                let _ = app_clone.emit("scan-progress", &progress);
            })
        })
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?
    } else {
        tokio::task::spawn_blocking(move || {
            scanner::scan_full(&root, 0, 6, scan_id, &|progress: ScanProgress| {
                let _ = app_clone.emit("scan-progress", &progress);
            })
        })
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?
    };

    // Update persistent cache
    let _ = scanner::save_scan_to_cache(&app_data_dir, &path, &result);

    Ok(result)
}

/// Cancel an in-progress scan
#[tauri::command]
pub fn cancel_scan() {
    scanner::cancel_all_scans();
}

/// Query all files of a specific category from the active scan cache in pure Rust
#[tauri::command]
pub async fn get_category_files(
    app: AppHandle,
    mount_point: String,
    category: FileCategory,
    kind_filter: Option<String>,
    sort_by: Option<String>,
    search_query: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<CategoryItem>, String> {
    let app_data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    tokio::task::spawn_blocking(move || {
        scanner::query_category_files(
            &app_data_dir,
            &mount_point,
            category,
            kind_filter.as_deref(),
            sort_by.as_deref(),
            search_query.as_deref(),
            limit.unwrap_or(500),
        )
    })
    .await
    .map_err(|e| e.to_string())
}

/// Compute category totals across the active volume scan in pure Rust
#[tauri::command]
pub async fn get_category_summary(
    app: AppHandle,
    mount_point: String,
) -> Result<Vec<CategorySummary>, String> {
    let app_data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    tokio::task::spawn_blocking(move || {
        scanner::query_category_summary(&app_data_dir, &mount_point)
    })
    .await
    .map_err(|e| e.to_string())
}

/// Retrieve the differential storage report comparing current capacity with the previous app session
#[tauri::command]
pub async fn get_session_delta_report(
    app: AppHandle,
    mount_point: String,
    current_used_bytes: u64,
    total_bytes: u64,
    available_bytes: u64,
) -> Result<crate::types::SessionDeltaReport, String> {
    let app_data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    tokio::task::spawn_blocking(move || {
        crate::db::get_session_delta_report(
            &app_data_dir,
            &mount_point,
            current_used_bytes,
            total_bytes,
            available_bytes,
        )
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sandbox_storage_supports_writable_probes() {
        let tmp = tempfile::tempdir().unwrap();
        let volume = sandbox_volume(tmp.path().join("Storage")).unwrap();
        assert!(volume.total_space >= volume.available_space);
        assert!(volume.available_space > 0);
        assert!(crate::security::is_sandbox_volume(&volume.mount_point));
        assert!(!crate::security::is_sandbox_volume(&format!(
            "{}/elsewhere",
            volume.mount_point
        )));
        tempfile::tempfile_in(&volume.mount_point).unwrap();
    }

    #[test]
    fn test_get_volumes_live() {
        let vols = mounted_volumes();
        println!("Live Volumes count: {}", vols.len());
        for v in vols {
            println!(
                "Vol: {} ({}) - Kind: {:?}, Device: {:?}",
                v.name, v.mount_point, v.kind, v.device_name
            );
        }
    }
}
