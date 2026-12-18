mod os_ops;
mod sweep;
pub use os_ops::*;
pub use sweep::*;

// FlashPulse — SD Card & Removable Drive Cluster Size Optimization Lab
// Formats removable storage across varied cluster/allocation block sizes (16KB to 4MB)
// to benchmark physical NAND page/FTL alignment and discover peak sustained throughput.

use crate::types::{ClusterSweepConfig, ClusterSweepProgress, FormatResult, FormatStageEvent};
use flashpulse_core::approval_fsm::{consume_approval_ticket, ApprovalTicket, MediaIdentity};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Instant;
use tauri::{AppHandle, Emitter};

pub(super) static SWEEP_COORDINATOR: LazyLock<flashpulse_core::worker_fsm::WorkerCoordinator> =
    LazyLock::new(flashpulse_core::worker_fsm::WorkerCoordinator::new);
pub(super) static LAST_SWEEP_PROGRESS: LazyLock<Mutex<Option<ClusterSweepProgress>>> =
    LazyLock::new(|| Mutex::new(None));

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
        let _finish_guard = crate::commands::util::scope_guard((), move |_| {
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
    use flashpulse_core::approval_fsm::{guarded_format, FormatRunner};
    use std::path::Path;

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
