// Cluster-size sweep worker and per-cluster I/O benchmark engine.

use super::os_ops::{
    ensure_window_focus, format_exfat_cluster, mount_device, mount_device_silent,
    validate_cluster_size_kb,
};
use super::{LAST_SWEEP_PROGRESS, SWEEP_COORDINATOR};
use crate::commands::util::disable_os_cache;
use crate::types::{ClusterSweepConfig, ClusterSweepProgress, ClusterSweepResult};
use flashpulse_core::approval_fsm::{sample_block_index, MediaIdentity};
use std::fs::OpenOptions;
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;
use tauri::{AppHandle, Emitter};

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

pub(super) fn block_index(sample: u64, blocks: u64) -> u64 {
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
pub(super) fn benchmark_cluster_performance(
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
            let cur_speed = (bytes_written as f64 / crate::commands::util::BYTES_PER_MB) / elapsed;
            let _ = app.emit("cluster-sweep-speed-update", cur_speed);
        }
    }
    file.sync_all().map_err(|e| format!("Sync failed: {}", e))?;
    let write_elapsed = write_start.elapsed().as_secs_f64();
    let seq_write_mb_s = if write_elapsed > 0.001 {
        (bytes_written as f64 / crate::commands::util::BYTES_PER_MB) / write_elapsed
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
        (bytes_read as f64 / crate::commands::util::BYTES_PER_MB) / read_elapsed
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
pub(super) fn run_sweep_worker(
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
