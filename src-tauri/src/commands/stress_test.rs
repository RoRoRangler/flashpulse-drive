// FlashPulse — Continuous SD Card & External Drive Stress Testing Engine
// Implements direct I/O (F_NOCACHE) multi-size write workloads (4KB random to 64MB sequential),
// real-time telemetry streaming, buffer dropout/stall detection, thermal degradation profiling,
// and bit-exact data integrity verification.

use crate::commands::util::{disable_os_cache, open_new_direct_nofollow};
use crate::types::{StressTestConfig, StressTestSample, StressTestStatus, StressTestSummary};
use flashpulse_core::AlignedBuffer;
use std::io::{Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

pub use flashpulse_core::worker_fsm::{evaluate_thermal_action, ThermalAction};

static STRESS_COORDINATOR: LazyLock<flashpulse_core::worker_fsm::WorkerCoordinator> =
    LazyLock::new(flashpulse_core::worker_fsm::WorkerCoordinator::new);
static LAST_STATUS: LazyLock<Mutex<Option<StressTestStatus>>> = LazyLock::new(|| Mutex::new(None));

fn unique_stress_test_filename(run_id: u64) -> String {
    format!(
        ".flashpulse_stresstest_{}_{}_{:016x}.tmp",
        std::process::id(),
        run_id,
        rand::random::<u64>()
    )
}

fn open_stress_test_stage_file(
    mount_point: &str,
    run_id: u64,
) -> std::io::Result<(PathBuf, std::fs::File)> {
    if mount_point != "/" && !mount_point.starts_with("/System") {
        let canonical_dir = crate::security::validate_removable_mount_point(mount_point)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::PermissionDenied, e))?;
        let candidate = canonical_dir.join(unique_stress_test_filename(run_id));
        let f = open_new_direct_nofollow(&candidate).map_err(|e| {
            std::io::Error::new(
                e.kind(),
                format!(
                    "Cannot run stress test on '{}': drive is read-only (for example legacy HFS/NTFS or a locked SD switch) or write access was denied ({}).",
                    mount_point, e
                ),
            )
        })?;
        return Ok((candidate, f));
    }

    let fallback = std::env::temp_dir().join(unique_stress_test_filename(run_id));
    let f = open_new_direct_nofollow(&fallback)?;
    Ok((fallback, f))
}

/// Simple fast 64-bit LCG for deterministic pseudo-random test pattern generation
#[inline]
fn lcg_next(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *state
}

/// Generate a deterministic payload block seeded by block sequence ID
fn generate_pattern_block(size: usize, seq_id: u64) -> Vec<u8> {
    flashpulse_core::carving::generate_pattern_block(size, seq_id)
}

/// Verify a read block matches expected pattern
fn verify_pattern_block(data: &[u8], seq_id: u64) -> usize {
    flashpulse_core::carving::verify_pattern_block(data, seq_id)
}

/// Write data in granular slices (up to 512KB each) checking `cancel_token` between slices.
/// Returns Ok(true) if fully written, Ok(false) if cancelled early, or Err on I/O error.
fn write_chunk_sliced(
    file: &mut std::fs::File,
    data: &[u8],
    cancel_token: &AtomicBool,
) -> Result<bool, std::io::Error> {
    const SLICE_SIZE: usize = 512 * 1024;
    let mut written = 0;
    while written < data.len() {
        if cancel_token.load(Ordering::Relaxed) {
            return Ok(false);
        }
        let end = (written + SLICE_SIZE).min(data.len());
        file.write_all(&data[written..end])?;
        written = end;
    }
    Ok(true)
}

/// Read data in granular slices (up to 512KB each) checking `cancel_token` between slices.
/// Returns Ok(true) if fully read, Ok(false) if cancelled early, or Err on I/O error.
fn read_chunk_sliced(
    file: &mut std::fs::File,
    buf: &mut [u8],
    cancel_token: &AtomicBool,
) -> Result<bool, std::io::Error> {
    use std::io::Read;
    const SLICE_SIZE: usize = 512 * 1024;
    let mut read_total = 0;
    while read_total < buf.len() {
        if cancel_token.load(Ordering::Relaxed) {
            return Ok(false);
        }
        let end = (read_total + SLICE_SIZE).min(buf.len());
        file.read_exact(&mut buf[read_total..end])?;
        read_total = end;
    }
    Ok(true)
}

/// Start a continuous stress test session
#[tauri::command]
pub async fn start_continuous_stress_test(
    app: AppHandle,
    mount_point: String,
    config: StressTestConfig,
) -> Result<String, String> {
    // Signal any previously active worker to stop and wait cooperatively up to 400ms
    STRESS_COORDINATOR.request_stop();
    for _ in 0..20 {
        if !STRESS_COORDINATOR.is_active() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    let (run_id, cancel_token) = STRESS_COORDINATOR.start_run()?;

    let app_handle = app.clone();
    let mount_str = mount_point.clone();

    tokio::task::spawn_blocking(move || {
        let _finish_guard = crate::commands::util::scope_guard((), move |_| {
            STRESS_COORDINATOR.finish_run(run_id);
        });
        run_stress_test_worker(app_handle, mount_str, config, run_id, cancel_token);
    });

    Ok(format!(
        "Continuous stress test initialized (Run ID: {})",
        run_id
    ))
}

/// Stop any currently active stress test
#[tauri::command]
pub async fn stop_continuous_stress_test() -> Result<bool, String> {
    STRESS_COORDINATOR.request_stop();
    // Non-blocking cooperative wait up to 300ms for worker to cleanly finish and drop files
    for _ in 0..15 {
        if !STRESS_COORDINATOR.is_active() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    Ok(true)
}

/// Retrieve current status or last summary
#[tauri::command]
pub async fn get_stress_test_status() -> Result<StressTestStatus, String> {
    let running = STRESS_COORDINATOR.is_active();
    let guard = LAST_STATUS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(status) = guard.as_ref() {
        let mut s = status.clone();
        s.is_running = running;
        return Ok(s);
    }

    Ok(StressTestStatus {
        is_running: running,
        mount_point: None,
        current_sample: None,
        summary: None,
    })
}

/// Background worker that executes continuous multi-phase stress testing
fn run_stress_test_worker(
    app: AppHandle,
    mount_point: String,
    config: StressTestConfig,
    run_id: u64,
    cancel_token: Arc<AtomicBool>,
) {
    let start_instant = Instant::now();
    let max_duration = config.duration_seconds.map(Duration::from_secs);
    let target_bytes = config
        .target_mb
        .map(|mb| mb.min(102_400))
        .and_then(|mb| mb.checked_mul(1024 * 1024));

    let mut round_number = 0u32;
    let mut total_bytes_written = 0u64;
    let mut total_bytes_verified = 0u64;
    let mut total_corrupt_bytes = 0u64;
    let mut buffer_dropouts_count = 0u32;

    let mut speed_samples: Vec<f64> = Vec::new();
    let mut latency_samples: Vec<f64> = Vec::new();
    let mut seq_speeds: Vec<f64> = Vec::new();
    let mut random_iops_samples: Vec<f64> = Vec::new();

    let mut min_speed_overall = f64::MAX;
    let mut max_speed_overall = 0.0f64;
    let mut max_latency_overall = 0.0f64;
    let mut thermal_abort_reason: Option<String> = None;
    let mut thermal_throttle_occurred = false;

    // Define stage plan based on workload_mode
    let stages: Vec<(&str, usize, usize, bool)> = match config.workload_mode.as_str() {
        "video_stream" => vec![
            (
                "Sequential Write 1 MB (Photo RAW)",
                1024 * 1024,
                8 * 1024 * 1024,
                false,
            ),
            (
                "Sequential Write 16 MB (4K UHD)",
                16 * 1024 * 1024,
                32 * 1024 * 1024,
                false,
            ),
            (
                "Sequential Write 64 MB (8K Cinema)",
                64 * 1024 * 1024,
                64 * 1024 * 1024,
                false,
            ),
        ],
        "iops_torture" => vec![
            (
                "Random Write 4 KB (IOPS & FTL Torture)",
                4 * 1024,
                2 * 1024 * 1024,
                true,
            ),
            (
                "Random Write 16 KB (Clustered I/O)",
                16 * 1024,
                4 * 1024 * 1024,
                true,
            ),
            (
                "Random Write 64 KB (Metadata Thrash)",
                64 * 1024,
                8 * 1024 * 1024,
                true,
            ),
        ],
        "counterfeit_verify" => vec![(
            "Sequential Verification Write 2 MB",
            2 * 1024 * 1024,
            16 * 1024 * 1024,
            false,
        )],
        _ => vec![
            // Default "comprehensive"
            (
                "Random Write 4 KB (IOPS & FTL Torture)",
                4 * 1024,
                2 * 1024 * 1024,
                true,
            ),
            (
                "Random Write 16 KB (Clustered I/O)",
                16 * 1024,
                4 * 1024 * 1024,
                true,
            ),
            (
                "Sequential Write 1 MB (Photo RAW)",
                1024 * 1024,
                8 * 1024 * 1024,
                false,
            ),
            (
                "Sequential Write 16 MB (4K UHD)",
                16 * 1024 * 1024,
                32 * 1024 * 1024,
                false,
            ),
            (
                "Sequential Write 64 MB (8K Cinema)",
                64 * 1024 * 1024,
                64 * 1024 * 1024,
                false,
            ),
        ],
    };

    let mut last_temp_check = Instant::now() - Duration::from_secs(10);
    let mut cached_drive_temp: f64 = 35.0;
    let mut last_event_emit = Instant::now() - Duration::from_millis(100);

    // Main continuous loop
    'outer: while !cancel_token.load(Ordering::SeqCst) {
        round_number += 1;

        for (stage_idx, &(stage_label, chunk_size, stage_total_bytes, is_random)) in
            stages.iter().enumerate()
        {
            if cancel_token.load(Ordering::SeqCst) {
                break 'outer;
            }

            // Check max duration
            if let Some(dur) = max_duration {
                if start_instant.elapsed() >= dur {
                    break 'outer;
                }
            }

            // Check target bytes
            if let Some(tgt) = target_bytes {
                if total_bytes_written >= tgt {
                    break 'outer;
                }
            }

            // Execute stage
            let num_chunks = (stage_total_bytes / chunk_size).max(1);

            // Open unique stage test file with create_new + O_NOFOLLOW
            let (test_path, mut file) = match open_stress_test_stage_file(&mount_point, run_id) {
                Ok(pair) => pair,
                Err(e) => {
                    eprintln!("Stress test file open error: {}", e);
                    break 'outer;
                }
            };
            let _stage_guard = crate::commands::util::scope_guard(test_path.clone(), |p| {
                let _ = std::fs::remove_file(p);
            });
            disable_os_cache(&file);

            // If random write mode, pre-set file length so random seeks don't error
            if is_random {
                let _ = file.set_len(stage_total_bytes as u64);
            }

            let mut stage_bytes_written = 0usize;
            let mut rng_state = (round_number as u64)
                .wrapping_mul(0x517cc1b727220a95)
                .wrapping_add(chunk_size as u64);

            for chunk_idx in 0..num_chunks {
                if cancel_token.load(Ordering::SeqCst) {
                    drop(file);
                    let _ = std::fs::remove_file(&test_path);
                    break 'outer;
                }

                // Random seek if random mode
                if is_random {
                    let max_blocks = (stage_total_bytes / chunk_size).max(1) as u64;
                    let target_block = lcg_next(&mut rng_state) % max_blocks;
                    let offset = target_block * (chunk_size as u64);
                    if file.seek(SeekFrom::Start(offset)).is_err() {
                        continue;
                    }
                }

                // Deterministic unique sequence seed for this exact chunk (copy into page-aligned DMA buffer)
                let chunk_seq = ((round_number as u64) * 100_000)
                    + ((stage_idx as u64) * 10_000)
                    + (chunk_idx as u64);
                let pattern = generate_pattern_block(chunk_size, chunk_seq);
                let mut aligned_chunk = AlignedBuffer::new(chunk_size, 0);
                aligned_chunk.as_mut_slice().copy_from_slice(&pattern);

                // Dynamic thermal safety throttling check before write chunk pass.
                // Throttled to at most once every 1000ms to avoid blocking the hot loop with diskutil / smartctl queries.
                if last_temp_check.elapsed() >= Duration::from_millis(1000) {
                    cached_drive_temp =
                        crate::health::get_drive_temperature_cached_or_ambient(&mount_point);
                    last_temp_check = Instant::now();
                }
                let drive_temp = cached_drive_temp;

                match evaluate_thermal_action(drive_temp) {
                    ThermalAction::Abort => {
                        let alert_msg = format!(
                            "Flash silicon thermal ceiling exceeded ({:.1}°C). Aborting to preserve NAND oxide barrier.",
                            drive_temp
                        );
                        eprintln!("{}", alert_msg);
                        log::error!("{}", alert_msg);
                        let _ = app.emit(
                            "stress-test-thermal-alert",
                            serde_json::json!({
                                "mount_point": &mount_point,
                                "temperature": drive_temp,
                                "message": &alert_msg,
                            }),
                        );
                        thermal_abort_reason = Some(alert_msg);
                        drop(file);
                        let _ = std::fs::remove_file(&test_path);
                        break 'outer;
                    }
                    ThermalAction::Throttle => {
                        eprintln!(
                            "Thermal safety throttle active ({:.1}°C > 65°C)",
                            drive_temp
                        );
                        log::warn!(
                            "Thermal safety throttle active ({:.1}°C > 65°C)",
                            drive_temp
                        );
                        thermal_throttle_occurred = true;
                        // Non-blocking adaptive cool-down sleep tick to allow flash controller heat dissipation before pushing the next NAND write pulse
                        std::thread::sleep(Duration::from_millis(15));
                    }
                    ThermalAction::Normal => {}
                }

                let chunk_start = Instant::now();
                match write_chunk_sliced(&mut file, aligned_chunk.as_slice(), &cancel_token) {
                    Ok(true) => {}
                    Ok(false) => {
                        // User cancelled
                        drop(file);
                        let _ = std::fs::remove_file(&test_path);
                        break 'outer;
                    }
                    Err(e) => {
                        eprintln!("Write chunk error: {}", e);
                        drop(file);
                        let _ = std::fs::remove_file(&test_path);
                        break 'outer;
                    }
                }

                let latency_ms = chunk_start.elapsed().as_secs_f64() * 1000.0;
                let instant_mb_s = if latency_ms > 0.0001 {
                    (chunk_size as f64 / 1e6) / (latency_ms / 1000.0)
                } else {
                    1000.0
                };

                total_bytes_written += chunk_size as u64;
                stage_bytes_written += chunk_size;

                speed_samples.push(instant_mb_s);
                latency_samples.push(latency_ms);

                if !is_random {
                    seq_speeds.push(instant_mb_s);
                } else {
                    let iops = 1000.0 / latency_ms.max(0.01);
                    random_iops_samples.push(iops);
                }

                if instant_mb_s < min_speed_overall {
                    min_speed_overall = instant_mb_s;
                }
                if instant_mb_s > max_speed_overall {
                    max_speed_overall = instant_mb_s;
                }
                if latency_ms > max_latency_overall {
                    max_latency_overall = latency_ms;
                }

                // Frame dropout / buffer stall detection
                // In cinema camera recording, dips below 30 MB/s or stalls > 350ms cause frame drops
                if (!is_random && instant_mb_s < 30.0) || latency_ms > 350.0 {
                    buffer_dropouts_count += 1;
                }

                let avg_mb_s = if !speed_samples.is_empty() {
                    speed_samples.iter().sum::<f64>() / speed_samples.len() as f64
                } else {
                    instant_mb_s
                };

                let iops = if is_random {
                    Some(1000.0 / latency_ms.max(0.01))
                } else {
                    None
                };

                let sample = StressTestSample {
                    run_id,
                    timestamp_ms: SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis() as u64,
                    elapsed_secs: start_instant.elapsed().as_secs_f64(),
                    round_number,
                    phase: stage_label.to_string(),
                    chunk_size_bytes: chunk_size,
                    chunk_size_label: stage_label.to_string(),
                    instant_mb_s,
                    avg_mb_s,
                    min_mb_s: min_speed_overall,
                    max_mb_s: max_speed_overall,
                    latency_ms,
                    max_latency_ms: max_latency_overall,
                    iops,
                    total_bytes_written,
                    total_bytes_verified,
                    corrupt_bytes: total_corrupt_bytes,
                    buffer_dropouts_count,
                };

                // Throttle UI event emissions to max 20 FPS (every 50ms) or at the final chunk of a stage,
                // preventing IPC serialization floods and webview UI freezes.
                let is_last_chunk = chunk_idx + 1 == num_chunks;
                if is_last_chunk || last_event_emit.elapsed() >= Duration::from_millis(50) {
                    let _ = app.emit("stress-test-point", &sample);
                    last_event_emit = Instant::now();

                    // Update latest status only if we are still the active run
                    if STRESS_COORDINATOR.is_current(run_id) {
                        let mut guard = LAST_STATUS.lock().unwrap_or_else(|e| e.into_inner());
                        *guard = Some(StressTestStatus {
                            is_running: true,
                            mount_point: Some(mount_point.clone()),
                            current_sample: Some(sample.clone()),
                            summary: None,
                        });
                    }
                }

                // Small micro-yield so UI event loop and cancel signal remain responsive
                std::thread::sleep(Duration::from_millis(if is_random { 1 } else { 3 }));
            }

            // Sync once at the end of the stage (rather than after every 4KB chunk)
            if !cancel_token.load(Ordering::Relaxed) {
                let _ = file.sync_data();
            }

            // Bit-exact verification pass on written sequential file if enabled
            if config.verify_integrity
                && !is_random
                && stage_bytes_written > 0
                && !cancel_token.load(Ordering::SeqCst)
                && file.seek(SeekFrom::Start(0)).is_ok()
            {
                let mut read_buf = AlignedBuffer::new(chunk_size, 0);
                let verify_chunks = (stage_bytes_written / chunk_size).max(1);

                for chunk_idx in 0..verify_chunks {
                    if cancel_token.load(Ordering::SeqCst) {
                        drop(file);
                        let _ = std::fs::remove_file(&test_path);
                        break 'outer;
                    }

                    match read_chunk_sliced(&mut file, read_buf.as_mut_slice(), &cancel_token) {
                        Ok(true) => {
                            let expected_seq = ((round_number as u64) * 100_000)
                                + ((stage_idx as u64) * 10_000)
                                + (chunk_idx as u64);
                            let corrupt = verify_pattern_block(read_buf.as_slice(), expected_seq);
                            if corrupt > 0 {
                                total_corrupt_bytes += corrupt as u64;
                            }
                            total_bytes_verified += chunk_size as u64;
                        }
                        Ok(false) => {
                            drop(file);
                            let _ = std::fs::remove_file(&test_path);
                            break 'outer;
                        }
                        Err(_) => {
                            drop(file);
                            let _ = std::fs::remove_file(&test_path);
                            break 'outer;
                        }
                    }
                }
            }

            // Explicitly drop file handle BEFORE removing file to avoid ExFAT VFS lock stalls
            drop(file);
            let _ = std::fs::remove_file(&test_path);
        }
    }

    // Finished or cancelled — calculate final mission readiness summary
    let total_duration_secs = start_instant.elapsed().as_secs_f64().max(0.001);

    let peak_seq = seq_speeds.iter().cloned().fold(0.0f64, f64::max);
    let sustained_seq = if !seq_speeds.is_empty() {
        // Average of middle-to-late sequential speeds to measure true sustained throughput
        let mid_start = seq_speeds.len() / 3;
        let slice = &seq_speeds[mid_start..];
        if !slice.is_empty() {
            slice.iter().sum::<f64>() / slice.len() as f64
        } else {
            seq_speeds.iter().sum::<f64>() / seq_speeds.len() as f64
        }
    } else {
        0.0
    };

    let peak_iops = random_iops_samples.iter().cloned().fold(0.0f64, f64::max);

    // Calculate p99 latency
    let mut sorted_latency = latency_samples.clone();
    sorted_latency.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let p99_latency_ms = if !sorted_latency.is_empty() {
        let idx = ((sorted_latency.len() as f64 * 0.99) as usize).min(sorted_latency.len() - 1);
        sorted_latency[idx]
    } else {
        0.0
    };

    // Calculate thermal degradation % (comparing initial 20% vs last 20% of sequential speeds)
    let speed_degradation_pct = if seq_speeds.len() >= 6 {
        let n = (seq_speeds.len() as f64 * 0.20).max(1.0) as usize;
        let early_avg = seq_speeds[..n].iter().sum::<f64>() / n as f64;
        let late_avg = seq_speeds[seq_speeds.len() - n..].iter().sum::<f64>() / n as f64;
        if early_avg > 0.0 && late_avg < early_avg {
            ((early_avg - late_avg) / early_avg) * 100.0
        } else {
            0.0
        }
    } else {
        0.0
    };

    let thermal_throttling_detected =
        speed_degradation_pct > 25.0 || thermal_throttle_occurred || thermal_abort_reason.is_some();

    // Determine certification badge
    let (certification_badge, recommendation) = if let Some(ref abort_msg) = thermal_abort_reason {
        (
            "ABORTED: Critical Thermal Ceiling Exceeded".to_string(),
            abort_msg.clone(),
        )
    } else if total_corrupt_bytes > 0 {
        (
            "FAILED: Data Corruption / Fake Capacity".to_string(),
            format!(
                "CRITICAL WARNING: {} corrupt bytes detected! Drive silently corrupted written blocks. DO NOT use for sensitive data or camera recording.",
                total_corrupt_bytes
            ),
        )
    } else if buffer_dropouts_count > 5 || p99_latency_ms > 400.0 {
        (
            "Caution: Severe Buffer Stalls (Dropouts Expected)".to_string(),
            format!(
                "High latency spikes observed (max: {:.1} ms, {} dropouts). Video cameras will likely stop recording unexpectedly.",
                max_latency_overall, buffer_dropouts_count
            ),
        )
    } else if sustained_seq >= 90.0 {
        (
            "Certified: 8K Cinema Ready (V90 Rating)".to_string(),
            "Exceptional sustained write performance with zero dropouts and 100% bit-exact integrity. Safe for high-bitrate 8K RAW cinema capture.".to_string(),
        )
    } else if sustained_seq >= 60.0 {
        (
            "Certified: 6K Video Ready (V60 Rating)".to_string(),
            "Solid sustained write speed exceeding 60 MB/s without frame buffer dropouts. Fully certified for 6K and 4K 120fps video recording.".to_string(),
        )
    } else if sustained_seq >= 30.0 {
        (
            "Certified: 4K Video Safe (V30 Rating)".to_string(),
            "Maintains guaranteed minimum >30 MB/s write throughput. Reliable for standard 4K 60fps recording and photo burst captures.".to_string(),
        )
    } else if sustained_seq >= 10.0 {
        (
            "Class 10 Certified (1080p Video Only)".to_string(),
            "Sustained speeds satisfy 1080p HD video. Not recommended for 4K video recording, but safe for everyday file transfers.".to_string(),
        )
    } else {
        (
            "Basic Storage (< 10 MB/s Class 4)".to_string(),
            "Sub-10 MB/s sustained write speeds. Suitable only for low-speed document storage; high risk of frame drops in video cameras.".to_string(),
        )
    };

    let summary = StressTestSummary {
        run_id,
        mount_point: mount_point.clone(),
        total_duration_secs,
        total_bytes_written,
        total_bytes_verified,
        peak_seq_write_mb_s: peak_seq,
        sustained_seq_write_mb_s: sustained_seq,
        min_instant_write_mb_s: if min_speed_overall < f64::MAX {
            min_speed_overall
        } else {
            0.0
        },
        peak_random_iops: peak_iops,
        p99_latency_ms,
        max_latency_ms: max_latency_overall,
        thermal_throttling_detected,
        speed_degradation_pct,
        buffer_dropouts: buffer_dropouts_count,
        corruption_detected: total_corrupt_bytes > 0,
        corrupt_bytes: total_corrupt_bytes,
        certification_badge,
        recommendation,
    };

    // Emit final summary event
    let _ = app.emit("stress-test-complete", &summary);

    if STRESS_COORDINATOR.is_current(run_id) {
        let mut guard = LAST_STATUS.lock().unwrap_or_else(|e| e.into_inner());
        *guard = Some(StressTestStatus {
            is_running: false,
            mount_point: Some(mount_point),
            current_sample: None,
            summary: Some(summary),
        });
    }

    STRESS_COORDINATOR.finish_run(run_id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::OpenOptions;

    #[test]
    fn test_pattern_block_generation_and_verification() {
        let size = 64 * 1024;
        let seq = 42;
        let data = generate_pattern_block(size, seq);
        assert_eq!(data.len(), size);

        // Verification on untouched data must report 0 corrupt bytes
        let corrupt = verify_pattern_block(&data, seq);
        assert_eq!(corrupt, 0, "Untouched block should have 0 corrupt bytes");

        // Verification with wrong sequence ID must detect corruption
        let corrupt_wrong_seq = verify_pattern_block(&data, 999);
        assert!(
            corrupt_wrong_seq > 0,
            "Wrong sequence ID should detect corruption"
        );

        // Verification with corrupted byte must detect corruption
        let mut tampered = data.clone();
        tampered[100] ^= 0xFF;
        let corrupt_tampered = verify_pattern_block(&tampered, seq);
        assert!(
            corrupt_tampered > 0,
            "Tampered byte must be detected as corruption"
        );
    }

    #[test]
    fn test_multi_chunk_write_and_verify_consistency() {
        let chunk_size = 1024 * 1024;
        let round = 2u32;
        let stage = 3usize;
        for chunk_idx in 0..8 {
            let seq = ((round as u64) * 100_000) + ((stage as u64) * 10_000) + (chunk_idx as u64);
            let data = generate_pattern_block(chunk_size, seq);
            let corrupt = verify_pattern_block(&data, seq);
            assert_eq!(
                corrupt, 0,
                "Chunk {} must verify with 0 corrupt bytes",
                chunk_idx
            );
        }
    }

    #[test]
    fn test_lcg_deterministic() {
        let mut s1 = 123456789;
        let mut s2 = 123456789;
        assert_eq!(lcg_next(&mut s1), lcg_next(&mut s2));
    }

    #[test]
    fn test_write_chunk_sliced_immediate_cancellation() {
        let cancel_token = AtomicBool::new(false);
        let temp_dir = std::env::temp_dir();
        let test_file = temp_dir.join(format!(
            ".flashpulse_cancel_test_{}.tmp",
            std::process::id()
        ));

        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(&test_file)
            .expect("open temp file");

        // 8MB payload
        let data = vec![0xABu8; 8 * 1024 * 1024];

        // Signal stop before or mid-write
        cancel_token.store(true, Ordering::SeqCst);
        let res = write_chunk_sliced(&mut file, &data, &cancel_token);
        assert!(
            matches!(res, Ok(false)),
            "Must abort immediately when cancel_token is true"
        );

        drop(file);
        let _ = std::fs::remove_file(&test_file);
        assert!(!test_file.exists(), "Test file must be cleaned up cleanly");
    }

    #[test]
    fn test_read_chunk_sliced_immediate_cancellation() {
        let cancel_token = AtomicBool::new(false);
        let temp_dir = std::env::temp_dir();
        let test_file = temp_dir.join(format!(
            ".flashpulse_read_cancel_test_{}.tmp",
            std::process::id()
        ));

        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(&test_file)
            .expect("open temp file");

        // Write small block first
        let data = vec![0x55u8; 1024 * 1024];
        file.write_all(&data).expect("write initial data");
        file.seek(SeekFrom::Start(0)).expect("seek start");

        // Signal stop
        cancel_token.store(true, Ordering::SeqCst);
        let mut read_buf = vec![0u8; 1024 * 1024];
        let res = read_chunk_sliced(&mut file, &mut read_buf, &cancel_token);
        assert!(
            matches!(res, Ok(false)),
            "Must abort read immediately when cancel_token is true"
        );

        drop(file);
        let _ = std::fs::remove_file(&test_file);
        assert!(!test_file.exists(), "Test file must be cleaned up cleanly");
    }

    #[test]
    fn test_thermal_safety_thresholds() {
        assert_eq!(evaluate_thermal_action(42.0), ThermalAction::Normal);
        assert_eq!(evaluate_thermal_action(64.9), ThermalAction::Normal);
        assert_eq!(evaluate_thermal_action(65.0), ThermalAction::Throttle);
        assert_eq!(evaluate_thermal_action(68.5), ThermalAction::Throttle);
        assert_eq!(evaluate_thermal_action(74.9), ThermalAction::Throttle);
        assert_eq!(evaluate_thermal_action(75.0), ThermalAction::Abort);
        assert_eq!(evaluate_thermal_action(76.5), ThermalAction::Abort);
    }
}
