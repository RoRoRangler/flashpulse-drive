// Physical disk resolution, plist parsing, and volume protocol inspection.

use crate::types::VolumeKind;
use std::process::Command;

/// Resolve a volume mount point or partition device to its underlying physical disk
#[cfg(target_os = "macos")]
pub fn resolve_physical_disk(path_or_dev: &str) -> String {
    let output = Command::new("diskutil")
        .args(["info", path_or_dev])
        .output();

    let text = match output {
        Ok(out) => String::from_utf8_lossy(&out.stdout).to_string(),
        Err(_) => return path_or_dev.to_string(),
    };

    // Check for APFS physical store
    for line in text.lines() {
        if line.contains("APFS Physical Store") {
            if let Some(store) = line.split(':').nth(1) {
                let trimmed = store.trim();
                let store_out = Command::new("diskutil").args(["info", trimmed]).output();
                if let Ok(so) = store_out {
                    let stext = String::from_utf8_lossy(&so.stdout);
                    for sline in stext.lines() {
                        if sline.contains("Part of Whole:") {
                            if let Some(parent) = sline.split(':').nth(1) {
                                return format!("/dev/{}", parent.trim());
                            }
                        }
                    }
                }
                return format!("/dev/{}", trimmed);
            }
        }
    }

    for line in text.lines() {
        if line.contains("Part of Whole:") {
            if let Some(parent) = line.split(':').nth(1) {
                let p = parent.trim();
                return format!("/dev/{}", p);
            }
        }
    }

    path_or_dev.to_string()
}

#[cfg(target_os = "linux")]
pub fn resolve_physical_disk(path_or_dev: &str) -> String {
    let dev_path = if path_or_dev.starts_with("/dev/") {
        path_or_dev.to_string()
    } else if let Ok(out) = Command::new("findmnt")
        .args(["-n", "-o", "SOURCE", "--target", path_or_dev])
        .output()
    {
        let raw = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let clean = raw.split('[').next().unwrap_or(&raw).trim().to_string();
        if clean.is_empty() {
            return path_or_dev.to_string();
        }
        clean
    } else {
        return path_or_dev.to_string();
    };

    if let Ok(out) = Command::new("lsblk")
        .args(["-no", "PKNAME", &dev_path])
        .output()
    {
        if out.status.success() {
            if let Some(pk) = String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty())
            {
                let whole = flashpulse_core::validation::strip_linux_partition_to_whole_disk(pk);
                if !whole.is_empty() {
                    return format!("/dev/{whole}");
                }
            }
        }
    }

    let whole = flashpulse_core::validation::strip_linux_partition_to_whole_disk(&dev_path);
    if whole.is_empty() {
        dev_path
    } else {
        format!("/dev/{whole}")
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn resolve_physical_disk(path_or_dev: &str) -> String {
    path_or_dev.to_string()
}

#[cfg(any(target_os = "macos", test))]
pub(super) fn parse_plist_dict(plist: &str) -> Option<plist::Dictionary> {
    plist::Value::from_reader_xml(plist.as_bytes())
        .ok()
        .and_then(|v| v.into_dictionary())
}

#[cfg(any(target_os = "macos", test))]
pub fn extract_plist_string(plist: &str, key: &str) -> Option<String> {
    let dict = parse_plist_dict(plist)?;
    dict.get(key)
        .and_then(|v| v.as_string())
        .map(|s| s.trim().to_string())
}

#[cfg(any(target_os = "macos", test))]
pub fn extract_plist_integer(plist: &str, key: &str) -> Option<u64> {
    let dict = parse_plist_dict(plist)?;
    dict.get(key).and_then(|v| v.as_unsigned_integer())
}

#[cfg(any(target_os = "macos", test))]
pub(super) fn extract_plist_bool(plist: &str, key: &str) -> Option<bool> {
    let dict = parse_plist_dict(plist)?;
    dict.get(key).and_then(|v| v.as_boolean())
}

/// Check if host is Apple Silicon (macOS arm64)
pub fn is_apple_silicon_host() -> bool {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        true
    }
    #[cfg(all(target_os = "macos", not(target_arch = "aarch64")))]
    {
        if let Ok(out) = Command::new("sysctl")
            .args(["-n", "machdep.cpu.brand_string"])
            .output()
        {
            let brand = String::from_utf8_lossy(&out.stdout);
            brand.contains("Apple")
        } else {
            false
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

pub type VolumeProtocolInfo = (
    Option<String>,
    Option<String>,
    VolumeKind,
    Option<String>,
    Option<u64>,
);

static PROTOCOL_CACHE: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, VolumeProtocolInfo>>,
> = std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));

/// Invalidate the volume protocol cache for a specific mount point or all mount points
pub fn invalidate_protocol_cache(mount_point: Option<&str>) {
    if let Ok(mut cache) = PROTOCOL_CACHE.lock() {
        if let Some(mp) = mount_point {
            cache.remove(mp);
        } else {
            cache.clear();
        }
    }
}

/// Inspect an Apple volume's bus protocol, media name, kind, device node, and allocation block size
#[cfg(target_os = "macos")]
pub fn inspect_volume_protocol(mount_point: &str) -> VolumeProtocolInfo {
    if let Ok(cache) = PROTOCOL_CACHE.lock() {
        if let Some(cached) = cache.get(mount_point) {
            return cached.clone();
        }
    }

    if mount_point.contains("TimeMachine") || mount_point.starts_with("/Volumes/.timemachine") {
        return (None, None, VolumeKind::TimeMachine, None, None);
    }

    let is_internal_root = mount_point == "/" || mount_point.starts_with("/System");

    let output = Command::new("diskutil")
        .args(["info", "-plist", mount_point])
        .output();

    if let Ok(out) = output {
        if out.status.success() {
            let plist_str = String::from_utf8_lossy(&out.stdout);
            let bus_protocol = extract_plist_string(&plist_str, "BusProtocol");
            let media_name = extract_plist_string(&plist_str, "MediaName")
                .or_else(|| extract_plist_string(&plist_str, "DeviceModel"))
                .or_else(|| extract_plist_string(&plist_str, "IORegistryEntryName"));
            let device_node = extract_plist_string(&plist_str, "DeviceNode");
            let alloc_block_size = extract_plist_integer(&plist_str, "VolumeAllocationBlockSize")
                .or_else(|| extract_plist_integer(&plist_str, "AllocationBlockSize"));

            if is_internal_root {
                let resolved_bus = bus_protocol.or_else(|| {
                    if is_apple_silicon_host() {
                        Some("Apple Fabric".into())
                    } else {
                        Some("PCI-Express".into())
                    }
                });
                let resolved_media = media_name.unwrap_or_else(|| {
                    if is_apple_silicon_host() {
                        "Apple Silicon Internal Storage".into()
                    } else {
                        "Intel Mac Internal Storage".into()
                    }
                });
                return (
                    resolved_bus,
                    Some(resolved_media),
                    VolumeKind::Internal,
                    Some("/dev/disk0".into()),
                    alloc_block_size.or(Some(4096)),
                );
            }

            let kind = match bus_protocol.as_deref() {
                Some("Secure Digital") => VolumeKind::SdCard,
                Some("USB") => VolumeKind::Usb,
                Some("PCI-Express") | Some("Thunderbolt") => VolumeKind::ExternalSsd,
                _ => {
                    let m_name = media_name.as_deref().unwrap_or("");
                    if m_name.contains("SDXC") || m_name.contains("SD Card") {
                        VolumeKind::SdCard
                    } else if bus_protocol.as_deref() == Some("USB") {
                        VolumeKind::Usb
                    } else {
                        VolumeKind::External
                    }
                }
            };
            let res = (
                bus_protocol,
                media_name,
                kind,
                device_node,
                alloc_block_size,
            );
            if let Ok(mut cache) = PROTOCOL_CACHE.lock() {
                cache.insert(mount_point.to_string(), res.clone());
            }
            return res;
        }
    }

    let fallback_res = if is_internal_root {
        let bus = if is_apple_silicon_host() {
            "Apple Fabric"
        } else {
            "PCI-Express"
        };
        let media = if is_apple_silicon_host() {
            "Apple Silicon Internal Storage"
        } else {
            "Intel Mac Internal Storage"
        };
        (
            Some(bus.into()),
            Some(media.into()),
            VolumeKind::Internal,
            Some("/dev/disk0".into()),
            Some(4096),
        )
    } else {
        (None, None, VolumeKind::External, None, None)
    };

    if let Ok(mut cache) = PROTOCOL_CACHE.lock() {
        cache.insert(mount_point.to_string(), fallback_res.clone());
    }
    fallback_res
}

#[cfg(target_os = "linux")]
pub fn inspect_volume_protocol(mount_point: &str) -> VolumeProtocolInfo {
    if let Ok(cache) = PROTOCOL_CACHE.lock() {
        if let Some(cached) = cache.get(mount_point) {
            return cached.clone();
        }
    }

    let is_internal_root = mount_point == "/";
    let source_dev = Command::new("findmnt")
        .args(["-n", "-o", "SOURCE", "--target", mount_point])
        .output()
        .ok()
        .and_then(|o| {
            if o.status.success() {
                let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                let clean = s.split('[').next().unwrap_or(&s).trim().to_string();
                if clean.starts_with("/dev/") {
                    Some(clean)
                } else {
                    None
                }
            } else {
                None
            }
        });

    let physical = source_dev
        .as_deref()
        .map(resolve_physical_disk)
        .filter(|d| d.starts_with("/dev/"));

    let mut bus_protocol = None;
    let mut media_name = None;
    let mut is_removable = false;

    if let Some(ref phys) = physical {
        let short = phys.trim_start_matches("/dev/");
        if let Ok(model) = std::fs::read_to_string(format!("/sys/block/{short}/device/model")) {
            let m = model.trim().to_string();
            if !m.is_empty() {
                media_name = Some(m);
            }
        }
        if let Ok(rem) = std::fs::read_to_string(format!("/sys/block/{short}/removable")) {
            is_removable = rem.trim() == "1";
        }
        if let Ok(out) = Command::new("lsblk")
            .args(["-J", "-b", "-o", "NAME,TRAN,RM,HOTPLUG,MODEL", phys])
            .output()
        {
            if let Ok(devs) = flashpulse_core::os_traits::parse_lsblk_blockdevices(&out.stdout) {
                if let Some(d) = devs.first() {
                    bus_protocol = d.tran.clone();
                    if media_name.is_none() {
                        media_name = d.model.clone();
                    }
                    is_removable = is_removable || d.rm || d.hotplug;
                }
            }
        }
        if bus_protocol.is_none() {
            bus_protocol = if short.starts_with("nvme") {
                Some("nvme".to_string())
            } else if short.starts_with("mmcblk") {
                Some("mmc".to_string())
            } else {
                None
            };
        }
    }

    let alloc_block_size = rustix::fs::statvfs(mount_point)
        .ok()
        .map(|stat| stat.f_bsize);

    let short = physical
        .as_deref()
        .unwrap_or("")
        .trim_start_matches("/dev/");
    let kind = if is_internal_root || (!is_removable && short.starts_with("nvme")) {
        VolumeKind::Internal
    } else if short.starts_with("mmcblk") {
        VolumeKind::SdCard
    } else if bus_protocol.as_deref() == Some("usb") {
        VolumeKind::Usb
    } else if !is_removable {
        VolumeKind::Internal
    } else {
        VolumeKind::External
    };

    let res = (
        bus_protocol,
        media_name.or_else(|| {
            if is_internal_root {
                Some("Linux System Storage".into())
            } else {
                None
            }
        }),
        kind,
        source_dev.or(physical),
        alloc_block_size.or(Some(4096)),
    );

    if let Ok(mut cache) = PROTOCOL_CACHE.lock() {
        cache.insert(mount_point.to_string(), res.clone());
    }
    res
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn inspect_volume_protocol(_mount_point: &str) -> VolumeProtocolInfo {
    (None, None, VolumeKind::External, None, None)
}
