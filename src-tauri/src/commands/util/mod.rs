mod benchmark;
mod media_ops;
pub use benchmark::*;
use media_ops::clean_camera_dir;

// Utility Tauri commands — file operations and benchmarks

use std::path::Path;

use crate::types::{
    BenchmarkHistoryRecord, BenchmarkResult, BenchmarkSuiteResult, FilesystemCheckResult,
    FlashIntegrityResult, GhostCleanResult, ProcessLockInfo,
};

/// Move a path to the system Trash asynchronously with strict security path validation
/// and parameterized AppleScript execution (preventing path traversal and script injection)
#[tauri::command]
pub async fn trash_path(path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || crate::security::safe_trash_path(&path))
        .await
        .map_err(|e| e.to_string())?
}

/// Reveal a path in the OS file manager (Finder on macOS, `xdg-open` on Linux).
#[tauri::command]
pub fn open_in_finder(path: String) -> Result<(), String> {
    let p = std::path::Path::new(&path);
    if !p.exists() {
        return Err(format!("Target path does not exist: {}", path));
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .args(["-R", "--", &path])
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "linux")]
    {
        let target = if p.is_dir() {
            p
        } else {
            p.parent().unwrap_or(p)
        };
        std::process::Command::new("xdg-open")
            .arg(target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        return Err("Reveal in file manager is unsupported on this platform".into());
    }
    Ok(())
}

/// Get detailed file info (uses symlink_metadata to avoid following arbitrary symlinks)
#[tauri::command]
pub fn get_file_info(path: String) -> Result<serde_json::Value, String> {
    let p = Path::new(&path);
    let meta = std::fs::symlink_metadata(p).map_err(|e| e.to_string())?;

    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs());
    let accessed = meta
        .accessed()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs());
    let created = meta
        .created()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs());

    Ok(serde_json::json!({
        "path": path,
        "size": meta.len(),
        "is_dir": meta.is_dir(),
        "is_file": meta.is_file(),
        "is_symlink": meta.is_symlink(),
        "readonly": meta.permissions().readonly(),
        "modified": modified,
        "accessed": accessed,
        "created": created,
    }))
}

/// Run a sequential read/write benchmark on a volume
#[tauri::command]
pub async fn run_benchmark(mount_point: String) -> Result<BenchmarkResult, String> {
    tokio::task::spawn_blocking(move || benchmark_volume(&mount_point))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

pub(super) const BYTES_PER_MB: f64 = 1_000_000.0;

#[test]
fn decimal_megabytes() {
    assert_eq!(2_500_000.0 / BYTES_PER_MB, 2.5);
}

/// Minimal safe RAII scope guard replacing the external `scopeguard` crate.
pub(crate) struct ScopeGuard<T, F: FnOnce(T)> {
    value: Option<T>,
    on_drop: Option<F>,
}

impl<T, F: FnOnce(T)> std::ops::Deref for ScopeGuard<T, F> {
    type Target = T;
    fn deref(&self) -> &Self::Target {
        self.value.as_ref().expect("ScopeGuard active before Drop")
    }
}

impl<T, F: FnOnce(T)> std::ops::DerefMut for ScopeGuard<T, F> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.value.as_mut().expect("ScopeGuard active before Drop")
    }
}

impl<T, F: FnOnce(T)> Drop for ScopeGuard<T, F> {
    fn drop(&mut self) {
        if let (Some(val), Some(f)) = (self.value.take(), self.on_drop.take()) {
            f(val);
        }
    }
}

pub(crate) fn scope_guard<T, F: FnOnce(T)>(value: T, on_drop: F) -> ScopeGuard<T, F> {
    ScopeGuard {
        value: Some(value),
        on_drop: Some(on_drop),
    }
}

/// Current Unix timestamp in seconds using Rust's standard library.
pub(crate) fn unix_timestamp_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

/// Current UTC timestamp formatted as RFC 3339 via `time`.
pub(crate) fn utc_rfc3339() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_string())
}

/// RAII Drop guard to ensure temporary benchmark files are deleted on return, error, or panic
pub(super) struct FileCleanupGuard(std::path::PathBuf);
impl Drop for FileCleanupGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Query available free bytes on filesystem using `rustix::fs::statvfs`.
pub(crate) fn get_available_bytes(path: &Path) -> u64 {
    if let Ok(stat) = rustix::fs::statvfs(path) {
        return stat.f_bavail.saturating_mul(stat.f_frsize);
    }
    512 * 1024 * 1024 // Fallback 512MB
}

/// Check if the app has macOS Full Disk Access by attempting to read protected paths.
/// On Linux, desktop applications do not require a separate TCC Full Disk Access grant.
#[tauri::command]
pub fn check_full_disk_access() -> bool {
    #[cfg(not(target_os = "macos"))]
    {
        !crate::security::get_runtime_capabilities().is_app_sandboxed
    }
    #[cfg(target_os = "macos")]
    {
        if crate::security::get_runtime_capabilities().is_app_sandboxed {
            return false;
        }
        let home = match std::env::var("HOME") {
            Ok(h) if !h.is_empty() => h,
            _ => return false,
        };

        // Test standard macOS TCC-protected directories (kTCCServiceSystemPolicyAllFiles).
        // In macOS 10.14 Mojave through 15 Sequoia, reading any of these without FDA yields EPERM.
        let candidate_paths = [
            format!("{}/Library/Safari", home),
            format!("{}/Library/Mail", home),
            format!("{}/Library/Suggestions", home),
            format!("{}/Library/IdentityServices", home),
        ];

        for candidate in &candidate_paths {
            let p = Path::new(candidate);
            if p.exists() && std::fs::read_dir(p).is_ok() {
                return true;
            }
        }

        // Direct read_dir attempt as fallback
        std::fs::read_dir(format!("{}/Library/Safari", home)).is_ok()
    }
}

/// Open macOS System Settings directly to Privacy & Security -> Full Disk Access
#[tauri::command]
pub fn open_full_disk_access_settings() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[derive(serde::Serialize, Debug, Clone)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_url: String,
}

/// Return offline-safe release info without invoking external git processes
#[tauri::command]
pub async fn check_for_updates() -> Result<UpdateInfo, String> {
    let current_version = env!("CARGO_PKG_VERSION").to_string();
    Ok(UpdateInfo {
        latest_version: current_version.clone(),
        current_version,
        update_available: false,
        release_url: "https://github.com/RoRoRangler/flashpulse-drive/releases".into(),
    })
}

/// Run a multi-file-size transfer benchmark (4KB, 1MB, 16MB, 64MB) with F_NOCACHE bypass
#[tauri::command]
pub async fn run_multi_size_benchmark(
    mount_point: String,
    profile: Option<String>,
) -> Result<BenchmarkSuiteResult, String> {
    tokio::task::spawn_blocking(move || {
        let res = benchmark_multi_size(&mount_point, profile.as_deref().unwrap_or("standard"))?;
        let _ = crate::db::insert_benchmark_result(&mount_point, &res);
        Ok(res)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e: anyhow::Error| e.to_string())
}

#[tauri::command]
pub async fn clean_camera_ghost_files(mount_point: String) -> Result<GhostCleanResult, String> {
    tokio::task::spawn_blocking(move || -> anyhow::Result<_> {
        use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
        let dir = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
            .open(&mount_point)?;
        let dev = dir.metadata()?.dev();
        let root = crate::security::validate_removable_mount_point(&mount_point)
            .map_err(anyhow::Error::msg)?;
        let parent_dir = root.parent().unwrap_or_else(|| Path::new("/"));
        anyhow::ensure!(
            std::fs::symlink_metadata(&root)?.dev() == dev
                && std::fs::metadata(parent_dir)?.dev() != dev,
            "Mount changed"
        );
        let mut result = GhostCleanResult {
            directories_removed: 0,
            failed_removals: 0,
            files_removed: 0,
            bytes_freed: 0,
            cleaned_paths: Vec::new(),
        };
        clean_camera_dir(&dir, &root, dev, 0, false, &mut result)?;
        Ok(result)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

/// Verify flash integrity & test against fake capacity / bad sectors
#[tauri::command]
pub async fn verify_flash_integrity(
    mount_point: String,
    test_size_mb: Option<usize>,
) -> Result<FlashIntegrityResult, String> {
    tokio::task::spawn_blocking(move || -> anyhow::Result<FlashIntegrityResult> {
        use std::io::{Read, Write};

        let target_dir = if mount_point.trim() == "/" {
            std::env::temp_dir()
        } else {
            crate::security::validate_removable_mount_point(&mount_point)
                .map_err(|e| anyhow::anyhow!(e))?
        };

        let mb = test_size_mb.unwrap_or(32).clamp(1, 512);
        let test_path = target_dir.join(unique_temp_filename(".flashpulse_verify"));
        let _guard = FileCleanupGuard(test_path.clone());

        let block_size = 1024 * 1024; // 1 MB per block
        let mut corrupted_mb = 0usize;

        // Phase 1: Write test blocks with deterministic pattern
        {
            let mut file = open_new_direct_nofollow(&test_path)
                .map_err(|e| anyhow::anyhow!("Cannot write verification test at {:?}: {}", test_path, e))?;

            for i in 0..mb {
                let temp = crate::health::get_drive_temperature_cached_or_ambient(&mount_point);
                if temp >= 75.0 {
                    anyhow::bail!(
                        "Flash silicon thermal ceiling exceeded ({:.1}°C). Aborting to preserve NAND oxide barrier.",
                        temp
                    );
                } else if temp >= 65.0 {
                    log::warn!("Thermal safety throttle active ({:.1}°C > 65°C)", temp);
                    std::thread::sleep(std::time::Duration::from_millis(15));
                }
                let mut block = AlignedBuffer::new(block_size, 0);
                let seed = (i as u64).wrapping_mul(0x9E3779B97F4A7C15);
                for (j, byte) in block.as_mut_slice().iter_mut().enumerate() {
                    *byte = ((seed.wrapping_add(j as u64)) & 0xFF) as u8;
                }
                file.write_all(block.as_slice())?;
            }
            file.sync_all()?;
        }

        // Phase 2: Read back and verify every byte
        {
            let mut file = open_read_direct_nofollow(&test_path)
                .map_err(|e| anyhow::anyhow!("Cannot open verification test file: {}", e))?;

            let mut block = AlignedBuffer::new(block_size, 0);
            for i in 0..mb {
                if file.read_exact(block.as_mut_slice()).is_err() {
                    corrupted_mb += 1;
                    continue;
                }
                let seed = (i as u64).wrapping_mul(0x9E3779B97F4A7C15);
                let mut mismatch = false;
                for (j, &byte) in block.as_slice().iter().enumerate() {
                    let expected = ((seed.wrapping_add(j as u64)) & 0xFF) as u8;
                    if byte != expected {
                        mismatch = true;
                        break;
                    }
                }
                if mismatch {
                    corrupted_mb += 1;
                }
            }
        }

        let _ = std::fs::remove_file(&test_path);

        if corrupted_mb == 0 {
            Ok(FlashIntegrityResult {
                tested_mb: mb,
                passed: true,
                corrupted_mb: 0,
                message: format!("Flash integrity test passed! Verified {} MB without any bit errors or bad blocks.", mb),
            })
        } else {
            Ok(FlashIntegrityResult {
                tested_mb: mb,
                passed: false,
                corrupted_mb,
                message: format!("Flash integrity warning: {} of {} MB failed verification. Potential counterfeit capacity or failing flash cells detected.", corrupted_mb, mb),
            })
        }
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

/// Retrieve benchmark history for a device or volume
#[tauri::command]
pub async fn get_benchmark_history(
    device: String,
    limit: Option<usize>,
) -> Result<Vec<BenchmarkHistoryRecord>, String> {
    tokio::task::spawn_blocking(move || {
        crate::db::get_benchmark_history(&device, limit.unwrap_or(20)).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Inspect open process file locks on a mounted volume (via lsof)
#[tauri::command]
pub async fn get_drive_locks(mount_point: String) -> Result<Vec<ProcessLockInfo>, String> {
    tokio::task::spawn_blocking(move || {
        let output = std::process::Command::new("lsof")
            .args(["+D", &mount_point])
            .output();

        let mut locks = Vec::new();
        if let Ok(out) = output {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines().skip(1) {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 9 {
                    let command = parts[0].to_string();
                    let pid = parts[1].parse::<u32>().unwrap_or(0);
                    let user = parts[2].to_string();
                    let file_path = parts[8..].join(" ");
                    locks.push(ProcessLockInfo {
                        command,
                        pid,
                        user,
                        file_path,
                    });
                }
            }
        }
        Ok(locks)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Safely unmount and eject a disk / volume
#[tauri::command]
pub async fn eject_volume(mount_point: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let canonical = crate::security::validate_removable_mount_point(&mount_point)?;
        let canonical_str = canonical.to_string_lossy().to_string();

        // Check if there are open locks (note: lsof +D requires the path immediately after +D)
        let lock_check = std::process::Command::new("lsof")
            .args(["+D", &canonical_str])
            .output();

        if let Ok(out) = lock_check {
            let text = String::from_utf8_lossy(&out.stdout);
            let mut locking_cmds = Vec::new();
            for line in text.lines().skip(1) {
                if let Some(cmd) = line.split_whitespace().next() {
                    if !locking_cmds.contains(&cmd.to_string()) {
                        locking_cmds.push(cmd.to_string());
                    }
                }
            }
            if !locking_cmds.is_empty() {
                return Err(format!(
                    "Cannot eject: Volume is currently in use by: {}. Close these programs first.",
                    locking_cmds.join(", ")
                ));
            }
        }

        #[cfg(target_os = "macos")]
        {
            // Try eject then unmountDisk using canonical `/` path (macOS diskutil rejects `--`)
            let eject_out = std::process::Command::new("diskutil")
                .args(["eject", &canonical_str])
                .output();

            let mut success = false;
            let mut msg = String::new();

            if let Ok(out) = eject_out {
                if out.status.success() {
                    success = true;
                    msg = String::from_utf8_lossy(&out.stdout).trim().to_string();
                }
            }

            if !success {
                let unmount_out = std::process::Command::new("diskutil")
                    .args(["unmountDisk", &canonical_str])
                    .output();

                if let Ok(out) = unmount_out {
                    if out.status.success() {
                        success = true;
                        msg = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    } else {
                        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                        return Err(if err.is_empty() {
                            "Failed to unmount volume".into()
                        } else {
                            err
                        });
                    }
                }
            }

            if success {
                return Ok(if msg.is_empty() {
                    "Volume safely unmounted and ejected. Safe for physical removal.".into()
                } else {
                    msg
                });
            }
            Err("Failed to eject volume. Please verify no files are in use.".into())
        }

        #[cfg(target_os = "linux")]
        {
            let src_out = std::process::Command::new("findmnt")
                .args(["-n", "-o", "SOURCE", "--target", &canonical_str])
                .output()
                .map_err(|e| format!("Failed to resolve mount source with findmnt: {e}"))?;
            let dev = String::from_utf8_lossy(&src_out.stdout).trim().to_string();
            let dev_clean = dev.split('[').next().unwrap_or(&dev).trim();

            if !dev_clean.is_empty() {
                if let Ok(unmount_out) = std::process::Command::new("udisksctl")
                    .args(["unmount", "--no-user-interaction", "-b", dev_clean])
                    .output()
                {
                    if unmount_out.status.success() {
                        let whole = flashpulse_core::validation::strip_linux_partition_to_whole_disk(
                            dev_clean,
                        );
                        if !whole.is_empty() {
                            let whole_path = format!("/dev/{whole}");
                            let _ = std::process::Command::new("udisksctl")
                                .args(["power-off", "--no-user-interaction", "-b", &whole_path])
                                .output();
                        }
                        return Ok(
                            "Volume safely unmounted and powered down via udisks2. Safe for physical removal.".into(),
                        );
                    }
                }
            }

            let umount_out = std::process::Command::new("umount")
                .arg(&canonical_str)
                .output()
                .map_err(|e| format!("Failed to unmount volume: {e}"))?;
            if umount_out.status.success() {
                Ok("Volume safely unmounted. Safe for physical removal.".into())
            } else {
                let err = String::from_utf8_lossy(&umount_out.stderr).trim().to_string();
                Err(if err.is_empty() {
                    "Failed to unmount volume".into()
                } else {
                    err
                })
            }
        }

        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        {
            let _ = canonical_str;
            Err("Volume eject is unsupported on this platform".into())
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Run non-destructive filesystem integrity check (`diskutil verifyVolume` on macOS, `fsck -n` on Linux)
#[tauri::command]
pub async fn verify_filesystem(mount_point: String) -> Result<FilesystemCheckResult, String> {
    tokio::task::spawn_blocking(move || {
        let trimmed = mount_point.trim();
        #[cfg(target_os = "macos")]
        let target = if trimmed == "/" {
            "/".to_string()
        } else if trimmed.starts_with("/dev/") || trimmed.starts_with("disk") {
            crate::security::validate_bsd_device(trimmed)?
        } else {
            crate::security::validate_removable_mount_point(trimmed)?
                .to_string_lossy()
                .to_string()
        };

        #[cfg(target_os = "macos")]
        let output = std::process::Command::new("diskutil")
            .args(["verifyVolume", &target])
            .output()
            .map_err(|e| format!("Failed to run diskutil: {}", e))?;

        #[cfg(target_os = "linux")]
        let output = {
            let block_dev = if trimmed == "/" {
                let out = std::process::Command::new("findmnt")
                    .args(["-n", "-o", "SOURCE", "/"])
                    .output()
                    .map_err(|e| format!("Failed to resolve root device: {e}"))?;
                let raw = String::from_utf8_lossy(&out.stdout).trim().to_string();
                let clean = raw.split('[').next().unwrap_or(&raw).trim().to_string();
                if clean.is_empty() {
                    return Err("Cannot resolve Linux root device".into());
                }
                clean
            } else if trimmed.starts_with("/dev/") {
                crate::security::validate_linux_block_device(trimmed)?
            } else {
                let mp = crate::security::validate_removable_mount_point(trimmed)?;
                let out = std::process::Command::new("findmnt")
                    .args(["-n", "-o", "SOURCE", "--target", &mp.to_string_lossy()])
                    .output()
                    .map_err(|e| format!("Failed to resolve mount source: {e}"))?;
                let raw = String::from_utf8_lossy(&out.stdout).trim().to_string();
                let clean = raw.split('[').next().unwrap_or(&raw).trim().to_string();
                crate::security::validate_linux_block_device(&clean)?
            };
            std::process::Command::new("fsck")
                .args(["-n", "--", &block_dev])
                .output()
                .map_err(|e| format!("Failed to run read-only fsck -n: {e}"))?
        };

        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        let output: std::process::Output = {
            let _ = trimmed;
            return Err("Filesystem verification is unsupported on this platform".into());
        };

        let exit_code = output.status.code().unwrap_or(-1);
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        let full_output = format!("{}\n{}", stdout, stderr).trim().to_string();

        let passed = output.status.success()
            && !full_output.to_lowercase().contains("damaged")
            && !full_output.to_lowercase().contains("corrupt");

        let summary = if passed {
            "Filesystem verification passed! All volume structures, allocation tables, and directory catalogs appear healthy.".to_string()
        } else {
            "Filesystem verification found warnings or corruption. We recommend running filesystem repair before heavy writes.".to_string()
        };

        Ok(FilesystemCheckResult {
            passed,
            exit_code,
            output: full_output,
            summary,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_aligned_buffer_alignment_and_lifecycle() {
        let size = 64 * 1024; // 64KB
        let fill = 0xA5;
        let mut buf = AlignedBuffer::new(size, fill);

        // 1. Pointer alignment check: must be strictly aligned to 4096-byte boundary
        let ptr_val = buf.as_ptr() as usize;
        assert_eq!(
            ptr_val % 4096,
            0,
            "AlignedBuffer pointer ({:#x}) is not 4096-byte aligned",
            ptr_val
        );

        // 2. Length check
        assert_eq!(buf.len(), size);
        assert_eq!(buf.as_slice().len(), size);

        // 3. Initial fill check
        for &byte in buf.as_slice() {
            assert_eq!(byte, fill);
        }

        // 4. Read/write slice mutation
        let mut_slice = buf.as_mut_slice();
        mut_slice[0] = 0x11;
        mut_slice[4095] = 0x22;
        mut_slice[4096] = 0x33;
        mut_slice[size - 1] = 0x44;

        assert_eq!(buf.as_slice()[0], 0x11);
        assert_eq!(buf.as_slice()[4095], 0x22);
        assert_eq!(buf.as_slice()[4096], 0x33);
        assert_eq!(buf.as_slice()[size - 1], 0x44);

        // 5. Safety drop occurs cleanly upon leaving scope
        drop(buf);
    }

    #[test]
    fn test_aligned_buffer_various_sizes() {
        // Explicit size == 0 must not allocate/deallocate and must yield empty slices
        let zero = AlignedBuffer::new(0, 0xFF);
        assert_eq!(zero.len(), 0);
        assert!(zero.is_empty());
        assert!(zero.as_slice().is_empty());
        let mut zero_mut = AlignedBuffer::new(0, 0xFF);
        assert!(zero_mut.as_mut_slice().is_empty());
        drop(zero);
        drop(zero_mut);

        for &size in &[1, 4095, 4096, 8192, 65536, 1024 * 1024] {
            let mut buf = AlignedBuffer::new(size, 0x55);
            assert_eq!((buf.as_ptr() as usize) % 4096, 0);
            assert_eq!(buf.len(), size);
            assert!(!buf.is_empty());
            assert_eq!(buf.as_slice().len(), size);
            assert_eq!(buf.as_slice()[0], 0x55);
            assert_eq!(buf.as_slice()[size - 1], 0x55);
            buf.as_mut_slice()[0] = 0xAA;
            assert_eq!(buf.as_slice()[0], 0xAA);
        }
    }

    #[test]
    fn test_aligned_buffer_cross_thread_send_drop() {
        let mut buf = AlignedBuffer::new(65536, 0x42);
        assert_eq!((buf.as_ptr() as usize) % 4096, 0);
        buf.as_mut_slice()[65535] = 0x99;

        let handle = std::thread::spawn(move || {
            assert_eq!((buf.as_ptr() as usize) % 4096, 0);
            assert_eq!(buf.as_slice()[0], 0x42);
            assert_eq!(buf.as_slice()[65535], 0x99);
            drop(buf);
        });
        handle.join().expect("cross-thread drop succeeded");
    }

    #[test]
    fn test_noncompressible_buffer_and_root_nvme_benchmark() {
        let mut b1 = AlignedBuffer::new(4096, 0);
        let mut b2 = AlignedBuffer::new(4096, 0);
        fill_noncompressible_buffer(&mut b1, 1);
        fill_noncompressible_buffer(&mut b2, 2);
        assert_ne!(
            b1.as_slice(),
            b2.as_slice(),
            "Distinct seeds must yield distinct DMA blocks"
        );
        // Ensure payload is non-uniform (not constant bytes)
        let unique_bytes: std::collections::HashSet<u8> = b1.as_slice().iter().copied().collect();
        assert!(
            unique_bytes.len() > 200,
            "Expected high byte diversity in LCG payload, got {}",
            unique_bytes.len()
        );

        // Verify internal root benchmark executes cleanly with 0 temp file leaks
        let res = benchmark_volume("/").expect("Internal root benchmark must succeed");
        assert_eq!(res.mount_point, "/");
        let min_mb_s = if cfg!(target_os = "macos") {
            100.0
        } else {
            1.0
        };
        assert!(
            res.seq_write_mb_s.is_finite() && res.seq_write_mb_s > min_mb_s,
            "Write speed too low: {}",
            res.seq_write_mb_s
        );
        assert!(
            res.seq_read_mb_s.is_finite() && res.seq_read_mb_s > min_mb_s,
            "Read speed too low: {}",
            res.seq_read_mb_s
        );
    }
}

#[cfg(test)]
#[test]
fn camera_cleanup_preserves_excluded_trees() {
    use std::os::unix::fs::{symlink, MetadataExt};
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    symlink(outside.path(), root.path().join("alias")).unwrap();
    let mut keep = vec![outside.path().join(".DS_Store")];
    for name in [".Trashes", ".TemporaryItems"] {
        let dir = root.path().join(name);
        std::fs::create_dir(&dir).unwrap();
        keep.push(dir.join("._must not delete"));
    }
    for file in &keep {
        std::fs::write(file, b"sentinel").unwrap();
    }
    std::fs::create_dir_all(root.path().join(".fseventsd/.Trashes")).unwrap();
    std::fs::create_dir(root.path().join(".Spotlight-V100")).unwrap();
    let junk = root.path().join(".DS_Store");
    std::fs::write(&junk, b"junk").unwrap();
    let dir = std::fs::File::open(root.path()).unwrap();
    let dev = dir.metadata().unwrap().dev();
    let mut result = GhostCleanResult {
        directories_removed: 0,
        failed_removals: 0,
        files_removed: 0,
        bytes_freed: 0,
        cleaned_paths: vec![],
    };
    clean_camera_dir(&dir, root.path(), dev + 1, 0, false, &mut result).unwrap();
    assert!(junk.exists());
    clean_camera_dir(&dir, root.path(), dev, 0, false, &mut result).unwrap();
    assert_eq!(
        (
            result.files_removed,
            result.directories_removed,
            result.failed_removals,
            result.bytes_freed
        ),
        (1, 1, 1, 4)
    );
    assert!(!junk.exists());
    for file in keep {
        assert_eq!(std::fs::read(file).unwrap(), b"sentinel");
    }
}
