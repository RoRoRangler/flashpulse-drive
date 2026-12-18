mod protocol;
mod sd_health;

pub use protocol::*;
pub use sd_health::*;

// Drive health module — SMART data via smartctl and system_profiler

use anyhow::{anyhow, Context, Result};
use serde_json::Value;
use std::process::Command;
use std::time::{Duration, Instant};

use crate::types::{
    DriveHealth, DriveInterface, DriveType, SmartAttribute, SmartStatus, TrimStatus,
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
        timestamp: crate::commands::util::unix_timestamp_secs(),
        thermal_estimate: None,
        sd_metadata: None,
    })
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

static HEALTH_CACHE: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, (Instant, DriveHealth)>>,
> = std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));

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

/// Calculate composite health score 0–100 via `flashpulse_core::telemetry_math`.
pub(super) fn calculate_health_score(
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
pub(super) fn parse_size_str(s: &str) -> u64 {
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
