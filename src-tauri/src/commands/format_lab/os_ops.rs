// Platform-specific formatting, unmount/mount, plist, and media-identity adapters.

use flashpulse_core::approval_fsm::{guarded_format, FormatRunner, MediaIdentity};
#[cfg(any(target_os = "macos", test))]
use plist::Dictionary;
#[cfg(any(target_os = "macos", target_os = "linux"))]
use std::fs::OpenOptions;
#[cfg(any(target_os = "macos", test))]
use std::io::Cursor;
#[cfg(target_os = "linux")]
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager};

/// Parse raw XML plist bytes into a typed plist Dictionary
#[cfg(any(target_os = "macos", test))]
pub(super) fn parse_diskutil_plist(bytes: &[u8]) -> Result<Dictionary, String> {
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
pub(super) fn diskutil_info_plist(target: &str) -> Result<Dictionary, String> {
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

#[cfg(target_os = "macos")]
pub(super) fn media_identity(device: &str) -> Result<MediaIdentity, String> {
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
pub(super) fn media_identity(device: &str) -> Result<MediaIdentity, String> {
    use flashpulse_core::os_traits::{
        extract_linux_media_identity_from_lsblk, LinuxDiskCommandRunner,
        SystemLinuxDiskCommandRunner,
    };
    let bytes = SystemLinuxDiskCommandRunner.lsblk_json()?;
    extract_linux_media_identity_from_lsblk(&bytes, device)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub(super) fn media_identity(_device: &str) -> Result<MediaIdentity, String> {
    Err("Media identity inspection is unsupported on this platform".into())
}

#[cfg(target_os = "macos")]
pub(super) fn unmount_device(device_node: &str) -> Result<(), String> {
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
pub(super) fn unmount_device(device_node: &str) -> Result<(), String> {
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
pub(super) fn unmount_device(_device_node: &str) -> Result<(), String> {
    Err("Unmount is unsupported on this platform".into())
}

#[cfg(target_os = "linux")]
pub(super) fn find_mkfs_exfat_bin() -> Result<&'static str, String> {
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

/// Clamp and validate ExFAT cluster size in KB (16..=4096, power of two)
pub(super) fn validate_cluster_size_kb(cluster_size_kb: u32) -> Result<u32, String> {
    flashpulse_core::validation::validate_cluster_size_kb(cluster_size_kb)
}

/// Format an ExFAT partition with specified cluster size in bytes and optional stable volume ID.
pub(super) fn format_exfat_cluster(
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
    let clean_label = super::sanitize_volume_label(volume_label);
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
pub(super) fn allocation_block_size_from_dict(dict: &Dictionary) -> Option<u64> {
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
    rustix::fs::statvfs(mp.as_str())
        .ok()
        .map(|stat| stat.f_bsize)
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
pub(super) fn mount_device_opts(device_node: &str, nobrowse: bool) -> Result<String, String> {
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
pub(super) fn mount_device_opts(device_node: &str, _nobrowse: bool) -> Result<String, String> {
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
pub(super) fn mount_device_opts(_device_node: &str, _nobrowse: bool) -> Result<String, String> {
    Err("Volume mounting is unsupported on this platform".into())
}

pub(super) fn mount_device(device_node: &str) -> Result<String, String> {
    mount_device_opts(device_node, false)
}

pub(super) fn mount_device_silent(device_node: &str) -> Result<String, String> {
    mount_device_opts(device_node, true)
}
