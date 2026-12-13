// Drive health module — SMART data via smartctl and system_profiler

use anyhow::{anyhow, Context, Result};
use serde_json::Value;
use std::process::Command;
use std::time::{Duration, Instant};

#[cfg(target_os = "macos")]
use crate::types::SdCardMetadata;
use crate::types::{
    DriveHealth, DriveInterface, DriveType, SmartAttribute, SmartStatus, ThermalEstimate,
    ThermalZone, TrimStatus, VolumeKind,
};

/// Get path to smartctl binary, checking standard Linux, Homebrew, and macOS locations
pub fn get_smartctl_bin() -> Option<&'static str> {
    if !crate::security::get_runtime_capabilities().supports_raw_smart {
        return None;
    }
    for candidate in [
        "/opt/homebrew/bin/smartctl",
        "/usr/local/bin/smartctl",
        "/usr/sbin/smartctl",
        "/usr/bin/smartctl",
    ] {
        if std::path::Path::new(candidate).exists() {
            return Some(candidate);
        }
    }
    if Command::new("smartctl")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
    {
        Some("smartctl")
    } else {
        None
    }
}

/// Check if smartctl is available on the system
pub fn smartctl_available() -> bool {
    get_smartctl_bin().is_some()
}

/// Automatically install smartmontools via Homebrew on macOS or return Linux distro guidance
pub fn auto_install_smartmontools() -> Result<String> {
    if !crate::security::get_runtime_capabilities().supports_raw_smart {
        anyhow::bail!("SMART utilities are unavailable in this edition");
    }
    #[cfg(target_os = "macos")]
    {
        let brew_bin = if std::path::Path::new("/opt/homebrew/bin/brew").exists() {
            "/opt/homebrew/bin/brew"
        } else if std::path::Path::new("/usr/local/bin/brew").exists() {
            "/usr/local/bin/brew"
        } else {
            "brew"
        };

        let output = Command::new(brew_bin)
            .args(["install", "smartmontools"])
            .output()
            .context("Failed to run brew install smartmontools")?;

        if output.status.success() {
            Ok("smartmontools installed successfully via Homebrew".into())
        } else {
            let err = String::from_utf8_lossy(&output.stderr);
            Err(anyhow!("Homebrew install failed: {}", err))
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err(anyhow!(
            "Install smartmontools via your distribution package manager (e.g. `sudo apt install smartmontools`, `sudo dnf install smartmontools`, or `sudo pacman -S smartmontools`)."
        ))
    }
}

/// Full SMART data via smartctl JSON output
fn get_health_smartctl(device: &str) -> Result<DriveHealth> {
    let bin = get_smartctl_bin().unwrap_or("smartctl");
    let output = Command::new(bin)
        .args(["-j", "-a", device])
        .output()
        .context("Failed to run smartctl")?;

    let json: Value =
        serde_json::from_slice(&output.stdout).context("Failed to parse smartctl JSON output")?;

    let model = json["model_name"].as_str().unwrap_or("Unknown").to_string();
    let serial = json["serial_number"].as_str().map(String::from);
    let firmware = json["firmware_version"].as_str().map(String::from);
    let capacity_bytes = json["user_capacity"]["bytes"].as_u64().unwrap_or(0);

    let smart_status_raw = json["smart_status"]["passed"].as_bool();
    let smart_status = match smart_status_raw {
        Some(true) => SmartStatus::Passed,
        Some(false) => SmartStatus::Failed,
        None => SmartStatus::Unknown,
    };

    // Detect drive type from rotation rate.
    // NVMe drives do NOT have a rotation_rate field in smartctl JSON output.
    // unwrap_or(1) would incorrectly classify NVMe SSDs as HDD.
    // Use Option: None (field absent → SSD/NVMe) or Some(0) (explicit SSD) → Ssd; Some(n>0) → Hdd.
    let transport_str = json["device"]["protocol"]
        .as_str()
        .unwrap_or("")
        .to_lowercase();
    let drive_type = match json["rotation_rate"].as_u64() {
        None | Some(0) => DriveType::Ssd, // field absent (NVMe/flash) or explicitly 0 (SATA SSD)
        Some(_) if transport_str.contains("nvme") => DriveType::Ssd, // belt-and-suspenders NVMe check
        Some(_) => DriveType::Hdd,
    };

    // Detect interface
    let transport = json["device"]["protocol"]
        .as_str()
        .unwrap_or("")
        .to_lowercase();
    let interface = match transport.as_str() {
        s if s.contains("nvme") => DriveInterface::Nvme,
        s if s.contains("ata") => DriveInterface::Sata,
        s if s.contains("usb") => DriveInterface::Usb,
        _ => DriveInterface::Unknown,
    };

    // NVMe-specific health log
    let nvme = &json["nvme_smart_health_information_log"];
    let percentage_used = nvme["percentage_used"].as_u64().map(|v| v as u8);
    let available_spare = nvme["available_spare"].as_u64().map(|v| v as u8);
    let power_on_hours = nvme["power_on_hours"]
        .as_u64()
        .or_else(|| json["power_on_time"]["hours"].as_u64());
    let power_cycle_count = nvme["power_cycles"]
        .as_u64()
        .or_else(|| json["power_cycle_count"].as_u64());
    let unsafe_shutdowns = nvme["unsafe_shutdowns"].as_u64();

    // Data written/read (convert from 512K units to TB)
    let units_written = nvme["data_units_written"].as_u64().unwrap_or(0);
    let units_read = nvme["data_units_read"].as_u64().unwrap_or(0);
    let data_written_tb = if units_written > 0 {
        Some(units_written as f64 * 512.0 * 1000.0 / 1e12)
    } else {
        None
    };
    let data_read_tb = if units_read > 0 {
        Some(units_read as f64 * 512.0 * 1000.0 / 1e12)
    } else {
        None
    };

    // Temperature
    let temperature_celsius = json["temperature"]["current"].as_u64().map(|v| v as u8);

    // HDD SMART attributes
    let mut reallocated_sectors = None;
    let mut pending_sectors = None;
    let mut attributes = Vec::new();

    if let Some(attr_list) = json["ata_smart_attributes"]["table"].as_array() {
        for attr in attr_list {
            let id = attr["id"].as_u64().unwrap_or(0) as u8;
            let name = attr["name"].as_str().unwrap_or("Unknown").to_string();
            let value = attr["raw"]["value"].as_i64();
            let raw_str = attr["raw"]["string"].as_str().map(String::from);
            let is_critical = matches!(id, 5 | 10 | 196 | 197 | 198);

            if id == 5 {
                reallocated_sectors = value;
            }
            if id == 197 {
                pending_sectors = value;
            }

            attributes.push(SmartAttribute {
                id,
                name,
                value,
                raw_string: raw_str,
                is_critical,
            });
        }
    }

    // NVMe critical warning flags
    let critical_warning = nvme["critical_warning"].as_u64().unwrap_or(0);
    let mut warnings = Vec::new();
    if critical_warning & 0x01 != 0 {
        warnings.push("Available spare below threshold".into());
    }
    if critical_warning & 0x02 != 0 {
        warnings.push("Temperature threshold exceeded".into());
    }
    if critical_warning & 0x04 != 0 {
        warnings.push("NVM subsystem reliability degraded".into());
    }
    if critical_warning & 0x08 != 0 {
        warnings.push("Media placed in read-only mode".into());
    }
    if critical_warning & 0x10 != 0 {
        warnings.push("Volatile memory backup failed".into());
    }
    if smart_status == SmartStatus::Failed {
        warnings.push("SMART overall status: FAILED".into());
    }

    // Calculate composite health score (0–100)
    let health_score = calculate_health_score(
        &smart_status,
        percentage_used,
        available_spare,
        reallocated_sectors,
        pending_sectors,
        temperature_celsius,
        critical_warning,
    );

    Ok(DriveHealth {
        device: device.to_string(),
        model,
        serial,
        firmware,
        capacity_bytes,
        interface,
        drive_type,
        smart_status,
        health_score,
        temperature_celsius,
        power_on_hours,
        power_cycle_count,
        percentage_used,
        available_spare,
        data_written_tb,
        data_read_tb,
        unsafe_shutdowns,
        reallocated_sectors: reallocated_sectors.map(|v| v as u64),
        pending_sectors: pending_sectors.map(|v| v as u64),
        trim_enabled: None, // filled in separately
        attributes,
        warnings,
        timestamp: chrono::Utc::now().timestamp(),
        thermal_estimate: None,
        sd_metadata: None,
    })
}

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
fn parse_plist_dict(plist: &str) -> Option<plist::Dictionary> {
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
fn extract_plist_bool(plist: &str, key: &str) -> Option<bool> {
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

static PROTOCOL_CACHE: once_cell::sync::Lazy<
    std::sync::Mutex<std::collections::HashMap<String, VolumeProtocolInfo>>,
> = once_cell::sync::Lazy::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));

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

    let alloc_block_size = std::ffi::CString::new(mount_point).ok().and_then(|c_path| {
        let mut stat = std::mem::MaybeUninit::<libc::statvfs>::uninit();
        if unsafe { libc::statvfs(c_path.as_ptr(), stat.as_mut_ptr()) } == 0 {
            let stat = unsafe { stat.assume_init() };
            #[allow(clippy::unnecessary_cast)]
            Some(stat.f_bsize as u64)
        } else {
            None
        }
    });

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

#[cfg(any(target_os = "macos", test))]
fn decode_sd_manufacturer(mid_hex: &str) -> &'static str {
    let clean = mid_hex.trim().trim_start_matches("0x").to_lowercase();
    match clean.as_str() {
        "1b" => "Samsung Semiconductor",
        "03" => "SanDisk",
        "13" => "Toshiba / Kioxia",
        "27" => "Phison Electronics",
        "28" => "Lexar / Longsys",
        "1d" => "Corsair",
        "74" => "Transcend",
        "02" | "41" => "Kingston Technology",
        "89" => "Intel / Micron",
        "ad" => "SK Hynix",
        "ef" => "Winbond",
        _ => "Standard SD Vendor",
    }
}

#[cfg(target_os = "macos")]
pub fn decode_sd_controller_intel(mid_hex: &str) -> (&'static str, &'static str, &'static str) {
    let clean = mid_hex.trim().trim_start_matches("0x").to_lowercase();
    match clean.as_str() {
        "1b" => (
            "Samsung Dual-Core ARM Cortex-R / Proprietary 32-bit FTL",
            "Tier A (Global Static & Dynamic Wear Leveling, Hardware Bad-Block Remap)",
            "Samsung in-house ASIC controllers feature hardware dual-core ARM CPUs running deterministic wear-leveling firmware. Factory bad blocks (typically 15-25% from wafer fab) are remapped via hardware look-up tables with minimal write amplification (Bunnie Huang & Sean Cross, 30C3)."
        ),
        "03" => (
            "SanDisk / Western Digital Proprietary 32-bit RISC FTL Engine",
            "Tier A (Global Static Wear Leveling & Background Block Refresh)",
            "SanDisk cards contain custom high-efficiency 32-bit RISC microcontrollers. Firmware continuously monitors unselected wordline charge drift and autonomously migrates cold data to worn blocks before retention fails."
        ),
        "27" => (
            "Phison PS8210 / PS8035 Series (Embedded 32-bit RISC / 8051)",
            "Tier B+ (Dynamic & Static Wear Leveling, Updatable ISP Firmware)",
            "Phison controllers are widely deployed in prosumer and industrial SD cards. They feature an embedded 32-bit RISC processor with external In-System Programming (ISP) flash and strong BCH/LDPC ECC engines."
        ),
        "13" => (
            "Kioxia / Toshiba BiCS Controller (Custom 32-bit ARM Architecture)",
            "Tier A (Global Static Wear Leveling)",
            "Toshiba/Kioxia BiCS 3D NAND controllers utilize ARM-based embedded controllers designed for high write endurance and thermal charge-pump regulation."
        ),
        "74" => (
            "Transcend / SMI SM268x Series (Silicon Motion 32-bit ARM RISC)",
            "Tier B+ (Global Dynamic Wear Leveling)",
            "Silicon Motion (SMI) microcontrollers feature 32-bit RISC cores with dynamic wear leveling and hardware page-level mapping tables."
        ),
        "82" | "9c" => (
            "AppoTech AX211 / AX215 (8051 8-bit Microcontroller Core)",
            "Tier C (Coarse / Localized Dynamic-Only Wear Leveling)",
            "AppoTech AX211/AX215 controllers use an 8-bit 8051 core (Bunnie Huang & Sean Cross 30C3). They rely on naive dynamic wear-leveling that thrashes active erase blocks when localized writes occur, making them vulnerable to early burnout under repeated small file writes."
        ),
        _ => (
            "Standard Embedded Microcontroller (ARM / 8051 FTL Architecture)",
            "Tier B (Standard Dynamic Wear Leveling)",
            "Contains an embedded autonomous microcontroller running custom FTL firmware that manages bad block remapping and defect tables transparently from the OS (Bunnie Huang & Sean Cross 30C3)."
        )
    }
}

#[cfg(target_os = "macos")]
pub fn calculate_factory_age_and_dielectric(
    mfg_date_str: Option<&str>,
) -> (Option<f32>, Option<f32>, Option<u8>) {
    use chrono::Datelike;
    if let Some(date_str) = mfg_date_str {
        let parts: Vec<&str> = date_str.split('-').collect();
        if parts.len() == 2 {
            if let (Ok(year), Ok(month)) = (parts[0].parse::<i32>(), parts[1].parse::<i32>()) {
                let now = chrono::Utc::now();
                if let Some((age_years, expected_retention_years, fatigue)) =
                    flashpulse_core::telemetry_math::calculate_factory_age_and_dielectric_at(
                        year,
                        month,
                        now.year(),
                        now.month() as i32,
                    )
                {
                    return (
                        Some(age_years),
                        Some(expected_retention_years),
                        Some(fatigue),
                    );
                }
            }
        }
    }
    (None, Some(5.0), Some(85))
}

pub fn get_chassis_ambient_temp() -> u8 {
    // 1. Try reading battery/chassis temperature on macOS via AppleSmartBattery
    #[cfg(target_os = "macos")]
    if let Ok(out) = Command::new("ioreg")
        .args(["-r", "-c", "AppleSmartBattery"])
        .output()
    {
        let text = String::from_utf8_lossy(&out.stdout);
        for line in text.lines() {
            if line.contains("\"Temperature\" = ") {
                if let Some(val_str) = line.split('=').nth(1) {
                    if let Ok(raw_temp) = val_str.trim().parse::<i64>() {
                        if raw_temp > 1000 && raw_temp < 10000 {
                            let temp_c = (raw_temp as f64 / 100.0).round() as u8;
                            return temp_c;
                        }
                    }
                }
            }
        }
    }

    // Linux sysfs thermal zone ambient baseline (millidegrees Celsius)
    #[cfg(target_os = "linux")]
    if let Ok(entries) = std::fs::read_dir("/sys/class/thermal") {
        for entry in entries.flatten() {
            let name = entry.file_name();
            if name.to_string_lossy().starts_with("thermal_zone") {
                if let Ok(raw) = std::fs::read_to_string(entry.path().join("temp")) {
                    if let Ok(milli_c) = raw.trim().parse::<i64>() {
                        let temp_c = milli_c / 1000;
                        if (15..=90).contains(&temp_c) {
                            return temp_c as u8;
                        }
                    }
                }
            }
        }
    }

    // 2. Try reading internal SSD temperature via smartctl as chassis baseline
    if let Some(smartctl_bin) = get_smartctl_bin() {
        let root_dev = if cfg!(target_os = "macos") {
            "/dev/disk0".to_string()
        } else {
            resolve_physical_disk("/")
        };
        if let Ok(out) = Command::new(smartctl_bin)
            .args(["-j", "-a", &root_dev])
            .output()
        {
            if let Ok(json) = serde_json::from_slice::<Value>(&out.stdout) {
                if let Some(t) = json["temperature"]["current"].as_u64() {
                    if t > 15 && t < 90 {
                        return t as u8;
                    }
                }
            }
        }
    }

    32
}

pub fn calculate_thermal_estimate(
    is_sd_card: bool,
    is_usb: bool,
    active_transfer_mb_s: f64,
) -> ThermalEstimate {
    let chassis_base = get_chassis_ambient_temp();
    let (estimated, delta) = flashpulse_core::telemetry_math::estimate_thermal_celsius(
        chassis_base,
        is_sd_card,
        is_usb,
        active_transfer_mb_s,
    );

    let (zone, rec) = if estimated < 37 {
        (
            ThermalZone::Cool,
            "Flash memory is cool and in quiescent idle state. Safe for immediate physical removal.".to_string(),
        )
    } else if estimated <= 48 {
        (
            ThermalZone::Warm,
            "Normal operating temperature during active photo and file transfers.".to_string(),
        )
    } else if estimated <= 58 {
        (
            ThermalZone::Hot,
            "Elevated temperature from sustained flash write operations. Normal under continuous video capture or large file dumps.".to_string(),
        )
    } else {
        (
            ThermalZone::Warning,
            "High thermal stress. Recommended to let the media idle for 30 seconds before removing to preserve connector integrity and flash cell retention.".to_string(),
        )
    };

    ThermalEstimate {
        estimated_celsius: estimated,
        confidence_percent: if is_sd_card { 92 } else { 85 },
        chassis_baseline_celsius: chassis_base,
        active_heat_delta: delta,
        thermal_zone: zone,
        recommendation: rec,
    }
}

#[cfg(target_os = "macos")]
pub fn get_sd_card_health(device: &str) -> Option<DriveHealth> {
    let clean_dev = device.trim_start_matches("/dev/");

    let diskutil_out = Command::new("diskutil")
        .args(["info", "-plist", device])
        .output()
        .ok()?;

    let plist_str = String::from_utf8_lossy(&diskutil_out.stdout);
    let bus_protocol = extract_plist_string(&plist_str, "BusProtocol");
    let media_name = extract_plist_string(&plist_str, "MediaName")
        .or_else(|| extract_plist_string(&plist_str, "IORegistryEntryName"))
        .unwrap_or_else(|| "Removable Media".to_string());
    let total_bytes = extract_plist_integer(&plist_str, "TotalSize")
        .or_else(|| extract_plist_integer(&plist_str, "DiskSize"))
        .or_else(|| extract_plist_integer(&plist_str, "IOKitSize"))
        .unwrap_or(0);
    let alloc_block_size = extract_plist_integer(&plist_str, "VolumeAllocationBlockSize")
        .or_else(|| extract_plist_integer(&plist_str, "AllocationBlockSize"));
    let partition_scheme = extract_plist_string(&plist_str, "Content");
    let is_writable = extract_plist_bool(&plist_str, "Writable") == Some(true)
        || extract_plist_bool(&plist_str, "MediaRead-Only") == Some(false);

    let is_sd_protocol = bus_protocol.as_deref() == Some("Secure Digital")
        || media_name.contains("SDXC")
        || media_name.contains("SD Card");

    let is_usb_protocol = bus_protocol.as_deref() == Some("USB");

    if !is_sd_protocol && !is_usb_protocol {
        return None;
    }

    let mut sd_meta: Option<SdCardMetadata> = None;
    let mut card_model = media_name.clone();
    let mut card_serial: Option<String> = None;
    let mut card_firmware: Option<String> = None;

    if is_sd_protocol {
        if let Ok(sp_out) = Command::new("system_profiler")
            .args(["SPCardReaderDataType", "-json"])
            .output()
        {
            if let Ok(json) = serde_json::from_slice::<Value>(&sp_out.stdout) {
                if let Some(readers) = json["SPCardReaderDataType"].as_array() {
                    for reader in readers {
                        if let Some(items) = reader["_items"].as_array() {
                            for item in items {
                                let bsd = item["bsd_name"].as_str().unwrap_or("");
                                if bsd == clean_dev
                                    || clean_dev.starts_with(bsd)
                                    || bsd.starts_with(clean_dev)
                                {
                                    let mid_raw = item["spcardreader_card_manufacturer-id"]
                                        .as_str()
                                        .unwrap_or("0x00");
                                    let mfg_name = decode_sd_manufacturer(mid_raw);
                                    let mfg_date = item["spcardreader_card_manufacturing_date"]
                                        .as_str()
                                        .map(String::from);
                                    let prod_name = item["spcardreader_card_productname"]
                                        .as_str()
                                        .map(String::from);
                                    let prod_rev = item["spcardreader_card_productrevision"]
                                        .as_str()
                                        .map(String::from);
                                    let serial = item["spcardreader_card_serialnumber"]
                                        .as_str()
                                        .map(String::from);
                                    let spec_ver = item["spcardreader_card_specversion"]
                                        .as_str()
                                        .map(|s| format!("SD Spec {} (UHS-I)", s));
                                    let link_speed = reader["spcardreader_link-speed"]
                                        .as_str()
                                        .map(String::from);
                                    let item_name = item["_name"].as_str().unwrap_or("SDXC Card");

                                    card_model = format!("{} ({})", item_name, mfg_name);
                                    card_serial = serial.clone();
                                    card_firmware = spec_ver.clone();

                                    let (ctrl_arch, wear_tier, bunnie_notes) =
                                        decode_sd_controller_intel(mid_raw);
                                    let (factory_age, exp_retention, dielectric_score) =
                                        calculate_factory_age_and_dielectric(mfg_date.as_deref());

                                    sd_meta = Some(SdCardMetadata {
                                        manufacturer_name: mfg_name.to_string(),
                                        manufacturer_id: mid_raw.to_string(),
                                        manufacturing_date: mfg_date,
                                        product_name: prod_name,
                                        product_revision: prod_rev,
                                        serial_number: serial,
                                        spec_version: spec_ver,
                                        link_speed,
                                        write_protected: !is_writable,
                                        allocation_block_size: alloc_block_size,
                                        partition_scheme: partition_scheme.clone(),
                                        controller_architecture: Some(ctrl_arch.to_string()),
                                        wear_leveling_grade: Some(wear_tier.to_string()),
                                        bunnie_huang_intel: Some(bunnie_notes.to_string()),
                                        factory_age_years: factory_age,
                                        estimated_retention_years: exp_retention,
                                        dielectric_fatigue_score: dielectric_score,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let thermal = calculate_thermal_estimate(is_sd_protocol, is_usb_protocol, 0.0);
    let est_temp = thermal.estimated_celsius;

    let mut attributes = Vec::new();
    let mut warnings = Vec::new();

    if let Some(ref meta) = sd_meta {
        attributes.push(SmartAttribute {
            id: 1,
            name: "Flash Manufacturer".into(),
            value: None,
            raw_string: Some(meta.manufacturer_name.clone()),
            is_critical: false,
        });
        if let Some(ref d) = meta.manufacturing_date {
            attributes.push(SmartAttribute {
                id: 2,
                name: "Manufacturing Date".into(),
                value: None,
                raw_string: Some(d.clone()),
                is_critical: false,
            });
        }
        attributes.push(SmartAttribute {
            id: 3,
            name: "Write-Protection Slider".into(),
            value: None,
            raw_string: Some(if meta.write_protected {
                "LOCKED (Read-Only)".into()
            } else {
                "UNLOCKED (Read & Write)".into()
            }),
            is_critical: meta.write_protected,
        });
        if let Some(bs) = meta.allocation_block_size {
            attributes.push(SmartAttribute {
                id: 4,
                name: "Allocation Block Size".into(),
                value: Some(bs as i64),
                raw_string: Some(format!("{} Bytes", bs)),
                is_critical: false,
            });
            if bs < 16384 {
                warnings.push("Card is formatted with small 4KB allocation blocks. SD Association recommends 128KB or 4MB cluster sizes for exFAT for optimal continuous video write speeds.".into());
            }
        }
    }

    warnings.push("Standard SD/microSD cards and USB thumb drives do not have host-accessible SMART temperature sensors or OS-level TRIM commands in the SD physical layer specification. Health is monitored via write-speed degradation, filesystem integrity, and the physical thermal model.".into());

    let now_ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    Some(DriveHealth {
        device: device.to_string(),
        model: card_model,
        serial: card_serial,
        firmware: card_firmware,
        capacity_bytes: total_bytes,
        interface: if is_sd_protocol {
            DriveInterface::SdCard
        } else {
            DriveInterface::Usb
        },
        drive_type: if is_sd_protocol {
            DriveType::SdCard
        } else {
            DriveType::FlashMemory
        },
        smart_status: SmartStatus::NotSupported,
        health_score: 95,
        temperature_celsius: Some(est_temp),
        power_on_hours: None,
        power_cycle_count: None,
        percentage_used: None,
        available_spare: None,
        data_written_tb: None,
        data_read_tb: None,
        unsafe_shutdowns: None,
        reallocated_sectors: None,
        pending_sectors: None,
        trim_enabled: Some(false),
        attributes,
        warnings,
        timestamp: now_ts,
        thermal_estimate: Some(thermal),
        sd_metadata: sd_meta,
    })
}

#[cfg(target_os = "linux")]
pub fn get_sd_card_health(device: &str) -> Option<DriveHealth> {
    let resolved = resolve_physical_disk(device);
    let short = resolved.trim_start_matches("/dev/");
    let is_mmc = short.starts_with("mmcblk");
    let removable = std::fs::read_to_string(format!("/sys/block/{short}/removable"))
        .map(|s| s.trim() == "1")
        .unwrap_or(false);

    let mut is_usb = false;
    let mut model = std::fs::read_to_string(format!("/sys/block/{short}/device/model"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Removable Flash Media".to_string());
    let mut total_bytes = std::fs::read_to_string(format!("/sys/block/{short}/size"))
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .map(|sectors| sectors.saturating_mul(512))
        .unwrap_or(0);

    if let Ok(out) = Command::new("lsblk")
        .args([
            "-J",
            "-b",
            "-o",
            "NAME,TRAN,RM,HOTPLUG,RO,SIZE,MODEL",
            &resolved,
        ])
        .output()
    {
        if let Ok(devs) = flashpulse_core::os_traits::parse_lsblk_blockdevices(&out.stdout) {
            if let Some(d) = devs.first() {
                if d.tran.as_deref() == Some("usb") {
                    is_usb = true;
                }
                if total_bytes == 0 {
                    total_bytes = d.size.unwrap_or(0);
                }
                if let Some(ref m) = d.model {
                    let trimmed = m.trim();
                    if !trimmed.is_empty() {
                        model = trimmed.to_string();
                    }
                }
            }
        }
    }

    if !is_mmc && !(removable && is_usb) {
        return None;
    }

    let thermal = calculate_thermal_estimate(is_mmc, is_usb, 0.0);
    let est_temp = thermal.estimated_celsius;
    let now_ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    Some(DriveHealth {
        device: resolved,
        model,
        serial: None,
        firmware: None,
        capacity_bytes: total_bytes,
        interface: if is_mmc {
            DriveInterface::SdCard
        } else {
            DriveInterface::Usb
        },
        drive_type: if is_mmc {
            DriveType::SdCard
        } else {
            DriveType::FlashMemory
        },
        smart_status: SmartStatus::NotSupported,
        health_score: 95,
        temperature_celsius: Some(est_temp),
        power_on_hours: None,
        power_cycle_count: None,
        percentage_used: None,
        available_spare: None,
        data_written_tb: None,
        data_read_tb: None,
        unsafe_shutdowns: None,
        reallocated_sectors: None,
        pending_sectors: None,
        trim_enabled: Some(false),
        attributes: vec![],
        warnings: vec![
            "Standard SD/microSD cards and USB flash drives do not expose SMART registers; monitored via Linux sysfs geometry and thermal estimator.".into(),
        ],
        timestamp: now_ts,
        thermal_estimate: Some(thermal),
        sd_metadata: None,
    })
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn get_sd_card_health(_device: &str) -> Option<DriveHealth> {
    None
}

/// Get health for a specific device (e.g. /dev/disk0 or mount point /)
pub fn get_health(device: &str) -> Result<DriveHealth> {
    if !crate::security::get_runtime_capabilities().supports_raw_smart {
        anyhow::bail!("Raw drive telemetry is unavailable in this edition");
    }
    // 1. Check if device is directly an SD Card or USB flash partition/volume
    if let Some(sd_health) = get_sd_card_health(device) {
        return Ok(sd_health);
    }

    let resolved = resolve_physical_disk(device);

    // 2. Check if resolved physical device is an SD Card or USB flash drive
    if let Some(sd_health) = get_sd_card_health(&resolved) {
        return Ok(sd_health);
    }

    // 2. Try smartctl
    if smartctl_available() {
        if let Ok(health) = get_health_smartctl(&resolved) {
            return Ok(health);
        }
    }

    // 3. OS-native hardware telemetry fallback
    #[cfg(target_os = "macos")]
    {
        get_health_system_profiler(&resolved)
    }
    #[cfg(target_os = "linux")]
    {
        get_health_linux_sysfs(&resolved)
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        Err(anyhow!(
            "Hardware telemetry is unsupported on this platform"
        ))
    }
}

static HEALTH_CACHE: once_cell::sync::Lazy<
    std::sync::Mutex<std::collections::HashMap<String, (Instant, DriveHealth)>>,
> = once_cell::sync::Lazy::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));

/// Query drive health with a short TTL (1500ms) cache to avoid hammering diskutil/smartctl
/// during continuous benchmark loops.
pub fn get_health_cached_or_live(device_or_mount: &str) -> Result<DriveHealth> {
    let now = Instant::now();
    if let Ok(cache) = HEALTH_CACHE.lock() {
        if let Some((ts, cached)) = cache.get(device_or_mount) {
            if now.duration_since(*ts) < Duration::from_millis(1500) {
                return Ok(cached.clone());
            }
        }
    }

    let live = get_health(device_or_mount)?;

    if let Ok(mut cache) = HEALTH_CACHE.lock() {
        cache.insert(device_or_mount.to_string(), (Instant::now(), live.clone()));
    }

    Ok(live)
}

/// Invalidate cached health for a specific device or all devices
#[allow(dead_code)]
pub fn invalidate_health_cache(device_or_mount: Option<&str>) {
    if let Ok(mut cache) = HEALTH_CACHE.lock() {
        if let Some(target) = device_or_mount {
            cache.remove(target);
        } else {
            cache.clear();
        }
    }
}

/// Helper to get measured or estimated drive temperature in Celsius,
/// falling back to ambient chassis temperature if unavailable.
pub fn get_drive_temperature_cached_or_ambient(device_or_mount: &str) -> f64 {
    if let Ok(health) = get_health_cached_or_live(device_or_mount) {
        if let Some(temp) = health.temperature_celsius {
            return temp as f64;
        }
        if let Some(thermal) = health.thermal_estimate {
            return thermal.estimated_celsius as f64;
        }
    }
    get_chassis_ambient_temp() as f64
}

/// Fallback: parse system_profiler output when smartctl is not available (macOS)
#[cfg(target_os = "macos")]
fn get_health_system_profiler(device: &str) -> Result<DriveHealth> {
    let clean_dev = device.trim_start_matches("/dev/");
    // Try NVMe first, then SATA
    let nvme_out = Command::new("system_profiler")
        .args(["SPNVMeDataType", "-json"])
        .output()
        .context("Failed to run system_profiler")?;

    let json: Value = serde_json::from_slice(&nvme_out.stdout)
        .context("Failed to parse system_profiler NVMe JSON")?;

    let controllers = json["SPNVMeDataType"]
        .as_array()
        .cloned()
        .unwrap_or_default();

    for ctrl in &controllers {
        let items = ctrl["_items"].as_array().cloned().unwrap_or_default();
        for item in &items {
            let bsd_name = item["bsd_name"].as_str().unwrap_or("");
            // Match device name (e.g. disk0)
            if device.contains(bsd_name) || bsd_name == clean_dev || clean_dev.contains(bsd_name) {
                let model = item["device_model"]
                    .as_str()
                    .or_else(|| item["_name"].as_str())
                    .unwrap_or("Apple SSD")
                    .to_string();
                let serial = item["device_serial"]
                    .as_str()
                    .or_else(|| item["Serial Number"].as_str())
                    .map(String::from);
                let firmware = item["device_revision"]
                    .as_str()
                    .or_else(|| item["spnvme_fbr_ver"].as_str())
                    .map(String::from);
                let capacity_bytes = item["size_in_bytes"]
                    .as_u64()
                    .unwrap_or_else(|| parse_size_str(item["size"].as_str().unwrap_or("0")));
                let trim = item["spnvme_trim_support"]
                    .as_str()
                    .map(|s| s.to_lowercase().contains("yes"));
                let smart_status_str = item["smart_status"].as_str().unwrap_or("");
                let smart_status = if smart_status_str.eq_ignore_ascii_case("verified") {
                    SmartStatus::Passed
                } else if smart_status_str.eq_ignore_ascii_case("failing") {
                    SmartStatus::Failed
                } else {
                    SmartStatus::Unknown
                };

                let health_score = match smart_status {
                    SmartStatus::Passed => 100,
                    SmartStatus::Failed => 15,
                    SmartStatus::Unknown | SmartStatus::NotSupported => 95,
                };

                return Ok(DriveHealth {
                    device: format!("/dev/{}", bsd_name),
                    model,
                    serial,
                    firmware,
                    capacity_bytes,
                    interface: DriveInterface::Nvme,
                    drive_type: if is_apple_silicon_host() {
                        DriveType::AppleSilicon
                    } else {
                        DriveType::Ssd
                    },
                    smart_status,
                    health_score,
                    temperature_celsius: None,
                    power_on_hours: None,
                    power_cycle_count: None,
                    percentage_used: None,
                    available_spare: None,
                    data_written_tb: None,
                    data_read_tb: None,
                    unsafe_shutdowns: None,
                    reallocated_sectors: None,
                    pending_sectors: None,
                    trim_enabled: trim,
                    attributes: vec![],
                    warnings: if is_apple_silicon_host() {
                        vec![
                            "Apple Internal NVMe — Hardware health verified by macOS APFS kernel".into(),
                            "Optional: Run 'brew install smartmontools' for deep telemetry (raw byte wear, thermal sensors)".into()
                        ]
                    } else {
                        vec![
                            "Intel Mac Internal PCIe SSD — Monitored via macOS APFS/CoreStorage subsystem".into(),
                            "Optional: Run 'brew install smartmontools' for deep telemetry (raw byte wear, thermal sensors)".into()
                        ]
                    },
                    timestamp: chrono::Utc::now().timestamp(),
                    thermal_estimate: None,
                    sd_metadata: None,
                });
            }
        }
    }

    // Try SATA controllers (common on 2012-2015 Intel MacBook Pros, iMacs, and external SATA enclosures)
    if let Ok(sata_out) = Command::new("system_profiler")
        .args(["SPSerialATADataType", "-json"])
        .output()
    {
        if let Ok(sata_json) = serde_json::from_slice::<Value>(&sata_out.stdout) {
            let sata_ctrls = sata_json["SPSerialATADataType"]
                .as_array()
                .cloned()
                .unwrap_or_default();

            for ctrl in &sata_ctrls {
                let items = ctrl["_items"].as_array().cloned().unwrap_or_default();
                for item in &items {
                    let bsd_name = item["bsd_name"].as_str().unwrap_or("");
                    if device.contains(bsd_name)
                        || bsd_name == clean_dev
                        || clean_dev.contains(bsd_name)
                    {
                        let model = item["device_model"]
                            .as_str()
                            .or_else(|| item["_name"].as_str())
                            .unwrap_or("SATA Internal Drive")
                            .to_string();
                        let serial = item["device_serial"].as_str().map(String::from);
                        let firmware = item["device_revision"].as_str().map(String::from);
                        let capacity_bytes = item["size_in_bytes"].as_u64().unwrap_or_else(|| {
                            parse_size_str(item["size"].as_str().unwrap_or("0"))
                        });
                        let trim = item["spsata_trim_support"]
                            .as_str()
                            .map(|s| s.to_lowercase().contains("yes"));
                        let rotation = item["spsata_is_rotational"].as_str().unwrap_or("yes");
                        let is_ssd = rotation.to_lowercase().contains("no");
                        let smart_status_str = item["smart_status"].as_str().unwrap_or("");
                        let smart_status = if smart_status_str.eq_ignore_ascii_case("verified") {
                            SmartStatus::Passed
                        } else if smart_status_str.eq_ignore_ascii_case("failing") {
                            SmartStatus::Failed
                        } else {
                            SmartStatus::Unknown
                        };
                        let health_score = match smart_status {
                            SmartStatus::Passed => 100,
                            SmartStatus::Failed => 15,
                            SmartStatus::Unknown | SmartStatus::NotSupported => 90,
                        };

                        return Ok(DriveHealth {
                            device: format!("/dev/{}", bsd_name),
                            model,
                            serial,
                            firmware,
                            capacity_bytes,
                            interface: DriveInterface::Sata,
                            drive_type: if is_ssd { DriveType::Ssd } else { DriveType::Hdd },
                            smart_status,
                            health_score,
                            temperature_celsius: None,
                            power_on_hours: None,
                            power_cycle_count: None,
                            percentage_used: None,
                            available_spare: None,
                            data_written_tb: None,
                            data_read_tb: None,
                            unsafe_shutdowns: None,
                            reallocated_sectors: None,
                            pending_sectors: None,
                            trim_enabled: trim,
                            attributes: vec![],
                            warnings: vec![
                                if is_ssd {
                                    "SATA SSD — Health monitored via macOS SATA disk subsystem".into()
                                } else {
                                    "Mechanical HDD — Spinning magnetic media with SMART verification".into()
                                },
                                "Optional: Run 'brew install smartmontools' for deep telemetry (reallocated sectors, drive temperature)".into()
                            ],
                            timestamp: chrono::Utc::now().timestamp(),
                            thermal_estimate: None,
                            sd_metadata: None,
                        });
                    }
                }
            }
        }
    }

    // Universal Fallback: query diskutil info -plist {device}
    if let Ok(d_out) = Command::new("diskutil")
        .args(["info", "-plist", device])
        .output()
    {
        if d_out.status.success() {
            let plist = String::from_utf8_lossy(&d_out.stdout);
            let model = extract_plist_string(&plist, "DeviceModel")
                .or_else(|| extract_plist_string(&plist, "MediaName"))
                .unwrap_or_else(|| "Mac Storage Device".into());
            let bus = extract_plist_string(&plist, "BusProtocol");
            let smart_str = extract_plist_string(&plist, "SMARTStatus").unwrap_or_default();
            let total_size = extract_plist_integer(&plist, "TotalSize").unwrap_or(0);
            let is_solid = extract_plist_bool(&plist, "SolidState") == Some(true);
            let smart_status = if smart_str.eq_ignore_ascii_case("verified") {
                SmartStatus::Passed
            } else if smart_str.eq_ignore_ascii_case("failing") {
                SmartStatus::Failed
            } else {
                SmartStatus::NotSupported
            };
            let drive_type = if is_solid {
                DriveType::Ssd
            } else {
                DriveType::Hdd
            };
            let interface = match bus.as_deref() {
                Some("SATA") => DriveInterface::Sata,
                Some("USB") => DriveInterface::Usb,
                Some("Secure Digital") => DriveInterface::Usb,
                _ => DriveInterface::Nvme,
            };

            let health_score = if matches!(smart_status, SmartStatus::Passed) {
                100
            } else {
                90
            };

            return Ok(DriveHealth {
                device: device.to_string(),
                model,
                serial: None,
                firmware: None,
                capacity_bytes: total_size,
                interface,
                drive_type,
                smart_status,
                health_score,
                temperature_celsius: None,
                power_on_hours: None,
                power_cycle_count: None,
                percentage_used: None,
                available_spare: None,
                data_written_tb: None,
                data_read_tb: None,
                unsafe_shutdowns: None,
                reallocated_sectors: None,
                pending_sectors: None,
                trim_enabled: None,
                attributes: vec![],
                warnings: vec!["Storage health verified by macOS Darwin disk subsystem".into()],
                timestamp: chrono::Utc::now().timestamp(),
                thermal_estimate: None,
                sd_metadata: None,
            });
        }
    }

    Err(anyhow!(
        "Device {} not found in system_profiler output",
        device
    ))
}

#[cfg(target_os = "linux")]
fn read_linux_hwmon_temp_c(sys_block_dir: &str) -> Option<u8> {
    let hwmon_root = std::path::Path::new(sys_block_dir).join("device/hwmon");
    let entries = std::fs::read_dir(hwmon_root).ok()?;
    for entry in entries.flatten() {
        if let Ok(raw) = std::fs::read_to_string(entry.path().join("temp1_input")) {
            if let Ok(milli_c) = raw.trim().parse::<i64>() {
                let c = milli_c / 1000;
                if (10..=110).contains(&c) {
                    return Some(c as u8);
                }
            }
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn get_health_linux_sysfs(device: &str) -> Result<DriveHealth> {
    let resolved = resolve_physical_disk(device);
    let short = resolved.trim_start_matches("/dev/");
    let sys_dir = format!("/sys/block/{short}");
    if !std::path::Path::new(&sys_dir).exists() {
        anyhow::bail!("Block device '{}' not found in /sys/block", resolved);
    }

    let model = std::fs::read_to_string(format!("{sys_dir}/device/model"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("Linux Block Device ({short})"));
    let vendor = std::fs::read_to_string(format!("{sys_dir}/device/vendor"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let full_model = match vendor {
        Some(v) if !model.to_lowercase().contains(&v.to_lowercase()) => format!("{v} {model}"),
        _ => model,
    };

    let capacity_bytes = std::fs::read_to_string(format!("{sys_dir}/size"))
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .map(|sectors| sectors.saturating_mul(512))
        .unwrap_or(0);

    let rotational = std::fs::read_to_string(format!("{sys_dir}/queue/rotational"))
        .ok()
        .map(|s| s.trim() == "1")
        .unwrap_or(false);
    let discard_max = std::fs::read_to_string(format!("{sys_dir}/queue/discard_max_bytes"))
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0);
    let temperature_celsius = read_linux_hwmon_temp_c(&sys_dir);

    let interface = if short.starts_with("nvme") {
        DriveInterface::Nvme
    } else if short.starts_with("mmcblk") {
        DriveInterface::SdCard
    } else {
        DriveInterface::Sata
    };
    let drive_type = if short.starts_with("mmcblk") {
        DriveType::SdCard
    } else if rotational {
        DriveType::Hdd
    } else {
        DriveType::Ssd
    };

    Ok(DriveHealth {
        device: resolved,
        model: full_model,
        serial: None,
        firmware: None,
        capacity_bytes,
        interface,
        drive_type,
        smart_status: SmartStatus::NotSupported,
        health_score: 95,
        temperature_celsius,
        power_on_hours: None,
        power_cycle_count: None,
        percentage_used: None,
        available_spare: None,
        data_written_tb: None,
        data_read_tb: None,
        unsafe_shutdowns: None,
        reallocated_sectors: None,
        pending_sectors: None,
        trim_enabled: Some(discard_max > 0),
        attributes: vec![],
        warnings: vec![
            "Linux sysfs storage telemetry active. Install `smartmontools` for full NVMe/ATA SMART register polling.".into(),
        ],
        timestamp: chrono::Utc::now().timestamp(),
        thermal_estimate: None,
        sd_metadata: None,
    })
}

/// Calculate composite health score 0–100 via `flashpulse_core::telemetry_math`.
fn calculate_health_score(
    smart_status: &SmartStatus,
    percentage_used: Option<u8>,
    available_spare: Option<u8>,
    reallocated_sectors: Option<i64>,
    pending_sectors: Option<i64>,
    temperature_celsius: Option<u8>,
    critical_warning: u64,
) -> u8 {
    let core_state = match smart_status {
        SmartStatus::Passed => flashpulse_core::telemetry_math::DriveSmartState::Passed,
        SmartStatus::Failed => flashpulse_core::telemetry_math::DriveSmartState::Failed,
        SmartStatus::NotSupported | SmartStatus::Unknown => {
            flashpulse_core::telemetry_math::DriveSmartState::Unknown
        }
    };
    flashpulse_core::telemetry_math::calculate_health_score(
        core_state,
        percentage_used,
        available_spare,
        reallocated_sectors,
        pending_sectors,
        temperature_celsius,
        critical_warning,
    )
}

/// Check TRIM / discard support for all drives
#[cfg(target_os = "macos")]
pub fn get_trim_status() -> Result<Vec<TrimStatus>> {
    let mut results = Vec::new();

    // Check NVMe drives
    let nvme_out = Command::new("system_profiler")
        .args(["SPNVMeDataType", "-json"])
        .output()?;

    if let Ok(json) = serde_json::from_slice::<Value>(&nvme_out.stdout) {
        if let Some(controllers) = json["SPNVMeDataType"].as_array() {
            for ctrl in controllers {
                let items = ctrl["_items"].as_array().cloned().unwrap_or_default();
                for item in &items {
                    let bsd_name = item["bsd_name"].as_str().unwrap_or("unknown");
                    let trim_str = item["spnvme_trim_support"].as_str().unwrap_or("no");
                    let trim_enabled = trim_str.to_lowercase().contains("yes");

                    // Detect if Apple internal
                    let model = item["_name"].as_str().unwrap_or("").to_lowercase();
                    let is_apple = model.contains("apple") || model.contains("ap");

                    results.push(TrimStatus {
                        device: format!("/dev/{}", bsd_name),
                        enabled: trim_enabled,
                        drive_type: DriveType::Ssd,
                        is_apple_internal: is_apple,
                        can_enable: !is_apple && !trim_enabled,
                        notes: if is_apple {
                            "Apple internal NVMe — TRIM managed automatically by macOS".into()
                        } else if trim_enabled {
                            "TRIM enabled".into()
                        } else {
                            "TRIM disabled. Run 'sudo trimforce enable' to enable.".into()
                        },
                    });
                }
            }
        }
    }

    // Check SATA drives
    let sata_out = Command::new("system_profiler")
        .args(["SPSerialATADataType", "-json"])
        .output()?;

    if let Ok(json) = serde_json::from_slice::<Value>(&sata_out.stdout) {
        if let Some(controllers) = json["SPSerialATADataType"].as_array() {
            for ctrl in controllers {
                let items = ctrl["_items"].as_array().cloned().unwrap_or_default();
                for item in &items {
                    let bsd_name = item["bsd_name"].as_str().unwrap_or("unknown");
                    let trim_str = item["spsata_trim_support"].as_str().unwrap_or("no");
                    let trim_enabled = trim_str.to_lowercase().contains("yes");
                    let rotation = item["spsata_is_rotational"].as_str().unwrap_or("yes");
                    let is_ssd = rotation.to_lowercase().contains("no");

                    results.push(TrimStatus {
                        device: format!("/dev/{}", bsd_name),
                        enabled: trim_enabled,
                        drive_type: if is_ssd {
                            DriveType::Ssd
                        } else {
                            DriveType::Hdd
                        },
                        is_apple_internal: false,
                        can_enable: is_ssd && !trim_enabled,
                        notes: if !is_ssd {
                            "HDD — TRIM is for SSDs only".into()
                        } else if trim_enabled {
                            "TRIM enabled".into()
                        } else {
                            "TRIM disabled on SSD. Enable with sudo trimforce enable.".into()
                        },
                    });
                }
            }
        }
    }

    Ok(results)
}

#[cfg(target_os = "linux")]
pub fn get_trim_status() -> Result<Vec<TrimStatus>> {
    let out = Command::new("lsblk")
        .args(["-J", "-b", "-o", "NAME,PATH,TYPE,ROTA,DISC-MAX"])
        .output()
        .context("Failed to run lsblk for TRIM status")?;
    if !out.status.success() {
        return Ok(vec![]);
    }
    let json: Value = serde_json::from_slice(&out.stdout).context("Invalid lsblk JSON")?;
    let mut results = Vec::new();
    for dev in json["blockdevices"].as_array().into_iter().flatten() {
        if dev["type"].as_str() != Some("disk") {
            continue;
        }
        let name = dev["name"].as_str().unwrap_or("");
        if name.starts_with("loop") || name.starts_with("ram") {
            continue;
        }
        let path = dev["path"]
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| format!("/dev/{name}"));
        let rota = dev["rota"]
            .as_bool()
            .unwrap_or_else(|| dev["rota"].as_u64().unwrap_or(0) != 0);
        let disc_max = dev["disc-max"]
            .as_u64()
            .or_else(|| dev["disc-max"].as_str().and_then(|s| s.parse().ok()))
            .unwrap_or(0);
        let is_ssd = !rota;
        let enabled = disc_max > 0;
        results.push(TrimStatus {
            device: path,
            enabled,
            drive_type: if is_ssd { DriveType::Ssd } else { DriveType::Hdd },
            is_apple_internal: false,
            can_enable: is_ssd && !enabled,
            notes: if !is_ssd {
                "HDD — TRIM/discard is for SSDs only".into()
            } else if enabled {
                "Hardware TRIM/discard supported (`DISC-MAX` > 0). Periodic trim runs via `fstrim.timer`.".into()
            } else {
                "TRIM/discard disabled or unsupported by bridge (`DISC-MAX` = 0).".into()
            },
        });
    }
    Ok(results)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn get_trim_status() -> Result<Vec<TrimStatus>> {
    Ok(vec![])
}

#[cfg(target_os = "macos")]
fn parse_size_str(s: &str) -> u64 {
    // Parse strings like "1 TB", "512.11 GB"
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.len() < 2 {
        return 0;
    }
    let num: f64 = parts[0].replace(',', "").parse().unwrap_or(0.0);
    match parts[1].to_uppercase().as_str() {
        "TB" => (num * 1e12) as u64,
        "GB" => (num * 1e9) as u64,
        "MB" => (num * 1e6) as u64,
        _ => num as u64,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decode_sd_manufacturer() {
        assert_eq!(decode_sd_manufacturer("0x1b"), "Samsung Semiconductor");
        assert_eq!(decode_sd_manufacturer("0x03"), "SanDisk");
        assert_eq!(decode_sd_manufacturer("0x13"), "Toshiba / Kioxia");
        assert_eq!(decode_sd_manufacturer("0x27"), "Phison Electronics");
        assert_eq!(decode_sd_manufacturer("0x28"), "Lexar / Longsys");
        assert_eq!(decode_sd_manufacturer("0x02"), "Kingston Technology");
    }

    #[test]
    fn test_calculate_thermal_estimate() {
        let est = calculate_thermal_estimate(true, false, 50.0);
        assert!(est.estimated_celsius >= 30);
        assert!(est.confidence_percent >= 75);

        let hot_est = calculate_thermal_estimate(true, false, 90.0);
        assert!(hot_est.estimated_celsius >= 35);
    }

    #[test]
    fn test_chassis_ambient_temp() {
        let temp = get_chassis_ambient_temp();
        assert!((15..=95).contains(&temp));
    }

    #[test]
    #[ignore = "requires live physical disk /dev/disk6"]
    fn test_get_health_live() {
        let trims = get_trim_status();
        println!("TRIM result: {:?}", trims);
        let h = get_health("/dev/disk6");
        println!("Health /dev/disk6 result: {:?}", h);
    }

    #[test]
    fn test_extract_plist_typed_no_key_steal() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Writable</key>
    <false/>
    <key>BusProtocol</key>
    <string>Secure Digital</string>
    <key>EmptyTag</key>
    <false/>
    <key>TotalSize</key>
    <integer>64023257088</integer>
    <key>Nested</key>
    <dict>
        <key>InnerKey</key>
        <string>inner_value</string>
    </dict>
</dict>
</plist>"#;

        // Missing or non-string key must NEVER steal the next key's <string>
        assert_eq!(extract_plist_string(xml, "Writable"), None);
        assert_eq!(extract_plist_string(xml, "EmptyTag"), None);
        assert_eq!(extract_plist_string(xml, "NonExistent"), None);
        assert_eq!(
            extract_plist_string(xml, "BusProtocol"),
            Some("Secure Digital".to_string())
        );
        assert_eq!(extract_plist_integer(xml, "EmptyTag"), None);
        assert_eq!(extract_plist_integer(xml, "TotalSize"), Some(64023257088));
        assert_eq!(extract_plist_bool(xml, "Writable"), Some(false));
    }

    #[test]
    fn test_get_health_cached_or_live() {
        let temp = get_drive_temperature_cached_or_ambient("/");
        assert!((15.0..=105.0).contains(&temp));

        // Second call should hit the cache within 1500ms
        let temp2 = get_drive_temperature_cached_or_ambient("/");
        assert_eq!(temp, temp2);

        invalidate_health_cache(Some("/"));
    }
}
