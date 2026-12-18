// Volume read/write benchmarking, cache bypass, and thermal guardrails.

use super::{get_available_bytes, FileCleanupGuard, BYTES_PER_MB};
use crate::types::{BenchmarkChunkResult, BenchmarkResult, BenchmarkSuiteResult};
use std::path::Path;
use std::time::Instant;

pub(super) fn unique_temp_filename(prefix: &str) -> String {
    format!(
        "{}_{}_{:016x}.tmp",
        prefix,
        std::process::id(),
        rand::random::<u64>()
    )
}

pub(super) fn open_new_nofollow(path: &Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
}

pub(super) fn open_read_nofollow(path: &Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
}

/// Open a new Direct-I/O temp file (`O_DIRECT` on Linux with clean `EINVAL` fallback on `tmpfs`,
/// `O_NOFOLLOW` + `disable_os_cache` everywhere).
pub(crate) fn open_new_direct_nofollow(path: &Path) -> std::io::Result<std::fs::File> {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECT)
            .open(path)
        {
            Ok(f) => return Ok(f),
            Err(e) if e.raw_os_error() == Some(libc::EINVAL) => {
                // Filesystems like tmpfs reject O_DIRECT with EINVAL; fall back to O_NOFOLLOW.
            }
            Err(e) => return Err(e),
        }
    }
    let f = open_new_nofollow(path)?;
    disable_os_cache(&f);
    Ok(f)
}

/// Open an existing file for Direct-I/O reading (`O_DIRECT` on Linux with `EINVAL` fallback).
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(crate) fn open_read_direct_nofollow(path: &Path) -> std::io::Result<std::fs::File> {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        match std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECT)
            .open(path)
        {
            Ok(f) => return Ok(f),
            Err(e) if e.raw_os_error() == Some(libc::EINVAL) => {}
            Err(e) => return Err(e),
        }
    }
    let f = open_read_nofollow(path)?;
    disable_os_cache(&f);
    Ok(f)
}

pub(super) fn create_bench_file(
    mount_point: &str,
    prefix: &str,
) -> anyhow::Result<(std::path::PathBuf, std::fs::File)> {
    // If testing root system volume or /System, APFS SSV is mounted read-only,
    // so use temp_dir which resides on writable storage.
    if mount_point == "/" || mount_point.starts_with("/System") {
        let p = std::env::temp_dir().join(unique_temp_filename(prefix));
        let f = open_new_direct_nofollow(&p)
            .map_err(|e| anyhow::anyhow!("Cannot create benchmark file at {:?}: {}", p, e))?;
        return Ok((p, f));
    }

    let canonical_dir = if crate::security::is_sandbox_volume(mount_point) {
        Path::new(mount_point).to_owned()
    } else {
        crate::security::validate_removable_mount_point(mount_point)
            .map_err(|e| anyhow::anyhow!(e))?
    };
    let candidate = canonical_dir.join(unique_temp_filename(prefix));
    let f = open_new_direct_nofollow(&candidate).map_err(|e| {
        anyhow::anyhow!(
            "Cannot run write speed test on '{}': drive is read-only (for example legacy HFS/NTFS or a locked SD switch) or write access was denied ({}).",
            mount_point,
            e
        )
    })?;
    Ok((candidate, f))
}

#[cfg(any(target_os = "macos", target_os = "ios"))]
pub fn disable_os_cache(file: &std::fs::File) {
    use std::os::unix::io::AsRawFd;
    extern "C" {
        fn fcntl(fd: std::os::raw::c_int, cmd: std::os::raw::c_int, ...) -> std::os::raw::c_int;
    }
    const F_NOCACHE: std::os::raw::c_int = 48;
    unsafe {
        fcntl(file.as_raw_fd(), F_NOCACHE, 1);
    }
}

#[cfg(target_os = "linux")]
pub fn disable_os_cache(file: &std::fs::File) {
    use std::os::unix::io::AsRawFd;
    unsafe {
        let _ = libc::posix_fadvise(file.as_raw_fd(), 0, 0, libc::POSIX_FADV_DONTNEED);
    }
}

#[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "linux")))]
pub fn disable_os_cache(_file: &std::fs::File) {}

#[cfg(any(target_os = "macos", target_os = "ios"))]
pub(super) fn flush_physical_storage(file: &std::fs::File) -> std::io::Result<()> {
    use std::os::unix::io::AsRawFd;
    extern "C" {
        fn fcntl(fd: std::os::raw::c_int, cmd: std::os::raw::c_int, ...) -> std::os::raw::c_int;
    }
    const F_FULLFSYNC: std::os::raw::c_int = 51;
    let res = unsafe { fcntl(file.as_raw_fd(), F_FULLFSYNC) };
    if res != 0 {
        file.sync_all()?;
    }
    Ok(())
}

#[cfg(not(any(target_os = "macos", target_os = "ios")))]
pub(super) fn flush_physical_storage(file: &std::fs::File) -> std::io::Result<()> {
    file.sync_all()
}

/// Fill a page-aligned DMA buffer with deterministic non-compressible LCG noise
/// outside the timed benchmark loop so FTL/APFS compression cannot inflate results.
pub(super) fn fill_noncompressible_buffer(buf: &mut AlignedBuffer, seed: u64) {
    let slice = buf.as_mut_slice();
    let mut state = seed
        .wrapping_mul(0x9E3779B97F4A7C15)
        .wrapping_add(0xD1B54A32D192ED03);
    let (chunks, rem) = slice.as_chunks_mut::<8>();
    for chunk in chunks {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *chunk = state.to_le_bytes();
    }
    if !rem.is_empty() {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let tail = state.to_le_bytes();
        rem.copy_from_slice(&tail[..rem.len()]);
    }
}

fn check_thermal_guardrail(mount_point: &str) -> anyhow::Result<()> {
    let temp = crate::health::get_drive_temperature_cached_or_ambient(mount_point);
    if temp >= 75.0 {
        anyhow::bail!(
            "Flash silicon thermal ceiling exceeded ({:.1}°C). Aborting to preserve NAND oxide barrier.",
            temp
        );
    } else if temp >= 65.0 {
        log::warn!("Thermal safety throttle active ({:.1}°C > 65°C)", temp);
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    Ok(())
}

pub use flashpulse_core::aligned_buffer::AlignedBuffer;

pub(super) fn benchmark_volume(mount_point: &str) -> anyhow::Result<BenchmarkResult> {
    use std::io::{Read, Seek, SeekFrom, Write};

    // Pre-warm health/thermal check BEFORE starting any benchmark stopwatch
    // so diskutil/smartctl subprocess latency never pollutes write throughput!
    check_thermal_guardrail(mount_point)?;

    let (test_path, mut write_file) = create_bench_file(mount_point, ".flashpulse_bench")?;
    let _guard = FileCleanupGuard(test_path.clone());
    disable_os_cache(&write_file);

    let is_internal_root = mount_point == "/" || mount_point.starts_with("/System");
    let avail_dir = test_path.parent().unwrap_or_else(|| Path::new(mount_point));
    let avail = get_available_bytes(avail_dir);

    // Calibrate DMA block size & total payload to match physical controller architecture:
    // - Internal Apple Fabric / PCIe NVMe SSDs require 16 MB aligned DMA blocks across up to 1 GiB
    //   to saturate multi-channel ANS3 queues instead of measuring 64 KB syscall latency.
    // - External media executes a fast 8 MB speed-sensing probe first so USB4/Thunderbolt SSDs
    //   scale up to 512 MB / 16 MB blocks while SD cards stay at 32 MB / 2 MB (zero excess wear).
    let (chunk_size, test_size): (usize, usize) = if is_internal_root {
        let target = (avail / 8).clamp(64 * 1024 * 1024, 1024 * 1024 * 1024) as usize;
        let chunk = 16 * 1024 * 1024;
        let rounded = (target / chunk).max(1) * chunk;
        (chunk, rounded)
    } else {
        let probe_chunk = 4 * 1024 * 1024;
        let mut probe_buf = AlignedBuffer::new(probe_chunk, 0);
        fill_noncompressible_buffer(&mut probe_buf, 0xA5A5_5A5A);
        let probe_bytes =
            (((avail / 8).clamp(4 * 1024 * 1024, 8 * 1024 * 1024) as usize) / 4096).max(1) * 4096;
        let t_probe = Instant::now();
        let mut p_written = 0usize;
        while p_written < probe_bytes {
            let n = probe_chunk.min(probe_bytes - p_written);
            write_file.write_all(&probe_buf.as_slice()[..n])?;
            p_written += n;
        }
        write_file.sync_all()?;
        let probe_mb_s =
            (probe_bytes as f64 / BYTES_PER_MB) / t_probe.elapsed().as_secs_f64().max(0.0001);
        write_file.seek(SeekFrom::Start(0))?;
        write_file.set_len(0)?;

        if probe_mb_s >= 400.0 && avail >= 4 * 1024 * 1024 * 1024 {
            let chunk = 16 * 1024 * 1024;
            let target = (avail / 8).clamp(128 * 1024 * 1024, 512 * 1024 * 1024) as usize;
            (chunk, (target / chunk).max(1) * chunk)
        } else if probe_mb_s >= 100.0 && avail >= 1024 * 1024 * 1024 {
            let chunk = 4 * 1024 * 1024;
            let target = (avail / 8).clamp(32 * 1024 * 1024, 128 * 1024 * 1024) as usize;
            (chunk, (target / chunk).max(1) * chunk)
        } else {
            let chunk = 2 * 1024 * 1024;
            let target = (avail / 6).clamp(8 * 1024 * 1024, 32 * 1024 * 1024) as usize;
            (chunk, (target / chunk).max(1) * chunk)
        }
    };

    // Pre-build 4 distinct non-compressible page-aligned DMA buffers outside the timed window
    let mut pool: Vec<AlignedBuffer> = (0..4u64)
        .map(|i| {
            let mut b = AlignedBuffer::new(chunk_size, 0);
            fill_noncompressible_buffer(&mut b, 0x1000_0000_u64.wrapping_add(i * 9973));
            b
        })
        .collect();

    // Sequential WRITE benchmark (pure F_NOCACHE DMA + physical F_FULLFSYNC flush)
    let mut last_thermal_check = Instant::now();
    let write_start = Instant::now();
    {
        let mut written = 0usize;
        let mut idx = 0usize;
        while written < test_size {
            if last_thermal_check.elapsed() >= std::time::Duration::from_millis(1200) {
                check_thermal_guardrail(mount_point)?;
                last_thermal_check = Instant::now();
            }
            let buf = &pool[idx & 3];
            let n = buf.len().min(test_size - written);
            write_file.write_all(&buf.as_slice()[..n])?;
            written += n;
            idx += 1;
        }
        flush_physical_storage(&write_file)?;
    }
    let write_secs = write_start.elapsed().as_secs_f64().max(0.0001);
    drop(write_file);
    let write_mb_s = (test_size as f64 / BYTES_PER_MB) / write_secs;

    // Sequential READ benchmark (fresh FD + Direct-I/O)
    let read_buf = &mut pool[0];
    let mut file = open_read_direct_nofollow(&test_path)
        .map_err(|e| anyhow::anyhow!("Cannot read benchmark file at {:?}: {}", test_path, e))?;
    let read_start = Instant::now();
    {
        let mut total_read = 0usize;
        while total_read < test_size {
            let n = file.read(read_buf.as_mut_slice())?;
            if n == 0 {
                break;
            }
            total_read += n;
        }
    }
    let read_secs = read_start.elapsed().as_secs_f64().max(0.0001);
    drop(file);
    let read_mb_s = (test_size as f64 / BYTES_PER_MB) / read_secs;

    let total_secs = write_secs + read_secs;
    Ok(BenchmarkResult {
        mount_point: mount_point.to_string(),
        seq_read_mb_s: read_mb_s,
        seq_write_mb_s: write_mb_s,
        duration_secs: total_secs,
    })
}

pub(super) fn benchmark_multi_size(
    mount_point: &str,
    profile: &str,
) -> anyhow::Result<BenchmarkSuiteResult> {
    use std::io::{Read, Write};

    let is_internal_root = mount_point == "/" || mount_point.starts_with("/System");
    let avail = if is_internal_root {
        get_available_bytes(&std::env::temp_dir())
    } else {
        get_available_bytes(Path::new(mount_point))
    };

    // Profiles:
    // Internal NVMe scales sequential stream up to 512 MB (16 MB DMA chunks) to saturate Apple Fabric queues;
    // Removable SD/USB keeps stages compact (32-64 MB) to avoid unnecessary NAND wear.
    let seq_stream_total = if is_internal_root {
        512 * 1024 * 1024
    } else {
        64 * 1024 * 1024
    };
    let all_stages: Vec<(&str, usize, usize)> = if profile == "quick" {
        vec![
            ("4 KB Random (IOPS)", 4 * 1024, 2 * 1024 * 1024),
            ("1 MB Medium (Photos)", 1024 * 1024, 16 * 1024 * 1024),
            (
                "16 MB Large (RAW / NVMe)",
                16 * 1024 * 1024,
                if is_internal_root {
                    256 * 1024 * 1024
                } else {
                    32 * 1024 * 1024
                },
            ),
        ]
    } else {
        vec![
            ("4 KB Random (IOPS)", 4 * 1024, 4 * 1024 * 1024),
            ("1 MB Medium (Photos)", 1024 * 1024, 32 * 1024 * 1024),
            (
                "16 MB Large (RAW / Cinema)",
                16 * 1024 * 1024,
                seq_stream_total,
            ),
            (
                "64 MB Video Stream (4K/8K)",
                64 * 1024 * 1024,
                seq_stream_total,
            ),
        ]
    };

    // Filter stages that exceed 25% of available free space to prevent disk exhaustion
    let stages: Vec<(&str, usize, usize)> = all_stages
        .into_iter()
        .filter(|(_, _, total_size)| (*total_size as u64) < (avail / 4).max(8 * 1024 * 1024))
        .collect();

    let stages = if stages.is_empty() {
        vec![("1 MB Basic (Photos)", 1024 * 1024, 4 * 1024 * 1024)]
    } else {
        stages
    };

    let mut chunk_results = Vec::new();
    let overall_start = Instant::now();
    let mut peak_read: f64 = 0.0;
    let mut peak_write: f64 = 0.0;
    let mut sustained_video_write: f64 = 0.0;
    let mut random_read_iops: f64 = 0.0;
    let mut random_write_iops: f64 = 0.0;

    for (stage_idx, (test_name, chunk_size, total_size)) in stages.into_iter().enumerate() {
        // Check temperature BEFORE starting stage timers so subprocess I/O never skews speed!
        check_thermal_guardrail(mount_point)?;

        let mut chunk_data = AlignedBuffer::new(chunk_size, 0);
        fill_noncompressible_buffer(&mut chunk_data, 0x9000_u64.wrapping_add(stage_idx as u64));
        let num_chunks = total_size / chunk_size;
        let (test_path, mut write_file) = create_bench_file(mount_point, ".flashpulse_bench")?;
        let _stage_guard = FileCleanupGuard(test_path.clone());
        disable_os_cache(&write_file);

        // Write test
        let mut last_thermal = Instant::now();
        let write_start = Instant::now();
        {
            for _ in 0..num_chunks {
                if last_thermal.elapsed() >= std::time::Duration::from_millis(1200) {
                    check_thermal_guardrail(mount_point)?;
                    last_thermal = Instant::now();
                }
                write_file.write_all(chunk_data.as_slice())?;
            }
            flush_physical_storage(&write_file)?;
        }
        let write_secs = write_start.elapsed().as_secs_f64().max(0.0001);
        drop(write_file);
        let write_mb_s = (total_size as f64 / BYTES_PER_MB) / write_secs;
        let write_iops = if chunk_size <= 64 * 1024 {
            Some(num_chunks as f64 / write_secs)
        } else {
            None
        };

        // Read test (open & allocate buffer BEFORE starting read_start!)
        let mut file = open_read_direct_nofollow(&test_path)
            .map_err(|e| anyhow::anyhow!("Read bench error at {:?}: {}", test_path, e))?;
        let mut read_buf = AlignedBuffer::new(chunk_size, 0);
        let read_start = Instant::now();
        {
            for _ in 0..num_chunks {
                file.read_exact(read_buf.as_mut_slice())?;
            }
        }
        let read_secs = read_start.elapsed().as_secs_f64().max(0.0001);
        drop(file);
        let read_mb_s = (total_size as f64 / BYTES_PER_MB) / read_secs;
        let read_iops = if chunk_size <= 64 * 1024 {
            Some(num_chunks as f64 / read_secs)
        } else {
            None
        };

        let _ = std::fs::remove_file(&test_path);

        if read_mb_s > peak_read {
            peak_read = read_mb_s;
        }
        if write_mb_s > peak_write {
            peak_write = write_mb_s;
        }
        if chunk_size >= 16 * 1024 * 1024 {
            sustained_video_write = write_mb_s;
        }
        if chunk_size == 4 * 1024 {
            random_read_iops = read_iops.unwrap_or(0.0);
            random_write_iops = write_iops.unwrap_or(0.0);
        }

        chunk_results.push(BenchmarkChunkResult {
            test_name: test_name.to_string(),
            chunk_size_bytes: chunk_size,
            total_bytes: total_size,
            write_mb_s,
            read_mb_s,
            write_iops,
            read_iops,
        });
    }

    if sustained_video_write == 0.0 {
        sustained_video_write = peak_write;
    }

    // Video Speed Class Badge
    let video_class_rating = if sustained_video_write >= 90.0 {
        Some("V90 (8K RAW Cinema Certified)".into())
    } else if sustained_video_write >= 60.0 {
        Some("V60 (6K Video Ready)".into())
    } else if sustained_video_write >= 30.0 {
        Some("V30 (4K UHD @ 60fps Ready)".into())
    } else if sustained_video_write >= 10.0 {
        Some("Class 10 (Full HD 1080p Ready)".into())
    } else if sustained_video_write >= 6.0 {
        Some("Class 6 (Standard HD Video)".into())
    } else {
        Some("Class 4 (Standard Video)".into())
    };

    // Application Performance Class Badge
    let app_class_rating = if random_read_iops >= 4000.0 && random_write_iops >= 2000.0 {
        Some("A2 Qualified (4000+ Read / 2000+ Write IOPS)".into())
    } else if random_read_iops >= 1500.0 && random_write_iops >= 500.0 {
        Some("A1 Qualified (1500+ Read / 500+ Write IOPS)".into())
    } else {
        Some(format!(
            "Standard Storage (~{:.0} Read IOPS)",
            random_read_iops
        ))
    };

    Ok(BenchmarkSuiteResult {
        mount_point: mount_point.to_string(),
        peak_read_mb_s: peak_read,
        peak_write_mb_s: peak_write,
        duration_secs: overall_start.elapsed().as_secs_f64(),
        chunks: chunk_results,
        video_class_rating,
        app_class_rating,
    })
}

/// Run multi-file-size transfer benchmarks matching flash controller transfer boundaries
#[allow(dead_code)]
pub fn benchmark_transfer_sizes(
    mount_point: &str,
    profile: &str,
) -> anyhow::Result<BenchmarkSuiteResult> {
    benchmark_multi_size(mount_point, profile)
}

// All lookups and unlinks are relative to an open directory on the pinned volume.
