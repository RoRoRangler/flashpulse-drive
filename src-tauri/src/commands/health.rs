// Health Tauri commands

use crate::db;
use crate::health;
use crate::types::{DriveHealth, HardwareIntelReport, SpeedTier, TrimStatus};

/// Get health data for a single device path (e.g. /dev/disk0)
#[tauri::command]
pub async fn get_drive_health(device: String) -> Result<DriveHealth, String> {
    let result = tokio::task::spawn_blocking(move || health::get_health(&device))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;

    // Persist to history DB (ignore errors)
    let _ = db::insert_health_snapshot(&result);

    Ok(result)
}

/// Get health data for all detected drives
#[tauri::command]
pub async fn get_all_drives_health() -> Result<Vec<DriveHealth>, String> {
    use sysinfo::Disks;

    let disks = Disks::new_with_refreshed_list();
    let devices: Vec<String> = disks
        .iter()
        .filter_map(|d| {
            let mount = d.mount_point().to_string_lossy().to_string();
            let fs_str = d.file_system().to_string_lossy().to_string().to_lowercase();
            if mount.starts_with("/net")
                || mount.starts_with("//")
                || mount.starts_with("/Volumes/.timemachine")
                || mount.starts_with("/System/Volumes")
                || fs_str.contains("smbfs")
                || fs_str.contains("nfs")
                || fs_str.contains("afp")
                || fs_str.contains("cifs")
                || fs_str.contains("autofs")
                || fs_str.contains("webdav")
            {
                return None;
            }
            let dev_name = d.name().to_string_lossy();
            if dev_name.is_empty() {
                return None;
            }
            Some(if dev_name.starts_with("/dev/") {
                dev_name.to_string()
            } else {
                format!("/dev/{}", dev_name)
            })
        })
        .collect();

    let mut results = Vec::new();
    for device in devices {
        if let Ok(Ok(health)) = tokio::task::spawn_blocking({
            let dev = device.clone();
            move || health::get_health(&dev)
        })
        .await
        {
            let _ = db::insert_health_snapshot(&health);
            results.push(health);
        }
    }

    Ok(results)
}

/// Get TRIM status for all drives
#[tauri::command]
pub async fn get_trim_status() -> Result<Vec<TrimStatus>, String> {
    tokio::task::spawn_blocking(health::get_trim_status)
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

/// Guide user to enable TRIM (requires admin auth via osascript/shell)
/// This shows a system dialog requesting admin credentials
#[tauri::command]
pub async fn enable_trim() -> Result<String, String> {
    #[cfg(target_os = "macos")]
    {
        // We use osascript to request admin auth and run trimforce
        // This presents the standard macOS authentication dialog
        let output = tokio::task::spawn_blocking(|| {
            std::process::Command::new("osascript")
                .args([
                    "-e",
                    r#"do shell script "trimforce enable" with administrator privileges"#,
                ])
                .output()
        })
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;

        if output.status.success() {
            Ok("TRIM enabled successfully. A restart is required.".into())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            Err(format!("Failed to enable TRIM: {}", stderr))
        }
    }

    #[cfg(not(target_os = "macos"))]
    {
        Err(
            "On Linux, enable periodic SSD TRIM/discard using systemd: sudo systemctl enable --now fstrim.timer"
                .into(),
        )
    }
}

/// Get historical health data for a device
#[tauri::command]
pub async fn get_health_history(
    device: String,
    limit: Option<usize>,
) -> Result<Vec<db::HealthSnapshot>, String> {
    tokio::task::spawn_blocking(move || {
        db::get_health_history(&device, limit.unwrap_or(365)).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Check if smartctl is available on system
#[tauri::command]
pub fn check_smartctl_status() -> bool {
    health::smartctl_available()
}

/// Automatically install smartmontools via Homebrew
#[tauri::command]
pub async fn install_smartmontools() -> Result<String, String> {
    tokio::task::spawn_blocking(health::auto_install_smartmontools)
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

/// Check host machine architecture (apple_silicon or intel)
#[tauri::command]
pub fn get_host_arch() -> String {
    if health::is_apple_silicon_host() {
        "apple_silicon".into()
    } else {
        "intel".into()
    }
}

/// Generate comprehensive hardware architecture classification and endurance report in pure Rust
#[tauri::command]
pub async fn get_hardware_intel_report(
    mount_point: String,
    device: Option<String>,
) -> Result<HardwareIntelReport, String> {
    tokio::task::spawn_blocking(move || {
        let is_apple = health::is_apple_silicon_host();
        let is_root = mount_point == "/";
        let lower_mount = mount_point.to_lowercase();

        let arch_type = if lower_mount.contains("sd")
            || lower_mount.contains("card")
            || lower_mount.contains("red")
        {
            "sd_card".to_string()
        } else if is_root {
            if is_apple {
                "apple_silicon".to_string()
            } else {
                "nvme_ssd".to_string()
            }
        } else if lower_mount.contains("ssd")
            || lower_mount.contains("extreme")
            || lower_mount.contains("t7")
            || lower_mount.contains("thunderbolt")
        {
            "usb_ssd".to_string()
        } else if lower_mount.contains("usb") || lower_mount.contains("flash") {
            "usb_flash".to_string()
        } else {
            "usb_ssd".to_string()
        };

        let dev_target = device
            .as_deref()
            .unwrap_or(if is_root { "/dev/disk0" } else { "" });
        let health_data = if !dev_target.is_empty() {
            health::get_health(dev_target).ok()
        } else {
            None
        };

        let written_tb = health_data
            .as_ref()
            .and_then(|h| h.data_written_tb)
            .unwrap_or(0.0);
        let cap_bytes = health_data
            .as_ref()
            .map(|h| h.capacity_bytes)
            .unwrap_or(1_000_000_000_000);
        let cap_gb = cap_bytes as f64 / 1e9;

        // Standard industry TBW: ~600 TBW per 1000 GB for 3D TLC NAND
        let estimated_total_tbw = (cap_gb * 0.6).round().max(150.0) as u64;
        let percent_used = ((written_tb / estimated_total_tbw as f64) * 100.0).min(100.0);
        let tb_remaining = (estimated_total_tbw as f64 - written_tb).max(0.0);

        let hours = health_data
            .as_ref()
            .and_then(|h| h.power_on_hours)
            .unwrap_or(1200) as f64;
        let years = (hours / (24.0 * 365.25)).max(0.2);
        let tb_per_year = (written_tb / years).max(0.5);
        let projected_years_left = if tb_per_year > 0.0 {
            let left = (tb_remaining / tb_per_year).round();
            if left > 100.0 {
                "100+".to_string()
            } else {
                (left as u64).to_string()
            }
        } else {
            "100+".to_string()
        };

        let (
            architecture_name,
            silicon_tech,
            bus_interface,
            bus_limit,
            typical_read_mb_s,
            typical_write_mb_s,
            wear_tier,
        ) = match arch_type.as_str() {
            "apple_silicon" => (
                "Apple Silicon Unified NVMe Architecture".to_string(),
                "Direct SoC Fabric + 3D TLC V-NAND".to_string(),
                "Apple Fabric PCIe Gen 4".to_string(),
                "PCIe 4.0 x4 (8.0 GB/s internal fabric)".to_string(),
                5500,
                4800,
                "Tier A+ (Hardware Co-Processor FTL)".to_string(),
            ),
            "sd_card" => (
                "Removable SD / MicroSD Controller Architecture".to_string(),
                "Embedded ARM/8051 Microcontroller + NAND Flash Die".to_string(),
                "Secure Digital UHS-I / UHS-II".to_string(),
                "UHS-I SDR104 (104 MB/s) / UHS-II HD312 (312 MB/s)".to_string(),
                95,
                35,
                "Tier C (Firmware-Managed Consumer FTL)".to_string(),
            ),
            "usb_ssd" => (
                "External UASP / NVMe Bridge Architecture".to_string(),
                "PCIe Gen 3/4 NVMe SSD via USB-C / Thunderbolt Bridge".to_string(),
                "USB 3.2 Gen 2 / Thunderbolt 4".to_string(),
                "10 Gbps (~1.05 GB/s) / 40 Gbps (~3.2 GB/s)".to_string(),
                1050,
                980,
                "Tier B (Bridged NVMe Controller)".to_string(),
            ),
            "usb_flash" => (
                "USB Mass Storage Flash Architecture".to_string(),
                "Monolithic USB Controller + TLC/QLC NAND".to_string(),
                "USB 3.0 / USB 2.0 BOT (Bulk-Only Transport)".to_string(),
                "USB 3.0 (5 Gbps, ~450 MB/s)".to_string(),
                120,
                25,
                "Tier C- (Minimal Static Wear Leveling)".to_string(),
            ),
            _ => (
                "Standard PCIe NVMe Solid State Drive".to_string(),
                "Multi-Channel PCIe SSD Controller + 3D TLC NAND".to_string(),
                "PCI Express 3.0 x4".to_string(),
                "PCIe 3.0 x4 (~3.9 GB/s)".to_string(),
                2800,
                2400,
                "Tier B+ (Dedicated ASIC FTL)".to_string(),
            ),
        };

        let speed_tiers = vec![
            SpeedTier {
                id: "apple_silicon".to_string(),
                name: "Apple Silicon Unified NVMe".to_string(),
                tech: "Direct SoC Fabric + 3D TLC V-NAND".to_string(),
                typical_read_mb_s: 5500,
                typical_write_mb_s: 4800,
                bus_limit: "PCIe 4.0 x4 (8 GB/s)".to_string(),
                is_current: arch_type == "apple_silicon",
            },
            SpeedTier {
                id: "nvme_ssd".to_string(),
                name: "Intel Mac PCIe / Apple T2 SSD".to_string(),
                tech: "PCIe 3.0 x4 + Apple T2 / NVMe Controller".to_string(),
                typical_read_mb_s: 2800,
                typical_write_mb_s: 2400,
                bus_limit: "PCIe 3.0 x4 (~3.9 GB/s)".to_string(),
                is_current: arch_type == "nvme_ssd",
            },
            SpeedTier {
                id: "usb_ssd".to_string(),
                name: "USB 3.2 Gen 2 External SSD".to_string(),
                tech: "UASP NVMe Enclosure (e.g. RTL9210 / ASM2464PD)".to_string(),
                typical_read_mb_s: 1050,
                typical_write_mb_s: 980,
                bus_limit: "10 Gbps (~1.05 GB/s)".to_string(),
                is_current: arch_type == "usb_ssd",
            },
            SpeedTier {
                id: "sd_card".to_string(),
                name: "UHS-I SDXC Card".to_string(),
                tech: "Single-row 4-bit bus (SDR104)".to_string(),
                typical_read_mb_s: 95,
                typical_write_mb_s: 35,
                bus_limit: "SDR104 (104 MB/s)".to_string(),
                is_current: arch_type == "sd_card",
            },
            SpeedTier {
                id: "usb_flash".to_string(),
                name: "USB 3.0 Flash Drive (Thumb Drive)".to_string(),
                tech: "Bulk-Only Transport (BOT) + Monolithic Controller".to_string(),
                typical_read_mb_s: 120,
                typical_write_mb_s: 25,
                bus_limit: "USB 3.0 (5 Gbps)".to_string(),
                is_current: arch_type == "usb_flash",
            },
        ];

        Ok(HardwareIntelReport {
            arch_type: arch_type.clone(),
            architecture_name,
            silicon_tech,
            bus_interface,
            bus_limit,
            typical_read_mb_s,
            typical_write_mb_s,
            written_tb: (written_tb * 10.0).round() / 10.0,
            estimated_total_tbw,
            percent_used: (percent_used * 10.0).round() / 10.0,
            projected_years_left,
            tb_per_year: (tb_per_year * 10.0).round() / 10.0,
            wear_tier,
            is_apple_silicon: is_apple,
            is_removable: arch_type == "sd_card"
                || arch_type == "usb_flash"
                || arch_type == "usb_ssd",
            speed_tiers,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Compute rigorous JEDEC JESD218A actuarial wear model and empirical burn rate
#[tauri::command]
pub async fn get_wear_actuarial_model(
    device: String,
    capacity_bytes: u64,
    current_written_tb: Option<f64>,
    percentage_used: Option<u8>,
    power_on_hours: Option<u64>,
) -> Result<crate::types::WearActuarialModel, String> {
    tokio::task::spawn_blocking(move || {
        crate::db::calculate_actuarial_wear(
            &device,
            capacity_bytes,
            current_written_tb,
            percentage_used,
            power_on_hours,
        )
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
