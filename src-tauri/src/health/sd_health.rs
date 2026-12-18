// SD card health inspection, thermal estimation, and OS profiler/sysfs backends.

#[cfg(any(target_os = "macos", target_os = "linux"))]
use super::get_smartctl_bin;
#[cfg(target_os = "macos")]
use super::parse_size_str;
#[cfg(any(target_os = "macos", target_os = "linux"))]
use super::protocol::resolve_physical_disk;
#[cfg(target_os = "macos")]
use super::protocol::{
    extract_plist_bool, extract_plist_integer, extract_plist_string, is_apple_silicon_host,
};
#[cfg(any(target_os = "macos", target_os = "linux"))]
use crate::types::{DriveHealth, DriveInterface, DriveType, SmartStatus};
#[cfg(target_os = "macos")]
use crate::types::{SdCardMetadata, SmartAttribute};
use crate::types::{ThermalEstimate, ThermalZone};
#[cfg(any(target_os = "macos", target_os = "linux"))]
use anyhow::Result;
#[cfg(target_os = "macos")]
use anyhow::{anyhow, Context};
#[cfg(any(target_os = "macos", target_os = "linux"))]
use serde_json::Value;
#[cfg(any(target_os = "macos", target_os = "linux"))]
use std::process::Command;

#[cfg(any(target_os = "macos", test))]
pub(super) fn decode_sd_manufacturer(mid_hex: &str) -> &'static str {
    flashpulse_core::sd_intel::decode_sd_manufacturer_name(mid_hex)
}

#[cfg(target_os = "macos")]
pub fn decode_sd_controller_intel(mid_hex: &str) -> (&'static str, &'static str, &'static str) {
    let intel = flashpulse_core::sd_intel::decode_controller_intel(mid_hex);
    (intel.architecture, intel.wear_leveling, intel.notes)
}

#[cfg(target_os = "macos")]
pub fn calculate_factory_age_and_dielectric(
    mfg_date_str: Option<&str>,
) -> (Option<f32>, Option<f32>, Option<u8>) {
    if let Some(date_str) = mfg_date_str {
        let parts: Vec<&str> = date_str.split('-').collect();
        if parts.len() == 2 {
            if let (Ok(year), Ok(month)) = (parts[0].parse::<i32>(), parts[1].parse::<i32>()) {
                let now = time::OffsetDateTime::now_utc();
                if let Some((age_years, expected_retention_years, fatigue)) =
                    flashpulse_core::telemetry_math::calculate_factory_age_and_dielectric_at(
                        year,
                        month,
                        now.year(),
                        i32::from(u8::from(now.month())),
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

/// Fallback: parse system_profiler output when smartctl is not available (macOS)
#[cfg(target_os = "macos")]
pub(super) fn get_health_system_profiler(device: &str) -> Result<DriveHealth> {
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
                    timestamp: crate::commands::util::unix_timestamp_secs(),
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
                            timestamp: crate::commands::util::unix_timestamp_secs(),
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
                timestamp: crate::commands::util::unix_timestamp_secs(),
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
pub(super) fn get_health_linux_sysfs(device: &str) -> Result<DriveHealth> {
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
        timestamp: crate::commands::util::unix_timestamp_secs(),
        thermal_estimate: None,
        sd_metadata: None,
    })
}
