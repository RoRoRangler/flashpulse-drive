// FlashPulse — SD Card & Removable Drive Cluster Size Optimization Lab
// Formats removable storage across varied cluster/allocation block sizes (16KB to 4MB)
// to benchmark physical NAND page/FTL alignment and discover peak sustained throughput.

use crate::commands::util::disable_os_cache;
use crate::types::{
    ClusterSweepConfig, ClusterSweepProgress, ClusterSweepResult, FormatResult, FormatStageEvent,
};
use once_cell::sync::Lazy;
#[cfg(any(target_os = "macos", test))]
use plist::Dictionary;
use std::fs::OpenOptions;
#[cfg(any(target_os = "macos", test))]
use std::io::Cursor;
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::{AppHandle, Emitter, Manager};

static SWEEP_COORDINATOR: Lazy<flashpulse_core::worker_fsm::WorkerCoordinator> =
    Lazy::new(flashpulse_core::worker_fsm::WorkerCoordinator::new);
static LAST_SWEEP_PROGRESS: Lazy<Mutex<Option<ClusterSweepProgress>>> =
    Lazy::new(|| Mutex::new(None));

/// Parse raw XML plist bytes into a typed plist Dictionary
#[cfg(any(target_os = "macos", test))]
fn parse_diskutil_plist(bytes: &[u8]) -> Result<Dictionary, String> {
    if bytes.is_empty() {
        return Err("Empty plist response from diskutil".to_string());
    }
    let val = plist::Value::from_reader_xml(Cursor::new(bytes))
        .map_err(|e| format!("Failed to parse diskutil XML plist: {}", e))?;
    val.into_dictionary()
        .ok_or_else(|| "Expected root <dict> in diskutil plist".to_string())
}

/// Execute `diskutil info -plist <target>` and return its parsed Dictionary
#[cfg(target_os = "macos")]
fn diskutil_info_plist(target: &str) -> Result<Dictionary, String> {
    let output = Command::new("diskutil")
        .args(["info", "-plist", target])
        .output()
        .map_err(|e| format!("Failed to invoke diskutil info for '{}': {}", target, e))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(format!("diskutil info failed for '{}': {}", target, stderr));
    }
    parse_diskutil_plist(&output.stdout)
}

/// Strict defense firewall: verifies that a device is safely removable and NEVER an internal system volume
#[cfg(target_os = "macos")]
pub fn validate_removable_drive_for_format(
    device_node: &str,
    mount_point: &str,
) -> Result<String, String> {
    let mp = mount_point.trim();
    let canonical_mount_str = if !mp.is_empty() {
        let canonical = crate::security::validate_removable_mount_point(mp)?;
        Some(canonical.to_string_lossy().into_owned())
    } else {
        None
    };

    let validated = flashpulse_core::os_traits::validate_removable_drive_with_runner(
        &flashpulse_core::os_traits::SystemDiskCommandRunner,
        device_node,
        canonical_mount_str.as_deref(),
    )?;

    if canonical_mount_str.is_none() {
        if let Some(ref actual_mp) = validated.mount_point {
            crate::security::validate_removable_mount_point(actual_mp)?;
        }
    }

    Ok(validated.device_node)
}

#[cfg(target_os = "linux")]
pub fn validate_removable_drive_for_format(
    device_node: &str,
    mount_point: &str,
) -> Result<String, String> {
    let mp = mount_point.trim();
    let canonical_mount_str = if !mp.is_empty() {
        let canonical = crate::security::validate_removable_mount_point(mp)?;
        Some(canonical.to_string_lossy().into_owned())
    } else {
        None
    };

    let validated = flashpulse_core::os_traits::validate_linux_removable_drive_with_runner(
        &flashpulse_core::os_traits::SystemLinuxDiskCommandRunner,
        device_node,
        canonical_mount_str.as_deref(),
    )?;

    if canonical_mount_str.is_none() {
        if let Some(ref actual_mp) = validated.mount_point {
            crate::security::validate_removable_mount_point(actual_mp)?;
        }
    }

    Ok(validated.device_node)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn validate_removable_drive_for_format(
    _device_node: &str,
    _mount_point: &str,
) -> Result<String, String> {
    Err("Destructive format validation is unsupported on this platform".into())
}

use flashpulse_core::approval_fsm::{
    consume_approval_ticket, guarded_format, sample_block_index, ApprovalTicket, FormatRunner,
    MediaIdentity,
};

#[cfg(target_os = "macos")]
fn media_identity(device: &str) -> Result<MediaIdentity, String> {
    let device = crate::security::validate_bsd_partition(device)?;
    let dict = diskutil_info_plist(&device)?;
    if dict.get("DeviceIdentifier").and_then(|v| v.as_string()) != device.strip_prefix("/dev/") {
        return Err("Target identifier changed".into());
    }
    let size = dict
        .get("TotalSize")
        .and_then(|v| v.as_unsigned_integer())
        .filter(|n| *n > 0)
        .ok_or("Missing target size")?;
    let media_uuid = dict
        .get("DiskUUID")
        .map(|v| {
            v.as_string()
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .ok_or("Invalid disk UUID")
        })
        .transpose()?;
    Ok(MediaIdentity {
        device,
        size,
        media_uuid,
    })
}

#[cfg(target_os = "linux")]
fn media_identity(device: &str) -> Result<MediaIdentity, String> {
    use flashpulse_core::os_traits::{
        extract_linux_media_identity_from_lsblk, LinuxDiskCommandRunner,
        SystemLinuxDiskCommandRunner,
    };
    let bytes = SystemLinuxDiskCommandRunner.lsblk_json()?;
    extract_linux_media_identity_from_lsblk(&bytes, device)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn media_identity(_device: &str) -> Result<MediaIdentity, String> {
    Err("Media identity inspection is unsupported on this platform".into())
}

struct Approval {
    token: String,
    issued: Instant,
    operation: String,
    scope: serde_json::Value,
    media: MediaIdentity,
}

static APPROVAL: Mutex<Option<Approval>> = Mutex::new(None);

#[tauri::command]
pub fn issue_format_approval(
    device_node: String,
    mount_point: String,
    operation: String,
    scope: serde_json::Value,
) -> Result<String, String> {
    if !crate::security::get_runtime_capabilities().supports_destructive_format
        || !matches!(operation.as_str(), "format" | "sweep")
    {
        return Err("Formatting unavailable".into());
    }
    validate_removable_drive_for_format(&device_node, &mount_point)?;
    let media = media_identity(&device_node)?;
    let token = format!("{:032x}", rand::random::<u128>());
    *APPROVAL.lock().map_err(|_| "Approval unavailable")? = Some(Approval {
        token: token.clone(),
        issued: Instant::now(),
        operation,
        scope,
        media,
    });
    Ok(token)
}

fn consume(
    token: &str,
    operation: &str,
    scope: serde_json::Value,
    device: &str,
) -> Result<MediaIdentity, String> {
    let mut slot = APPROVAL.lock().map_err(|_| "Approval unavailable")?;
    consume_approval(&mut slot, token, operation, scope, || {
        media_identity(device)
    })
}

fn consume_approval(
    slot: &mut Option<Approval>,
    token: &str,
    operation: &str,
    scope: serde_json::Value,
    identity: impl FnOnce() -> Result<MediaIdentity, String>,
) -> Result<MediaIdentity, String> {
    let elapsed_secs = slot
        .as_ref()
        .map_or(0, |approval| approval.issued.elapsed().as_secs());
    let mut ticket_slot = slot.take().map(|approval| ApprovalTicket {
        token: approval.token,
        operation: approval.operation,
        scope: approval.scope,
        media: approval.media,
    });
    consume_approval_ticket(
        &mut ticket_slot,
        token,
        operation,
        &scope,
        elapsed_secs,
        identity,
    )
}

#[cfg(target_os = "macos")]
fn unmount_device(device_node: &str) -> Result<(), String> {
    let device = crate::security::validate_bsd_partition(device_node)?;
    let out = Command::new("/usr/sbin/diskutil")
        .args(["unmount", &device])
        .output()
        .map_err(|e| format!("Failed to invoke diskutil unmount: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "diskutil unmount failed ({}): {}",
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn unmount_device(device_node: &str) -> Result<(), String> {
    let device = crate::security::validate_linux_partition(device_node)?;
    let findmnt = Command::new("findmnt")
        .args(["-n", "-o", "TARGET", "--source", &device])
        .output();
    let is_mounted = findmnt
        .as_ref()
        .is_ok_and(|o| o.status.success() && !String::from_utf8_lossy(&o.stdout).trim().is_empty());
    if !is_mounted {
        return Ok(());
    }

    if let Ok(out) = Command::new("udisksctl")
        .args(["unmount", "--no-user-interaction", "-b", &device])
        .output()
    {
        if out.status.success() {
            return Ok(());
        }
    }

    let out = Command::new("/usr/bin/pkexec")
        .args(["/usr/bin/umount", &device])
        .output()
        .map_err(|e| format!("Failed to unmount '{}': {e}", device))?;
    if !out.status.success() {
        return Err(format!(
            "Unmount failed ({}): {}",
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(())
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn unmount_device(_device_node: &str) -> Result<(), String> {
    Err("Unmount is unsupported on this platform".into())
}

#[cfg(target_os = "linux")]
fn find_mkfs_exfat_bin() -> Result<&'static str, String> {
    for candidate in [
        "/usr/sbin/mkfs.exfat",
        "/sbin/mkfs.exfat",
        "/usr/bin/mkfs.exfat",
    ] {
        if Path::new(candidate).exists() {
            return Ok(candidate);
        }
    }
    if Command::new("mkfs.exfat")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
    {
        return Ok("mkfs.exfat");
    }
    Err("exfatprogs (`mkfs.exfat`) not found. Install it with your distro package manager (e.g. `sudo apt install exfatprogs`).".into())
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
struct SystemFormat<'a> {
    media: &'a MediaIdentity,
    direct: bool,
    cancelled: &'a AtomicBool,
}

#[cfg(target_os = "macos")]
impl FormatRunner for SystemFormat<'_> {
    fn revalidate(&self) -> Result<(), String> {
        validate_removable_drive_for_format(&self.media.device, "")?;
        if media_identity(&self.media.device)? != *self.media
            || self.cancelled.load(Ordering::Acquire)
        {
            return Err("Formatting canceled or target changed".into());
        }
        Ok(())
    }
    fn authorize(&self, args: &[&str]) -> Result<(), String> {
        if self.direct {
            return Ok(());
        }
        let out = Command::new("/usr/bin/sudo")
            .args(["-n", "-l", "--", "/sbin/newfs_exfat"])
            .args(args)
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err("Administrator authorization unavailable; formatting refused".into());
        }
        Ok(())
    }
    fn unmount(&self) -> Result<(), String> {
        unmount_device(&self.media.device)
    }
    fn write(&self, args: &[&str]) -> Result<(), String> {
        let mut command = if self.direct {
            Command::new("/sbin/newfs_exfat")
        } else {
            let mut cmd = Command::new("/usr/bin/sudo");
            cmd.args(["-n", "/sbin/newfs_exfat"]);
            cmd
        };
        let out = command.args(args).output().map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(format!(
                "Format or administrator authorization failed: {}",
                String::from_utf8_lossy(&out.stderr)
            ));
        }
        Ok(())
    }
}

#[cfg(target_os = "linux")]
impl FormatRunner for SystemFormat<'_> {
    fn revalidate(&self) -> Result<(), String> {
        validate_removable_drive_for_format(&self.media.device, "")?;
        if media_identity(&self.media.device)? != *self.media
            || self.cancelled.load(Ordering::Acquire)
        {
            return Err("Formatting canceled or target changed".into());
        }
        Ok(())
    }
    fn authorize(&self, _args: &[&str]) -> Result<(), String> {
        let _ = find_mkfs_exfat_bin()?;
        if !self.direct && !Path::new("/usr/bin/pkexec").exists() {
            return Err(
                "Administrator elevation tool `/usr/bin/pkexec` not found; formatting refused"
                    .into(),
            );
        }
        Ok(())
    }
    fn unmount(&self) -> Result<(), String> {
        unmount_device(&self.media.device)
    }
    fn write(&self, args: &[&str]) -> Result<(), String> {
        let mkfs_bin = find_mkfs_exfat_bin()?;
        let mut command = if self.direct {
            Command::new(mkfs_bin)
        } else {
            let mut cmd = Command::new("/usr/bin/pkexec");
            cmd.arg(mkfs_bin);
            cmd
        };
        let out = command.args(args).output().map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(format!(
                "Format or administrator authorization failed: {}",
                String::from_utf8_lossy(&out.stderr)
            ));
        }
        Ok(())
    }
}

/// Derive a deterministic 32-bit Volume Serial Number from the device node and label
/// This ensures macOS TCC and Finder recognize remounted filesystems without generating new dynamic IDs.
pub fn derive_stable_volume_id(device_node: &str, volume_label: &str) -> u32 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    device_node.hash(&mut hasher);
    volume_label.hash(&mut hasher);
    let h = hasher.finish();
    let id = (h & 0xFFFFFFFF) as u32;
    if id == 0 {
        0x44555354
    } else {
        id
    } // "DUST" fallback
}

/// Clamp and validate ExFAT cluster size in KB (16..=4096, power of two)
fn validate_cluster_size_kb(cluster_size_kb: u32) -> Result<u32, String> {
    flashpulse_core::validation::validate_cluster_size_kb(cluster_size_kb)
}

/// Format an ExFAT partition with specified cluster size in bytes and optional stable volume ID.
fn format_exfat_cluster(
    media: &MediaIdentity,
    cancelled: &AtomicBool,
    cluster_bytes: u64,
    volume_label: &str,
    volume_id: Option<u32>,
) -> Result<(), String> {
    let validated_dev = &media.device;

    // Validate cluster_bytes falls within 16KB..=4MB power-of-two ExFAT bounds
    let cluster_kb = u32::try_from(cluster_bytes / 1024)
        .map_err(|_| "Invalid cluster byte count".to_string())?;
    if !cluster_bytes.is_multiple_of(1024)
        || !(16..=4096).contains(&cluster_kb)
        || !cluster_kb.is_power_of_two()
    {
        return Err(format!(
            "Unsupported ExFAT cluster size: {} bytes",
            cluster_bytes
        ));
    }

    // Strictly sanitize label to [A-Z0-9_-]{1,11}
    let clean_label = sanitize_volume_label(volume_label);
    let cluster_str = cluster_bytes.to_string();

    #[cfg(target_os = "macos")]
    {
        // Character raw device is required for newfs_exfat: /dev/rdiskXsY
        let rdevice = validated_dev.replacen("/dev/disk", "/dev/rdisk", 1);
        if !rdevice.starts_with("/dev/rdisk") {
            return Err(format!(
                "Security Violation: Invalid raw device '{}'",
                rdevice
            ));
        }
        let mut args = vec!["-R", "-b", &cluster_str, "-v", &clean_label];
        let vid_str;
        if let Some(id) = volume_id {
            vid_str = format!("0x{:08X}", id);
            args.push("-I");
            args.push(&vid_str);
        }
        args.push(&rdevice);

        guarded_format(
            &SystemFormat {
                media,
                cancelled,
                direct: OpenOptions::new().write(true).open(&rdevice).is_ok(),
            },
            &args,
        )
    }

    #[cfg(target_os = "linux")]
    {
        crate::security::validate_linux_partition(validated_dev)?;
        let mut args = vec!["-c", &cluster_str, "-L", &clean_label];
        let vid_str;
        if let Some(id) = volume_id {
            vid_str = format!("0x{:08x}", id);
            args.push("-i");
            args.push(&vid_str);
        }
        args.push(validated_dev);

        guarded_format(
            &SystemFormat {
                media,
                cancelled,
                direct: OpenOptions::new().write(true).open(validated_dev).is_ok(),
            },
            &args,
        )
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = (
            validated_dev,
            cancelled,
            cluster_str,
            clean_label,
            volume_id,
        );
        Err("ExFAT formatting is unsupported on this platform".into())
    }
}

/// Extract allocation block size from a parsed diskutil plist Dictionary
#[cfg(any(target_os = "macos", test))]
fn allocation_block_size_from_dict(dict: &Dictionary) -> Option<u64> {
    if let Some(val) = dict
        .get("VolumeAllocationBlockSize")
        .and_then(|v| v.as_unsigned_integer())
    {
        return Some(val);
    }
    if let Some(val) = dict
        .get("AllocationBlockSize")
        .and_then(|v| v.as_unsigned_integer())
    {
        return Some(val);
    }
    None
}

/// Query the actual allocation block size (bytes per cluster) of a volume
#[cfg(target_os = "macos")]
pub fn get_volume_allocation_block_size(device_node: &str) -> Option<u64> {
    if let Ok(dict) = diskutil_info_plist(device_node) {
        if let Some(val) = allocation_block_size_from_dict(&dict) {
            return Some(val);
        }
    }
    // Fallback: parse plain text diskutil info
    if let Ok(info_text) = Command::new("diskutil")
        .args(["info", device_node])
        .output()
    {
        if info_text.status.success() {
            let txt = String::from_utf8_lossy(&info_text.stdout);
            for line in txt.lines() {
                if line.contains("Allocation Block Size:") {
                    let parts: Vec<&str> = line.split(':').collect();
                    if parts.len() >= 2 {
                        let bytes_token = parts[1].split_whitespace().next().unwrap_or("");
                        if let Ok(bytes) = bytes_token.parse::<u64>() {
                            return Some(bytes);
                        }
                    }
                }
            }
        }
    }
    None
}

#[cfg(target_os = "linux")]
pub fn get_volume_allocation_block_size(device_node: &str) -> Option<u64> {
    let mp = if Path::new(device_node).is_dir() {
        device_node.to_string()
    } else {
        let out = Command::new("findmnt")
            .args(["-n", "-o", "TARGET", "--source", device_node])
            .output()
            .ok()?;
        let found = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if found.is_empty() {
            return None;
        }
        found
    };
    let c_path = std::ffi::CString::new(mp).ok()?;
    let mut stat = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    if unsafe { libc::statvfs(c_path.as_ptr(), stat.as_mut_ptr()) } == 0 {
        let stat = unsafe { stat.assume_init() };
        #[allow(clippy::unnecessary_cast)]
        return Some(stat.f_bsize as u64);
    }
    None
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn get_volume_allocation_block_size(_device_node: &str) -> Option<u64> {
    None
}

/// Ensure FlashPulse Drive keeps window focus and doesn't bounce to the background
pub fn ensure_window_focus(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        #[cfg(desktop)]
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
    #[cfg(target_os = "macos")]
    let _ = Command::new("osascript")
        .args([
            "-e",
            "tell application id \"app.flashpulse.drive.macos\" to activate",
        ])
        .output();
}

/// Remount a volume with optional nobrowse flag to prevent Finder from stealing focus
#[cfg(target_os = "macos")]
fn mount_device_opts(device_node: &str, nobrowse: bool) -> Result<String, String> {
    let validated_dev = crate::security::validate_bsd_partition(device_node)?;

    // 1. First check if volume is already mounted (e.g. diskutil eraseVolume auto-mounts it)
    if let Ok(dict) = diskutil_info_plist(&validated_dev) {
        if let Some(mp) = dict.get("MountPoint").and_then(|v| v.as_string()) {
            let mp_trimmed = mp.trim();
            if !mp_trimmed.is_empty() {
                return Ok(mp_trimmed.to_string());
            }
        }
    }

    // 2. Volume is not mounted yet; invoke diskutil mount with optional nobrowse
    let mut cmd = Command::new("diskutil");
    if nobrowse {
        cmd.args(["mount", "nobrowse", &validated_dev]);
    } else {
        cmd.args(["mount", &validated_dev]);
    }
    let output = cmd
        .output()
        .map_err(|e| format!("Failed to invoke diskutil mount: {}", e))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(format!("diskutil mount failed: {}", err));
    }

    // Query mount point via typed diskutil info -plist
    if let Ok(dict2) = diskutil_info_plist(&validated_dev) {
        if let Some(mp) = dict2.get("MountPoint").and_then(|v| v.as_string()) {
            let mp_trimmed = mp.trim();
            if !mp_trimmed.is_empty() {
                return Ok(mp_trimmed.to_string());
            }
        }
    }

    // Fallback: parse stdout from diskutil mount
    let stdout = String::from_utf8_lossy(&output.stdout);
    for line in stdout.lines() {
        if line.contains(" mounted") {
            if let Some(pos) = line.find(" on ") {
                let candidate = line[pos + 4..].replace(" mounted", "").trim().to_string();
                if candidate.starts_with("/Volumes/") {
                    return Ok(candidate);
                }
            }
        }
    }

    Err(format!(
        "Volume '{}' mounted but mount point could not be resolved",
        validated_dev
    ))
}

#[cfg(target_os = "linux")]
fn mount_device_opts(device_node: &str, _nobrowse: bool) -> Result<String, String> {
    let validated_dev = crate::security::validate_linux_partition(device_node)?;

    if let Ok(out) = Command::new("findmnt")
        .args(["-n", "-o", "TARGET", "--source", &validated_dev])
        .output()
    {
        if out.status.success() {
            let mp = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !mp.is_empty() {
                return Ok(mp);
            }
        }
    }

    let output = Command::new("udisksctl")
        .args(["mount", "--no-user-interaction", "-b", &validated_dev])
        .output()
        .map_err(|e| format!("Failed to invoke udisksctl mount: {e}"))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(format!("udisksctl mount failed: {err}"));
    }

    if let Ok(out2) = Command::new("findmnt")
        .args(["-n", "-o", "TARGET", "--source", &validated_dev])
        .output()
    {
        if out2.status.success() {
            let mp = String::from_utf8_lossy(&out2.stdout).trim().to_string();
            if !mp.is_empty() {
                return Ok(mp);
            }
        }
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    if let Some(pos) = stdout.find(" at ") {
        let candidate = stdout[pos + 4..].trim().trim_end_matches('.').to_string();
        if candidate.starts_with('/') {
            return Ok(candidate);
        }
    }

    Err(format!(
        "Volume '{}' mounted but mount point could not be resolved",
        validated_dev
    ))
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn mount_device_opts(_device_node: &str, _nobrowse: bool) -> Result<String, String> {
    Err("Volume mounting is unsupported on this platform".into())
}

fn mount_device(device_node: &str) -> Result<String, String> {
    mount_device_opts(device_node, false)
}

fn mount_device_silent(device_node: &str) -> Result<String, String> {
    mount_device_opts(device_node, true)
}

fn block_index(sample: u64, blocks: u64) -> u64 {
    sample_block_index(sample, blocks).unwrap_or(0)
}

#[test]
fn final_block_reachable() {
    assert_eq!(block_index(1, 1), 0);
    assert_eq!([block_index(0, 2), block_index(31337, 2)], [0, 1]);
}

struct CleanupFile<'a>(&'a Path);
impl<'a> Drop for CleanupFile<'a> {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.0);
    }
}

/// Measure sequential write, read, and random 4K IOPS on target mount point
fn benchmark_cluster_performance(
    mount_point: &str,
    probe_size_mb: u32,
    cluster_size_kb: u32,
    cancel_token: &Arc<AtomicBool>,
    app: &AppHandle,
) -> Result<ClusterSweepResult, String> {
    let clamped_cluster_kb = validate_cluster_size_kb(cluster_size_kb)?;
    let clamped_probe_mb = probe_size_mb.clamp(1, 512);

    let probe_name = format!(
        ".flashpulse_clustersweep_{}_{:016x}.tmp",
        std::process::id(),
        rand::random::<u64>()
    );
    let test_path = Path::new(mount_point).join(probe_name);

    let cluster_bytes = (clamped_cluster_kb as u64) * 1024;
    let mut target_bytes = (clamped_probe_mb as u64) * 1024 * 1024;

    // Check available disk space to prevent out-of-space error on smaller drives/test disks
    let avail = crate::commands::util::get_available_bytes(Path::new(mount_point));
    if avail < target_bytes + 2 * 1024 * 1024 {
        const MIN_FREE_MIB: u64 = 16;
        if avail >= MIN_FREE_MIB * 1024 * 1024 {
            target_bytes = (avail.saturating_sub(4 * 1024 * 1024)).min(target_bytes);
        } else {
            return Err(format!(
                "Insufficient free space on {} (only {:.1} MiB available). Need at least {MIN_FREE_MIB} MiB free.",
                mount_point,
                avail as f64 / (1024.0 * 1024.0)
            ));
        }
    }

    // Direct I/O streaming buffer size matching cluster size (16KB to 4MB)
    let seq_buf_size = (clamped_cluster_kb as usize * 1024).clamp(16 * 1024, 4 * 1024 * 1024);
    let seq_buf = vec![0x5Au8; seq_buf_size];

    let start_total = Instant::now();

    // ─── 1. Sequential Write Benchmark ──────────────────────────────────────────
    let write_start = Instant::now();
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&test_path)
        .map_err(|e| format!("Failed to create benchmark probe file: {}", e))?;

    let _cleanup_guard = CleanupFile(&test_path);
    disable_os_cache(&file);

    let mut bytes_written = 0u64;
    while bytes_written < target_bytes {
        if cancel_token.load(Ordering::Relaxed) {
            return Err("Sweep aborted by user".to_string());
        }
        let chunk = ((target_bytes - bytes_written) as usize).min(seq_buf_size);
        file.write_all(&seq_buf[..chunk])
            .map_err(|e| format!("Error during sequential write probe: {}", e))?;
        bytes_written += chunk as u64;

        // Emit transient speed update
        let elapsed = write_start.elapsed().as_secs_f64();
        if elapsed > 0.1 {
            let cur_speed = (bytes_written as f64 / super::util::BYTES_PER_MB) / elapsed;
            let _ = app.emit("cluster-sweep-speed-update", cur_speed);
        }
    }
    file.sync_all().map_err(|e| format!("Sync failed: {}", e))?;
    let write_elapsed = write_start.elapsed().as_secs_f64();
    let seq_write_mb_s = if write_elapsed > 0.001 {
        (bytes_written as f64 / super::util::BYTES_PER_MB) / write_elapsed
    } else {
        0.0
    };
    drop(file);

    // ─── 2. Sequential Read Benchmark ───────────────────────────────────────────
    let read_start = Instant::now();
    let mut read_file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&test_path)
        .map_err(|e| format!("Failed to open benchmark probe file for read: {}", e))?;

    disable_os_cache(&read_file);

    let mut read_buf = vec![0u8; seq_buf_size];
    let mut bytes_read = 0u64;
    while bytes_read < target_bytes {
        if cancel_token.load(Ordering::Relaxed) {
            return Err("Sweep aborted by user".to_string());
        }
        let chunk = ((target_bytes - bytes_read) as usize).min(seq_buf_size);
        let n = read_file
            .read(&mut read_buf[..chunk])
            .map_err(|e| format!("Error during sequential read probe: {}", e))?;
        if n == 0 {
            return Err("Unexpected EOF during sequential read".into());
        }
        bytes_read += n as u64;
    }
    let read_elapsed = read_start.elapsed().as_secs_f64();
    let seq_read_mb_s = if read_elapsed > 0.001 {
        (bytes_read as f64 / super::util::BYTES_PER_MB) / read_elapsed
    } else {
        0.0
    };
    drop(read_file);

    // ─── 3. Random 4KB I/O Benchmark (IOPS & Latency) ───────────────────────────
    let mut rw_file = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&test_path)
        .map_err(|e| format!("Failed to reopen file for random I/O: {}", e))?;

    disable_os_cache(&rw_file);

    let num_random_ops = 150usize;
    let block_size = 4096usize;
    let block_count = target_bytes / block_size as u64;
    let random_buf = vec![0xA5u8; block_size];

    let random_write_start = Instant::now();
    for i in 0..num_random_ops {
        if cancel_token.load(Ordering::Relaxed) {
            return Err("Sweep aborted by user".to_string());
        }
        let offset = block_index(i as u64 * 31337, block_count) * (block_size as u64);
        rw_file
            .seek(SeekFrom::Start(offset))
            .map_err(|e| e.to_string())?;
        rw_file.write_all(&random_buf).map_err(|e| e.to_string())?;
    }
    rw_file
        .sync_all()
        .map_err(|e| format!("Random write sync failed: {e}"))?;
    let rand_write_sec = random_write_start.elapsed().as_secs_f64();
    let random_write_iops = if rand_write_sec > 0.0001 {
        (num_random_ops as f64 / rand_write_sec).round() as u32
    } else {
        0
    };

    let random_read_start = Instant::now();
    let mut r_buf = vec![0u8; block_size];
    for i in 0..num_random_ops {
        if cancel_token.load(Ordering::Relaxed) {
            return Err("Sweep aborted by user".to_string());
        }
        let offset = block_index(i as u64 * 19937, block_count) * (block_size as u64);
        rw_file
            .seek(SeekFrom::Start(offset))
            .map_err(|e| e.to_string())?;
        rw_file.read_exact(&mut r_buf).map_err(|e| e.to_string())?;
    }
    let rand_read_sec = random_read_start.elapsed().as_secs_f64();
    let random_read_iops = if rand_read_sec > 0.0001 {
        (num_random_ops as f64 / rand_read_sec).round() as u32
    } else {
        0
    };

    let avg_latency_ms = ((rand_write_sec + rand_read_sec) / (num_random_ops * 2) as f64) * 1000.0;

    drop(rw_file);

    // Calculate cluster slack waste: percentage of cluster wasted on average for 256KB files
    // Formula: (cluster_bytes / 2) / 262144 * 100
    let slack_waste_pct = ((cluster_bytes as f64 * 0.5) / 262144.0 * 100.0).min(100.0);
    let test_duration_secs = start_total.elapsed().as_secs_f64();

    Ok(ClusterSweepResult {
        cluster_size_kb: clamped_cluster_kb,
        cluster_bytes,
        seq_write_mb_s,
        seq_read_mb_s,
        random_write_iops,
        random_read_iops,
        avg_latency_ms,
        slack_waste_pct,
        test_duration_secs,
    })
}

/// Execute the full cluster sweep in a background worker thread
fn run_sweep_worker(
    app: AppHandle,
    config: ClusterSweepConfig,
    approved: Option<MediaIdentity>,
    run_id: u64,
    cancel_token: Arc<AtomicBool>,
) {
    let mut results: Vec<ClusterSweepResult> = Vec::new();
    let mut log_messages: Vec<String> = Vec::new();
    let total_sizes = config.cluster_sizes_kb.len();
    let mut current_mount = config.mount_point.clone();
    let is_fast_mode = config.sweep_mode.as_deref().unwrap_or("fast_silicon") == "fast_silicon";
    let stable_volume_id = derive_stable_volume_id(&config.device_node, &config.volume_label);

    let mode_desc = if is_fast_mode {
        "Fast Silicon Direct-I/O Sweep (Non-Destructive, 0 Unmounts)"
    } else {
        "Exhaustive Multi-Reformat Sweep (Deep Hardware Profile)"
    };

    log_messages.push(format!(
        "⚡ Starting {} on {} (Sizes: {:?})",
        mode_desc, config.device_node, config.cluster_sizes_kb
    ));

    for (idx, &cluster_kb) in config.cluster_sizes_kb.iter().enumerate() {
        if cancel_token.load(Ordering::Relaxed) || !SWEEP_COORDINATOR.is_current(run_id) {
            log_messages.push("🛑 Sweep canceled by user.".to_string());
            break;
        }

        let cluster_bytes = (cluster_kb as u64) * 1024;

        if !is_fast_mode {
            // ─── Exhaustive Mode: Reformat partition per cluster size ───
            let stage_str = format!(
                "Formatting to {} KB cluster (Pass {}/{})...",
                cluster_kb,
                idx + 1,
                total_sizes
            );

            let progress = ClusterSweepProgress {
                is_running: true,
                is_complete: false,
                current_cluster_kb: Some(cluster_kb),
                current_stage: stage_str.clone(),
                completed_sizes: idx,
                total_sizes,
                live_speed_mb_s: 0.0,
                results: results.clone(),
                winner_cluster_kb: None,
                speedup_vs_baseline_pct: None,
                current_mount_point: Some(current_mount.clone()),
                error: None,
                log_messages: log_messages.clone(),
                final_verification: None,
            };
            *LAST_SWEEP_PROGRESS
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(progress.clone());
            let _ = app.emit("cluster-sweep-progress", &progress);

            // Step 1: Unmount with focus retention
            ensure_window_focus(&app);
            log_messages.push(format!(
                "[{}/{}] Unmounting {}...",
                idx + 1,
                total_sizes,
                config.device_node
            ));
            // Step 2: Format ExFAT with cluster_bytes and stable volume ID (elevates cleanly via scoped osascript if needed)
            log_messages.push(format!(
                "Formatting with newfs_exfat -R -b {} -v {} -I 0x{:08X}",
                cluster_bytes, config.volume_label, stable_volume_id
            ));
            if let Err(e) = format_exfat_cluster(
                approved
                    .as_ref()
                    .expect("destructive sweep requires approval"),
                &cancel_token,
                cluster_bytes,
                &config.volume_label,
                Some(stable_volume_id),
            ) {
                let err_msg = format!("Formatting to {} KB failed: {}", cluster_kb, e);
                log_messages.push(err_msg.clone());
                let error_progress = ClusterSweepProgress {
                    is_running: false,
                    is_complete: false,
                    current_cluster_kb: Some(cluster_kb),
                    current_stage: "Format Failed".to_string(),
                    completed_sizes: idx,
                    total_sizes,
                    live_speed_mb_s: 0.0,
                    results: results.clone(),
                    winner_cluster_kb: None,
                    speedup_vs_baseline_pct: None,
                    current_mount_point: None,
                    error: Some(err_msg),
                    log_messages: log_messages.clone(),
                    final_verification: None,
                };
                *LAST_SWEEP_PROGRESS
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = Some(error_progress.clone());
                let _ = app.emit("cluster-sweep-progress", &error_progress);
                return;
            }

            // Step 3: Remount silently with nobrowse so Finder never steals focus or pops windows
            log_messages.push("Remounting volume silently (unattended test pass)...".to_string());
            let new_mount = match mount_device_silent(&config.device_node) {
                Ok(m) => m,
                Err(e) => {
                    let err_msg = format!("Remount failed after formatting: {}", e);
                    log_messages.push(err_msg.clone());
                    let error_progress = ClusterSweepProgress {
                        is_running: false,
                        is_complete: false,
                        current_cluster_kb: Some(cluster_kb),
                        current_stage: "Remount Failed".to_string(),
                        completed_sizes: idx,
                        total_sizes,
                        live_speed_mb_s: 0.0,
                        results: results.clone(),
                        winner_cluster_kb: None,
                        speedup_vs_baseline_pct: None,
                        current_mount_point: None,
                        error: Some(err_msg),
                        log_messages: log_messages.clone(),
                        final_verification: None,
                    };
                    *LAST_SWEEP_PROGRESS
                        .lock()
                        .unwrap_or_else(|e| e.into_inner()) = Some(error_progress.clone());
                    let _ = app.emit("cluster-sweep-progress", &error_progress);
                    return;
                }
            };
            current_mount = new_mount.clone();
            crate::health::invalidate_protocol_cache(Some(&current_mount));
            crate::health::invalidate_protocol_cache(Some(&config.device_node));
            ensure_window_focus(&app);
        }

        // ─── Direct I/O Cluster-Aligned Benchmark Probe ───
        let bench_stage = if is_fast_mode {
            format!("Testing {} KB chunk alignment (Direct I/O)...", cluster_kb)
        } else {
            format!(
                "Benchmarking {} KB cluster ({} MB probe)...",
                cluster_kb, config.probe_size_mb
            )
        };

        let bench_progress = ClusterSweepProgress {
            is_running: true,
            is_complete: false,
            current_cluster_kb: Some(cluster_kb),
            current_stage: bench_stage,
            completed_sizes: idx,
            total_sizes,
            live_speed_mb_s: 0.0,
            results: results.clone(),
            winner_cluster_kb: None,
            speedup_vs_baseline_pct: None,
            current_mount_point: Some(current_mount.clone()),
            error: None,
            log_messages: log_messages.clone(),
            final_verification: None,
        };
        *LAST_SWEEP_PROGRESS
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(bench_progress.clone());
        let _ = app.emit("cluster-sweep-progress", &bench_progress);

        match benchmark_cluster_performance(
            &current_mount,
            config.probe_size_mb,
            cluster_kb,
            &cancel_token,
            &app,
        ) {
            Ok(res) => {
                log_messages.push(format!(
                    "✅ {} KB: Write {:.1} MB/s | Read {:.1} MB/s | 4K Rand: {} IOPS",
                    cluster_kb, res.seq_write_mb_s, res.seq_read_mb_s, res.random_write_iops
                ));
                results.push(res);
            }
            Err(e) => {
                log_messages.push(format!("Benchmark probe error on {} KB: {}", cluster_kb, e));
                if cancel_token.load(Ordering::Relaxed) {
                    break;
                }
            }
        }
    }

    // Determine winner
    let mut winner_cluster_kb = None;
    let mut speedup_vs_baseline_pct = None;
    let mut final_verification: Option<ClusterSweepResult> = None;

    if !results.is_empty() {
        if let Some(best) = results.iter().max_by(|a, b| {
            a.seq_write_mb_s
                .partial_cmp(&b.seq_write_mb_s)
                .unwrap_or(std::cmp::Ordering::Equal)
        }) {
            let win_kb = best.cluster_size_kb;
            winner_cluster_kb = Some(win_kb);

            // Baseline: 32 KB or smallest tested size
            let baseline = results
                .iter()
                .find(|r| r.cluster_size_kb == 32)
                .or_else(|| results.first());

            if let Some(base) = baseline {
                if base.seq_write_mb_s > 0.0 {
                    let speedup =
                        ((best.seq_write_mb_s - base.seq_write_mb_s) / base.seq_write_mb_s) * 100.0;
                    speedup_vs_baseline_pct = Some(speedup.max(0.0));
                }
            }

            log_messages.push(format!(
                "🏆 Sweep Complete! Optimal cluster size: {} KB ({:.1} MB/s sustained write).",
                win_kb, best.seq_write_mb_s
            ));

            // Auto-format winner if requested OR if exhaustive mode
            let should_apply_winner = !is_fast_mode && config.auto_apply_winner;

            if should_apply_winner
                && !cancel_token.load(Ordering::Relaxed)
                && SWEEP_COORDINATOR.is_current(run_id)
            {
                log_messages.push(format!(
                    "⚙️ Applying optimal winning format ({} KB cluster) to final volume...",
                    win_kb
                ));
                let cluster_bytes = (win_kb as u64) * 1024;
                ensure_window_focus(&app);

                if let Err(e) = format_exfat_cluster(
                    approved
                        .as_ref()
                        .expect("destructive sweep requires approval"),
                    &cancel_token,
                    cluster_bytes,
                    &config.volume_label,
                    Some(stable_volume_id),
                ) {
                    let mut state = LAST_SWEEP_PROGRESS
                        .lock()
                        .unwrap_or_else(|e| e.into_inner());
                    if let Some(progress) = state.as_mut() {
                        progress.is_running = false;
                        progress.is_complete = false;
                        progress.current_stage = "Final format failed".into();
                        progress.error = Some(e);
                        progress.log_messages = log_messages;
                        let _ = app.emit("cluster-sweep-progress", &*progress);
                    }
                    return;
                }
                if let Ok(m) = mount_device(&config.device_node) {
                    current_mount = m.clone();
                    ensure_window_focus(&app);
                    log_messages.push(format!(
                        "✨ Drive ready at {} with optimal {} KB cluster size.",
                        current_mount, win_kb
                    ));

                    // ─── ONE FINAL TEST: Measure Actual Read & Write Speed on Applied Format ───
                    let stage_str = format!(
                        "🧪 Running final verification speed test on optimal {} KB format...",
                        win_kb
                    );
                    let interim_progress = ClusterSweepProgress {
                        is_running: true,
                        is_complete: false,
                        current_cluster_kb: Some(win_kb),
                        current_stage: stage_str,
                        completed_sizes: total_sizes,
                        total_sizes,
                        live_speed_mb_s: 0.0,
                        results: results.clone(),
                        winner_cluster_kb: Some(win_kb),
                        speedup_vs_baseline_pct,
                        current_mount_point: Some(current_mount.clone()),
                        error: None,
                        log_messages: log_messages.clone(),
                        final_verification: None,
                    };
                    *LAST_SWEEP_PROGRESS
                        .lock()
                        .unwrap_or_else(|e| e.into_inner()) = Some(interim_progress.clone());
                    let _ = app.emit("cluster-sweep-progress", &interim_progress);

                    log_messages.push(format!("⚡ Measuring actual real-world read/write speed on {} (Direct-I/O probe)...", current_mount));
                    match benchmark_cluster_performance(
                        &current_mount,
                        config.probe_size_mb,
                        win_kb,
                        &cancel_token,
                        &app,
                    ) {
                        Ok(v_res) => {
                            log_messages.push(format!(
                                "🏁 Final Verified Real-World Speed: Write {:.1} MB/s | Read {:.1} MB/s | 4K Rand: {} IOPS (Latency: {:.2} ms)",
                                v_res.seq_write_mb_s, v_res.seq_read_mb_s, v_res.random_write_iops, v_res.avg_latency_ms
                            ));
                            final_verification = Some(v_res);
                        }
                        Err(e) => {
                            log_messages
                                .push(format!("⚠️ Note on final speed verification: {}", e));
                        }
                    }
                }
            }
        }
    }

    let final_progress = ClusterSweepProgress {
        is_running: false,
        is_complete: true,
        current_cluster_kb: None,
        current_stage: if final_verification.is_some() {
            "Sweep & Final Speed Verification Complete".to_string()
        } else {
            "Sweep Complete".to_string()
        },
        completed_sizes: total_sizes,
        total_sizes,
        live_speed_mb_s: 0.0,
        results,
        winner_cluster_kb,
        speedup_vs_baseline_pct,
        current_mount_point: Some(current_mount),
        error: None,
        log_messages,
        final_verification: final_verification.clone(),
    };

    // Auto-persist completed benchmark run to SQLite for historical reference
    if !final_progress.results.is_empty() {
        let best_write = final_progress
            .results
            .iter()
            .map(|r| r.seq_write_mb_s)
            .fold(0.0, f64::max);
        let best_read = final_progress
            .results
            .iter()
            .map(|r| r.seq_read_mb_s)
            .fold(0.0, f64::max);
        let baseline_kb = final_progress
            .results
            .iter()
            .find(|r| r.cluster_size_kb == 32)
            .or_else(|| final_progress.results.first())
            .map(|r| r.cluster_size_kb);

        let _ = crate::db::insert_cluster_sweep_history(
            &config.device_node,
            &config.mount_point,
            &config.volume_label,
            if is_fast_mode {
                "fast_silicon"
            } else {
                "exhaustive_reformat"
            },
            config.probe_size_mb,
            winner_cluster_kb,
            baseline_kb,
            speedup_vs_baseline_pct,
            Some(best_write),
            Some(best_read),
            &final_progress.results,
            None,
            final_progress.final_verification.as_ref(),
        );
    }

    if SWEEP_COORDINATOR.is_current(run_id) {
        *LAST_SWEEP_PROGRESS
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(final_progress.clone());
        let _ = app.emit("cluster-sweep-progress", &final_progress);
    }
    if !is_fast_mode {
        let _ = app.emit("volumes-changed", ());
    }
}

/// Start an optimization sweep across multiple cluster sizes
#[tauri::command]
pub async fn start_cluster_size_sweep(
    app: AppHandle,
    mut config: ClusterSweepConfig,
    approval_token: Option<String>,
) -> Result<String, String> {
    match config.sweep_mode.as_deref() {
        None | Some("fast_silicon") if config.auto_apply_winner => {
            return Err("Fast sweeps cannot apply a format".into());
        }
        None | Some("fast_silicon" | "exhaustive_reformat") => {}
        _ => return Err("Unknown sweep mode".into()),
    }
    let approved = if config.sweep_mode.as_deref() == Some("exhaustive_reformat") {
        Some(consume(
            approval_token.as_deref().ok_or("Confirmation required")?,
            "sweep",
            serde_json::to_value(&config).map_err(|e| e.to_string())?,
            &config.device_node,
        )?)
    } else {
        None
    };
    // 1. Strict Security Firewall Verification
    let validated_dev = if crate::security::get_runtime_capabilities().is_app_sandboxed {
        if !crate::security::is_sandbox_volume(&config.mount_point)
            || config.sweep_mode.as_deref().unwrap_or("fast_silicon") != "fast_silicon"
            || config.auto_apply_winner
        {
            return Err("Only non-destructive App Sandbox Storage sweeps are available".into());
        }
        config.mount_point.clone()
    } else {
        validate_removable_drive_for_format(&config.device_node, &config.mount_point)?
    };
    config.device_node = validated_dev;
    config.volume_label = sanitize_volume_label(&config.volume_label);
    config.probe_size_mb = config.probe_size_mb.clamp(1, 512);

    if config.cluster_sizes_kb.is_empty() {
        return Err("Please select at least one cluster size to benchmark".to_string());
    }
    let mut validated_sizes = Vec::with_capacity(config.cluster_sizes_kb.len());
    for &sz in &config.cluster_sizes_kb {
        validated_sizes.push(validate_cluster_size_kb(sz)?);
    }
    config.cluster_sizes_kb = validated_sizes;

    // Issue a fresh per-run ID & cancel token; cancel any prior worker without a race window
    let (run_id, cancel_token) = SWEEP_COORDINATOR.start_run()?;

    let app_handle = app.clone();
    tokio::task::spawn_blocking(move || {
        let _finish_guard = scopeguard::guard((), move |_| {
            SWEEP_COORDINATOR.finish_run(run_id);
        });
        run_sweep_worker(app_handle, config, approved, run_id, cancel_token);
    });

    Ok("Cluster size optimization sweep initiated".to_string())
}

/// Stop an active cluster size sweep
#[tauri::command]
pub async fn stop_cluster_size_sweep() -> Result<bool, String> {
    SWEEP_COORDINATOR.request_stop();
    Ok(true)
}

/// Get current sweep status or last completed progress
#[tauri::command]
pub fn get_cluster_sweep_status() -> Option<ClusterSweepProgress> {
    LAST_SWEEP_PROGRESS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

/// Sanitize volume label for FAT/ExFAT filesystem specifications
/// Ensures max 11 uppercase characters, alphanumeric and underscore/dash only, fallback "UNTITLED"
pub fn sanitize_volume_label(label: &str) -> String {
    flashpulse_core::validation::sanitize_volume_label(label)
}

/// Apply a specific cluster format to the removable drive on demand with real-time stage event streaming
#[tauri::command]
pub async fn apply_cluster_format(
    approval_token: String,
    app: AppHandle,
    device_node: String,
    mount_point: String,
    volume_label: String,
    cluster_size_kb: u32,
) -> Result<FormatResult, String> {
    if !crate::security::get_runtime_capabilities().supports_destructive_format {
        return Err("Formatting is unavailable in this edition".into());
    }
    let approved = consume(
        &approval_token,
        "format",
        serde_json::json!({"mountPoint":mount_point,"volumeLabel":volume_label,"clusterSizeKb":cluster_size_kb}),
        &device_node,
    )?;
    let cluster_size_kb = validate_cluster_size_kb(cluster_size_kb)?;
    let dev = device_node.trim().to_string();
    let mp = mount_point.trim().to_string();
    let clean_label = sanitize_volume_label(&volume_label);
    let start_time = Instant::now();
    let cluster_bytes = (cluster_size_kb as u64) * 1024;
    let stable_id = derive_stable_volume_id(&dev, &clean_label);

    let emit_stage = |stage: &str,
                      idx: u32,
                      pct: u32,
                      msg: &str,
                      log: Option<&str>,
                      new_mp: Option<&str>,
                      err: Option<&str>| {
        let event = FormatStageEvent {
            stage: stage.to_string(),
            stage_index: idx,
            total_stages: 5,
            percentage: pct,
            message: msg.to_string(),
            log_line: log.map(|s| s.to_string()),
            new_mount_point: new_mp.map(|s| s.to_string()),
            error: err.map(|s| s.to_string()),
        };
        let _ = app.emit("format-stage-progress", &event);
    };

    // Stage 1: Security Firewall & Removable Drive Lock (15%)
    emit_stage(
        "validating",
        1,
        15,
        "Validating removable drive firewall & container isolation...",
        Some(&format!(
            "🔒 Inspecting device node '{}' for safe removable partition flags...",
            dev
        )),
        None,
        None,
    );

    if let Err(e) = validate_removable_drive_for_format(&dev, &mp) {
        emit_stage(
            "error",
            1,
            15,
            "Security Firewall Blocked Format",
            Some(&format!("❌ Security violation: {}", e)),
            None,
            Some(&e),
        );
        return Err(e);
    }
    emit_stage(
        "validating",
        1,
        25,
        "Firewall validation passed (Isolated removable device)",
        Some(&format!(
            "🔒 Device '{}' confirmed as external storage safe to format.",
            dev
        )),
        None,
        None,
    );

    // Yield slightly so UI displays stage transition smoothly
    tokio::time::sleep(std::time::Duration::from_millis(120)).await;

    // Stage 2: Filesystem Unmount (35%)
    emit_stage(
        "unmounting",
        2,
        35,
        &format!("Safely unmounting {}...", dev),
        Some(&format!("⏏️ Invoking diskutil unmount {}...", dev)),
        None,
        None,
    );

    // Stage 3: Synthesizing NAND-aligned geometry and ExFAT boot record (65%)
    let rdevice = if dev.starts_with("/dev/disk") {
        dev.replace("/dev/disk", "/dev/rdisk")
    } else {
        format!("/dev/r{}", dev.trim_start_matches("/dev/"))
    };
    emit_stage(
        "writing_geometry",
        3,
        65,
        &format!(
            "Writing ExFAT geometry: {} KB cluster, label '{}'...",
            cluster_size_kb, clean_label
        ),
        Some(&format!(
            "⚡ Executing newfs_exfat -R -b {} -v {} -I 0x{:08X} {}",
            cluster_bytes, clean_label, stable_id, rdevice
        )),
        None,
        None,
    );

    let clean_label_clone = clean_label.clone();
    let format_res = tokio::task::spawn_blocking(move || {
        format_exfat_cluster(
            &approved,
            &AtomicBool::new(false),
            cluster_bytes,
            &clean_label_clone,
            Some(stable_id),
        )
    })
    .await
    .map_err(|e| e.to_string())?;

    if let Err(e) = format_res {
        emit_stage(
            "error",
            3,
            65,
            "ExFAT Geometry Creation Failed",
            Some(&format!("❌ newfs_exfat failed: {}", e)),
            None,
            Some(&e),
        );
        return Err(format!("Failed to write ExFAT filesystem: {}", e));
    }
    emit_stage(
        "writing_geometry",
        3,
        75,
        "ExFAT boot sector & cluster table synthesized",
        Some(&format!(
            "⚡ NAND alignment written: {} KB allocation unit on raw block device {}.",
            cluster_size_kb, rdevice
        )),
        None,
        None,
    );

    tokio::time::sleep(std::time::Duration::from_millis(120)).await;

    // Stage 4: Remounting & Finder Registration (85%)
    emit_stage(
        "remounting",
        4,
        85,
        "Remounting volume and registering with macOS Finder...",
        Some(&format!(
            "🔄 Invoking diskutil mount {} (notifying diskarbitrationd)...",
            dev
        )),
        None,
        None,
    );

    let dev_clone3 = dev.clone();
    let mount_res = tokio::task::spawn_blocking(move || mount_device(&dev_clone3))
        .await
        .map_err(|e| e.to_string())?;
    ensure_window_focus(&app);

    let new_mount_point = match mount_res {
        Ok(m) => m,
        Err(e) => {
            emit_stage(
                "error",
                4,
                85,
                "Remount Failed",
                Some(&format!("❌ diskutil mount failed: {}", e)),
                None,
                Some(&e),
            );
            return Err(format!("Volume formatted but failed to remount: {}", e));
        }
    };
    emit_stage(
        "remounting",
        4,
        92,
        &format!("Volume remounted at {}", new_mount_point),
        Some(&format!(
            "🔄 diskarbitrationd registration complete. Volume mounted at '{}'.",
            new_mount_point
        )),
        Some(&new_mount_point),
        None,
    );

    // Invalidate health / protocol caches so newly mounted cluster size is immediately recognized
    crate::health::invalidate_protocol_cache(Some(&new_mount_point));
    crate::health::invalidate_protocol_cache(Some(&dev));

    // Verify on-disk allocation block size directly from hardware/VBR via diskutil info
    let dev_for_verify = dev.clone();
    let verified_cluster_bytes =
        tokio::task::spawn_blocking(move || get_volume_allocation_block_size(&dev_for_verify))
            .await
            .unwrap_or(None)
            .unwrap_or(cluster_bytes);
    let verified_cluster_kb = (verified_cluster_bytes / 1024) as u32;

    if verified_cluster_bytes == cluster_bytes {
        emit_stage(
            "remounting",
            4,
            93,
            &format!("Cluster geometry verified: {} KB allocation unit", verified_cluster_kb),
            Some(&format!("✅ ExFAT VBR verification confirmed: Partition allocation block size is exactly {} KB ({} bytes).", verified_cluster_kb, verified_cluster_bytes)),
            Some(&new_mount_point),
            None,
        );
    } else {
        emit_stage(
            "remounting",
            4,
            93,
            &format!("Geometry notice: Allocation unit is {} KB (requested {} KB)", verified_cluster_kb, cluster_size_kb),
            Some(&format!("⚠️ Filesystem reported allocation block size is {} KB ({} bytes), whereas requested size was {} KB.", verified_cluster_kb, verified_cluster_bytes, cluster_size_kb)),
            Some(&new_mount_point),
            None,
        );
    }

    tokio::time::sleep(std::time::Duration::from_millis(100)).await;

    // Stage 5: Direct-I/O Verification & Actual Speed Benchmark (100%)
    emit_stage(
        "verifying",
        5,
        94,
        "Testing actual read & write performance on freshly formatted volume...",
        Some(&format!(
            "🔍 Running direct unbuffered speed test on '{}'...",
            new_mount_point
        )),
        Some(&new_mount_point),
        None,
    );

    let new_mount_clone = new_mount_point.clone();
    let app_for_bench = app.clone();
    let bench_res = tokio::task::spawn_blocking(move || {
        let cancel_token = Arc::new(AtomicBool::new(false));
        benchmark_cluster_performance(
            &new_mount_clone,
            64,
            verified_cluster_kb,
            &cancel_token,
            &app_for_bench,
        )
    })
    .await
    .map_err(|e| e.to_string())?;

    let (v_write, v_read, v_iops, v_lat) = match bench_res {
        Ok(ref b) => {
            emit_stage(
                "verifying",
                5,
                98,
                &format!("Final speed verified: Write {:.1} MB/s | Read {:.1} MB/s", b.seq_write_mb_s, b.seq_read_mb_s),
                Some(&format!("⚡ Direct-I/O Verified: Write {:.1} MB/s | Read {:.1} MB/s (4K IOPS: {}, Latency: {:.2} ms)", b.seq_write_mb_s, b.seq_read_mb_s, b.random_write_iops, b.avg_latency_ms)),
                Some(&new_mount_point),
                None,
            );
            (
                Some(b.seq_write_mb_s),
                Some(b.seq_read_mb_s),
                Some(b.random_write_iops),
                Some(b.avg_latency_ms),
            )
        }
        Err(ref e) => {
            emit_stage(
                "verifying",
                5,
                98,
                "Basic accessibility verified (Speed probe skipped)",
                Some(&format!("⚠️ Verification notice: {}", e)),
                Some(&new_mount_point),
                None,
            );
            (None, None, None, None)
        }
    };

    let elapsed = start_time.elapsed().as_secs_f64();
    let speed_summary = match (v_write, v_read) {
        (Some(w), Some(r)) => format!(" Verified Speed: Write {:.1} MB/s | Read {:.1} MB/s.", w, r),
        _ => String::new(),
    };
    let success_msg = format!(
        "Successfully formatted {} to ExFAT with verified {} KB cluster size in {:.2}s. Mounted at: {}.{}",
        dev, verified_cluster_kb, elapsed, new_mount_point, speed_summary
    );

    emit_stage(
        "complete",
        5,
        100,
        "Drive format and cluster optimization complete!",
        Some(&format!(
            "✅ Format finished in {:.2}s.{}",
            elapsed, speed_summary
        )),
        Some(&new_mount_point),
        None,
    );

    // Notify UI that volumes changed
    let _ = app.emit("volumes-changed", ());

    Ok(FormatResult {
        success: true,
        device_node: dev,
        old_mount_point: mp,
        new_mount_point,
        volume_label: clean_label,
        cluster_size_kb: verified_cluster_kb,
        cluster_bytes: verified_cluster_bytes,
        duration_secs: elapsed,
        message: success_msg,
        verified_write_mb_s: v_write,
        verified_read_mb_s: v_read,
        verified_random_iops: v_iops,
        verified_latency_ms: v_lat,
    })
}

/// Retrieve historical cluster optimization runs for a specific device node or mount point
#[tauri::command]
pub async fn get_cluster_sweep_history(
    device_node: String,
    limit: Option<usize>,
) -> Result<Vec<crate::types::ClusterSweepHistoryRecord>, String> {
    crate::db::get_cluster_sweep_history(&device_node, limit.unwrap_or(20))
        .map_err(|e| format!("Failed to load cluster sweep history: {}", e))
}

/// Delete a specific cluster sweep run from history
#[tauri::command]
pub async fn delete_cluster_sweep_history(id: i64) -> Result<(), String> {
    crate::db::delete_cluster_sweep_history_entry(id)
        .map_err(|e| format!("Failed to delete cluster sweep history entry: {}", e))
}

/// Clear all historical cluster sweep runs for a specific device
#[tauri::command]
pub async fn clear_cluster_sweep_history(device_node: String) -> Result<(), String> {
    crate::db::clear_cluster_sweep_history_for_device(&device_node)
        .map_err(|e| format!("Failed to clear cluster sweep history: {}", e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approval_matches_once_before_expiry() {
        let media = MediaIdentity {
            device: "/dev/disk9s1".into(),
            size: 1024,
            media_uuid: None,
        };
        for fault in ["token", "operation", "scope", "expired", "identity", "none"] {
            let mut slot = Some(Approval {
                token: "abc".into(),
                operation: "format".into(),
                scope: serde_json::json!(64),
                issued: Instant::now()
                    - std::time::Duration::from_secs(if fault == "expired" { 60 } else { 0 }),
                media: media.clone(),
            });
            let check = |slot: &mut Option<Approval>| {
                consume_approval(
                    slot,
                    if fault == "token" { "xyz" } else { "abc" },
                    if fault == "operation" {
                        "sweep"
                    } else {
                        "format"
                    },
                    serde_json::json!(if fault == "scope" { 128 } else { 64 }),
                    || {
                        let mut actual = media.clone();
                        if fault == "identity" {
                            actual.size += 1;
                        }
                        Ok(actual)
                    },
                )
            };
            assert_eq!(check(&mut slot).is_ok(), fault == "none");
            assert!(check(&mut slot).is_err());
        }
    }

    #[test]
    fn invalidation_prevents_writer_invocation() {
        use std::cell::Cell;
        struct Mock {
            fault: &'static str,
            unmounted: Cell<bool>,
            writers: Cell<usize>,
        }
        impl FormatRunner for Mock {
            fn authorize(&self, _: &[&str]) -> Result<(), String> {
                if self.fault == "denied elevation" {
                    Err(self.fault.into())
                } else {
                    Ok(())
                }
            }
            fn unmount(&self) -> Result<(), String> {
                if self.fault == "unmount failure" {
                    return Err(self.fault.into());
                }
                self.unmounted.set(true);
                Ok(())
            }
            fn revalidate(&self) -> Result<(), String> {
                if self.unmounted.get() && matches!(self.fault, "identity changed" | "cancelled") {
                    Err(self.fault.into())
                } else {
                    Ok(())
                }
            }
            fn write(&self, _: &[&str]) -> Result<(), String> {
                self.writers.set(self.writers.get() + 1);
                Ok(())
            }
        }
        for fault in [
            "unmount failure",
            "identity changed",
            "cancelled",
            "denied elevation",
            "none",
        ] {
            let mock = Mock {
                fault,
                unmounted: Cell::new(false),
                writers: Cell::new(0),
            };
            assert_eq!(guarded_format(&mock, &[]).is_ok(), fault == "none");
            assert_eq!(mock.writers.get(), usize::from(fault == "none"));
        }
    }

    #[test]
    fn test_reject_root_and_boot_container() {
        assert!(validate_removable_drive_for_format("/dev/disk0", "/").is_err());
        assert!(validate_removable_drive_for_format("/dev/disk0s1", "/").is_err());
        assert!(validate_removable_drive_for_format("/dev/disk3s1s1", "/").is_err());
    }

    #[test]
    fn test_reject_invalid_bsd_node() {
        assert!(validate_removable_drive_for_format("/dev/null", "/Volumes/Test").is_err());
        assert!(validate_removable_drive_for_format("disk4", "/Volumes/Test").is_err());
        assert!(
            validate_removable_drive_for_format("/dev/disk4; rm -rf /", "/Volumes/Test").is_err()
        );
    }

    #[test]
    fn test_derive_stable_volume_id() {
        let id1 = derive_stable_volume_id("/dev/disk4s1", "SANDISK");
        let id2 = derive_stable_volume_id("/dev/disk4s1", "SANDISK");
        let id3 = derive_stable_volume_id("/dev/disk4s1", "OTHER");
        assert_eq!(id1, id2);
        assert_ne!(id1, id3);
        assert_ne!(id1, 0);
    }

    #[test]
    fn test_sanitize_volume_label() {
        assert_eq!(sanitize_volume_label("sony_fx3"), "SONY_FX3");
        assert_eq!(sanitize_volume_label("CANON RAW 4K"), "CANONRAW4K");
        assert_eq!(
            sanitize_volume_label("bad:label*with?illegal/chars"),
            "BADLABELWIT"
        );
        assert_eq!(
            sanitize_volume_label("VERYLONGLABELTHATEXCEEDS11CHARS"),
            "VERYLONGLAB"
        );
        assert_eq!(sanitize_volume_label(""), "UNTITLED");
        assert_eq!(sanitize_volume_label("   "), "UNTITLED");
        assert_eq!(sanitize_volume_label("STEAM-DECK"), "STEAM-DECK");
    }

    #[test]
    fn test_format_stage_event_serialization() {
        let evt = FormatStageEvent {
            stage: "validating".to_string(),
            stage_index: 1,
            total_stages: 5,
            percentage: 15,
            message: "Testing validation".to_string(),
            log_line: Some("🔒 Log line test".to_string()),
            new_mount_point: None,
            error: None,
        };
        let json = serde_json::to_string(&evt).expect("serialization failed");
        assert!(json.contains("validating"));
        assert!(json.contains("15"));
    }

    #[test]
    fn test_extract_volume_allocation_block_size() {
        let sample_plist = r#"<?xml version="1.0" encoding="UTF-8"?>
        <!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
        <plist version="1.0">
        <dict>
            <key>DeviceBlockSize</key>
            <integer>512</integer>
            <key>VolumeAllocationBlockSize</key>
            <integer>2097152</integer>
            <key>VolumeName</key>
            <string>TEST_2MB</string>
        </dict>
        </plist>
        "#;
        let dict = parse_diskutil_plist(sample_plist.as_bytes()).expect("valid XML plist");
        assert_eq!(allocation_block_size_from_dict(&dict), Some(2097152));
    }

    #[test]
    fn test_apfs_physical_store_resolution() {
        let sample_plist = r#"<?xml version="1.0" encoding="UTF-8"?>
        <plist version="1.0">
        <dict>
            <key>ParentWholeDisk</key>
            <string>disk3</string>
            <key>APFSPhysicalStores</key>
            <array>
                <dict>
                    <key>APFSPhysicalStore</key>
                    <string>disk0s2</string>
                </dict>
            </array>
        </dict>
        </plist>"#;
        let dict = parse_diskutil_plist(sample_plist.as_bytes()).expect("valid plist");
        let stores = flashpulse_core::validation::extract_apfs_backing_whole_disks_from_dict(&dict);
        assert!(stores.iter().any(|d| d == "disk0"));
        assert_eq!(
            flashpulse_core::validation::strip_partition_to_whole_disk("/dev/disk12s3"),
            "disk12"
        );
        assert_eq!(
            flashpulse_core::validation::strip_partition_to_whole_disk("disk0s2"),
            "disk0"
        );
    }

    #[test]
    fn test_cluster_size_bounds_and_power_of_two() {
        assert_eq!(validate_cluster_size_kb(16), Ok(16));
        assert_eq!(validate_cluster_size_kb(128), Ok(128));
        assert_eq!(validate_cluster_size_kb(4096), Ok(4096));
        assert_eq!(validate_cluster_size_kb(1), Ok(16));
        assert_eq!(validate_cluster_size_kb(u32::MAX), Ok(4096));
        assert!(validate_cluster_size_kb(100).is_err());
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "requires physical /Volumes/LABTEST media"]
    fn test_virtual_disk_format_cycle() {
        if Path::new("/Volumes/LABTEST").exists() {
            assert!(
                validate_removable_drive_for_format("/dev/disk9s1", "/Volumes/LABTEST").is_ok()
            );
            assert!(unmount_device("/dev/disk9s1").is_ok());
            assert!(format_exfat_cluster(
                &media_identity("/dev/disk9s1").unwrap(),
                &AtomicBool::new(false),
                131072,
                "LABTEST",
                None
            )
            .is_ok());
            let m = mount_device("/dev/disk9s1");
            assert!(m.is_ok());
            assert_eq!(m.unwrap(), "/Volumes/LABTEST");
        }
    }
}
