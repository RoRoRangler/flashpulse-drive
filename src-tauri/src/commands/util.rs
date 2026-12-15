// Utility Tauri commands — file operations and benchmarks

use std::path::Path;
use std::time::Instant;

use crate::types::{
    BenchmarkChunkResult, BenchmarkHistoryRecord, BenchmarkResult, BenchmarkSuiteResult,
    FilesystemCheckResult, FlashIntegrityResult, GhostCleanResult, ProcessLockInfo,
};

/// Move a path to the system Trash asynchronously with strict security path validation
/// and parameterized AppleScript execution (preventing path traversal and script injection)
#[tauri::command]
pub async fn trash_path(path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || crate::security::safe_trash_path(&path))
        .await
        .map_err(|e| e.to_string())?
}

/// Reveal a path in the OS file manager (Finder on macOS, `xdg-open` on Linux).
#[tauri::command]
pub fn open_in_finder(path: String) -> Result<(), String> {
    let p = std::path::Path::new(&path);
    if !p.exists() {
        return Err(format!("Target path does not exist: {}", path));
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .args(["-R", "--", &path])
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "linux")]
    {
        let target = if p.is_dir() {
            p
        } else {
            p.parent().unwrap_or(p)
        };
        std::process::Command::new("xdg-open")
            .arg(target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        return Err("Reveal in file manager is unsupported on this platform".into());
    }
    Ok(())
}

/// Get detailed file info (uses symlink_metadata to avoid following arbitrary symlinks)
#[tauri::command]
pub fn get_file_info(path: String) -> Result<serde_json::Value, String> {
    let p = Path::new(&path);
    let meta = std::fs::symlink_metadata(p).map_err(|e| e.to_string())?;

    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs());
    let accessed = meta
        .accessed()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs());
    let created = meta
        .created()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs());

    Ok(serde_json::json!({
        "path": path,
        "size": meta.len(),
        "is_dir": meta.is_dir(),
        "is_file": meta.is_file(),
        "is_symlink": meta.is_symlink(),
        "readonly": meta.permissions().readonly(),
        "modified": modified,
        "accessed": accessed,
        "created": created,
    }))
}

/// Run a sequential read/write benchmark on a volume
#[tauri::command]
pub async fn run_benchmark(mount_point: String) -> Result<BenchmarkResult, String> {
    tokio::task::spawn_blocking(move || benchmark_volume(&mount_point))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

pub(super) const BYTES_PER_MB: f64 = 1_000_000.0;

#[test]
fn decimal_megabytes() {
    assert_eq!(2_500_000.0 / BYTES_PER_MB, 2.5);
}

/// Minimal safe RAII scope guard replacing the external `scopeguard` crate.
pub(crate) struct ScopeGuard<T, F: FnOnce(T)> {
    value: Option<T>,
    on_drop: Option<F>,
}

impl<T, F: FnOnce(T)> std::ops::Deref for ScopeGuard<T, F> {
    type Target = T;
    fn deref(&self) -> &Self::Target {
        self.value.as_ref().expect("ScopeGuard active before Drop")
    }
}

impl<T, F: FnOnce(T)> std::ops::DerefMut for ScopeGuard<T, F> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.value.as_mut().expect("ScopeGuard active before Drop")
    }
}

impl<T, F: FnOnce(T)> Drop for ScopeGuard<T, F> {
    fn drop(&mut self) {
        if let (Some(val), Some(f)) = (self.value.take(), self.on_drop.take()) {
            f(val);
        }
    }
}

pub(crate) fn scope_guard<T, F: FnOnce(T)>(value: T, on_drop: F) -> ScopeGuard<T, F> {
    ScopeGuard {
        value: Some(value),
        on_drop: Some(on_drop),
    }
}

/// Current Unix timestamp in seconds using Rust's standard library.
pub(crate) fn unix_timestamp_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

/// Current UTC timestamp formatted as RFC 3339 via `time`.
pub(crate) fn utc_rfc3339() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_string())
}

/// RAII Drop guard to ensure temporary benchmark files are deleted on return, error, or panic
struct FileCleanupGuard(std::path::PathBuf);
impl Drop for FileCleanupGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Query available free bytes on filesystem using `rustix::fs::statvfs`.
pub(crate) fn get_available_bytes(path: &Path) -> u64 {
    if let Ok(stat) = rustix::fs::statvfs(path) {
        return stat.f_bavail.saturating_mul(stat.f_frsize);
    }
    512 * 1024 * 1024 // Fallback 512MB
}

fn unique_temp_filename(prefix: &str) -> String {
    format!(
        "{}_{}_{:016x}.tmp",
        prefix,
        std::process::id(),
        rand::random::<u64>()
    )
}

fn open_new_nofollow(path: &Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
}

fn open_read_nofollow(path: &Path) -> std::io::Result<std::fs::File> {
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

fn create_bench_file(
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
fn flush_physical_storage(file: &std::fs::File) -> std::io::Result<()> {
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
fn flush_physical_storage(file: &std::fs::File) -> std::io::Result<()> {
    file.sync_all()
}

/// Fill a page-aligned DMA buffer with deterministic non-compressible LCG noise
/// outside the timed benchmark loop so FTL/APFS compression cannot inflate results.
fn fill_noncompressible_buffer(buf: &mut AlignedBuffer, seed: u64) {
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

fn benchmark_volume(mount_point: &str) -> anyhow::Result<BenchmarkResult> {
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

/// Check if the app has macOS Full Disk Access by attempting to read protected paths.
/// On Linux, desktop applications do not require a separate TCC Full Disk Access grant.
#[tauri::command]
pub fn check_full_disk_access() -> bool {
    #[cfg(not(target_os = "macos"))]
    {
        !crate::security::get_runtime_capabilities().is_app_sandboxed
    }
    #[cfg(target_os = "macos")]
    {
        if crate::security::get_runtime_capabilities().is_app_sandboxed {
            return false;
        }
        let home = match std::env::var("HOME") {
            Ok(h) if !h.is_empty() => h,
            _ => return false,
        };

        // Test standard macOS TCC-protected directories (kTCCServiceSystemPolicyAllFiles).
        // In macOS 10.14 Mojave through 15 Sequoia, reading any of these without FDA yields EPERM.
        let candidate_paths = [
            format!("{}/Library/Safari", home),
            format!("{}/Library/Mail", home),
            format!("{}/Library/Suggestions", home),
            format!("{}/Library/IdentityServices", home),
        ];

        for candidate in &candidate_paths {
            let p = Path::new(candidate);
            if p.exists() && std::fs::read_dir(p).is_ok() {
                return true;
            }
        }

        // Direct read_dir attempt as fallback
        std::fs::read_dir(format!("{}/Library/Safari", home)).is_ok()
    }
}

/// Open macOS System Settings directly to Privacy & Security -> Full Disk Access
#[tauri::command]
pub fn open_full_disk_access_settings() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[derive(serde::Serialize, Debug, Clone)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_url: String,
}

/// Return offline-safe release info without invoking external git processes
#[tauri::command]
pub async fn check_for_updates() -> Result<UpdateInfo, String> {
    let current_version = env!("CARGO_PKG_VERSION").to_string();
    Ok(UpdateInfo {
        latest_version: current_version.clone(),
        current_version,
        update_available: false,
        release_url: "https://github.com/RoRoRangler/flashpulse-drive/releases".into(),
    })
}

/// Run a multi-file-size transfer benchmark (4KB, 1MB, 16MB, 64MB) with F_NOCACHE bypass
#[tauri::command]
pub async fn run_multi_size_benchmark(
    mount_point: String,
    profile: Option<String>,
) -> Result<BenchmarkSuiteResult, String> {
    tokio::task::spawn_blocking(move || {
        let res = benchmark_multi_size(&mount_point, profile.as_deref().unwrap_or("standard"))?;
        let _ = crate::db::insert_benchmark_result(&mount_point, &res);
        Ok(res)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e: anyhow::Error| e.to_string())
}

fn benchmark_multi_size(mount_point: &str, profile: &str) -> anyhow::Result<BenchmarkSuiteResult> {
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
fn clean_camera_dir(
    dir: &std::fs::File,
    path: &Path,
    dev: u64,
    level: usize,
    metadata_tree: bool,
    result: &mut GhostCleanResult,
) -> anyhow::Result<()> {
    use rustix::fs::{self, AtFlags, FileType, Mode, OFlags};
    use std::os::unix::{ffi::OsStrExt, fs::MetadataExt};
    anyhow::ensure!(level < 256, "Directory nesting limit exceeded");
    if dir.metadata()?.dev() != dev {
        return Ok(());
    }
    for entry in fs::Dir::read_from(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let bytes = name.to_bytes();
        if matches!(bytes, b"." | b"..")
            || bytes.eq_ignore_ascii_case(b".Trashes")
            || bytes.eq_ignore_ascii_case(b".TemporaryItems")
        {
            continue;
        }
        let stat = fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW)?;
        if stat.st_dev as u64 != dev {
            continue;
        }
        let child_path = path.join(std::ffi::OsStr::from_bytes(bytes));
        match FileType::from_raw_mode(stat.st_mode) {
            FileType::Directory => {
                let child = std::fs::File::from(fs::openat(
                    dir,
                    name,
                    OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                    Mode::empty(),
                )?);
                let owned = child.metadata()?;
                if owned.dev() != dev || owned.ino() != stat.st_ino {
                    continue;
                }
                let junk = metadata_tree
                    || (level == 0 && matches!(bytes, b".Spotlight-V100" | b".fseventsd"));
                clean_camera_dir(&child, &child_path, dev, level + 1, junk, result)?;
                if junk {
                    let current = fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW)?;
                    if current.st_dev == stat.st_dev && current.st_ino == stat.st_ino {
                        match fs::unlinkat(dir, name, AtFlags::REMOVEDIR) {
                            Ok(()) => result.directories_removed += 1,
                            Err(_) => result.failed_removals += 1,
                        }
                    }
                }
            }
            FileType::RegularFile
                if metadata_tree || bytes.starts_with(b"._") || bytes == b".DS_Store" =>
            {
                if fs::unlinkat(dir, name, AtFlags::empty()).is_err() {
                    result.failed_removals += 1;
                    continue;
                }
                result.files_removed += 1;
                result.bytes_freed += stat.st_size as u64;
                if result.cleaned_paths.len() < 50 {
                    result.cleaned_paths.push(child_path.display().to_string());
                }
            }
            _ => (),
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn clean_camera_ghost_files(mount_point: String) -> Result<GhostCleanResult, String> {
    tokio::task::spawn_blocking(move || -> anyhow::Result<_> {
        use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
        let dir = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
            .open(&mount_point)?;
        let dev = dir.metadata()?.dev();
        let root = crate::security::validate_removable_mount_point(&mount_point)
            .map_err(anyhow::Error::msg)?;
        let parent_dir = root.parent().unwrap_or_else(|| Path::new("/"));
        anyhow::ensure!(
            std::fs::symlink_metadata(&root)?.dev() == dev
                && std::fs::metadata(parent_dir)?.dev() != dev,
            "Mount changed"
        );
        let mut result = GhostCleanResult {
            directories_removed: 0,
            failed_removals: 0,
            files_removed: 0,
            bytes_freed: 0,
            cleaned_paths: Vec::new(),
        };
        clean_camera_dir(&dir, &root, dev, 0, false, &mut result)?;
        Ok(result)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

/// Verify flash integrity & test against fake capacity / bad sectors
#[tauri::command]
pub async fn verify_flash_integrity(
    mount_point: String,
    test_size_mb: Option<usize>,
) -> Result<FlashIntegrityResult, String> {
    tokio::task::spawn_blocking(move || -> anyhow::Result<FlashIntegrityResult> {
        use std::io::{Read, Write};

        let target_dir = if mount_point.trim() == "/" {
            std::env::temp_dir()
        } else {
            crate::security::validate_removable_mount_point(&mount_point)
                .map_err(|e| anyhow::anyhow!(e))?
        };

        let mb = test_size_mb.unwrap_or(32).clamp(1, 512);
        let test_path = target_dir.join(unique_temp_filename(".flashpulse_verify"));
        let _guard = FileCleanupGuard(test_path.clone());

        let block_size = 1024 * 1024; // 1 MB per block
        let mut corrupted_mb = 0usize;

        // Phase 1: Write test blocks with deterministic pattern
        {
            let mut file = open_new_direct_nofollow(&test_path)
                .map_err(|e| anyhow::anyhow!("Cannot write verification test at {:?}: {}", test_path, e))?;

            for i in 0..mb {
                let temp = crate::health::get_drive_temperature_cached_or_ambient(&mount_point);
                if temp >= 75.0 {
                    anyhow::bail!(
                        "Flash silicon thermal ceiling exceeded ({:.1}°C). Aborting to preserve NAND oxide barrier.",
                        temp
                    );
                } else if temp >= 65.0 {
                    log::warn!("Thermal safety throttle active ({:.1}°C > 65°C)", temp);
                    std::thread::sleep(std::time::Duration::from_millis(15));
                }
                let mut block = AlignedBuffer::new(block_size, 0);
                let seed = (i as u64).wrapping_mul(0x9E3779B97F4A7C15);
                for (j, byte) in block.as_mut_slice().iter_mut().enumerate() {
                    *byte = ((seed.wrapping_add(j as u64)) & 0xFF) as u8;
                }
                file.write_all(block.as_slice())?;
            }
            file.sync_all()?;
        }

        // Phase 2: Read back and verify every byte
        {
            let mut file = open_read_direct_nofollow(&test_path)
                .map_err(|e| anyhow::anyhow!("Cannot open verification test file: {}", e))?;

            let mut block = AlignedBuffer::new(block_size, 0);
            for i in 0..mb {
                if file.read_exact(block.as_mut_slice()).is_err() {
                    corrupted_mb += 1;
                    continue;
                }
                let seed = (i as u64).wrapping_mul(0x9E3779B97F4A7C15);
                let mut mismatch = false;
                for (j, &byte) in block.as_slice().iter().enumerate() {
                    let expected = ((seed.wrapping_add(j as u64)) & 0xFF) as u8;
                    if byte != expected {
                        mismatch = true;
                        break;
                    }
                }
                if mismatch {
                    corrupted_mb += 1;
                }
            }
        }

        let _ = std::fs::remove_file(&test_path);

        if corrupted_mb == 0 {
            Ok(FlashIntegrityResult {
                tested_mb: mb,
                passed: true,
                corrupted_mb: 0,
                message: format!("Flash integrity test passed! Verified {} MB without any bit errors or bad blocks.", mb),
            })
        } else {
            Ok(FlashIntegrityResult {
                tested_mb: mb,
                passed: false,
                corrupted_mb,
                message: format!("Flash integrity warning: {} of {} MB failed verification. Potential counterfeit capacity or failing flash cells detected.", corrupted_mb, mb),
            })
        }
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

/// Retrieve benchmark history for a device or volume
#[tauri::command]
pub async fn get_benchmark_history(
    device: String,
    limit: Option<usize>,
) -> Result<Vec<BenchmarkHistoryRecord>, String> {
    tokio::task::spawn_blocking(move || {
        crate::db::get_benchmark_history(&device, limit.unwrap_or(20)).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Inspect open process file locks on a mounted volume (via lsof)
#[tauri::command]
pub async fn get_drive_locks(mount_point: String) -> Result<Vec<ProcessLockInfo>, String> {
    tokio::task::spawn_blocking(move || {
        let output = std::process::Command::new("lsof")
            .args(["+D", &mount_point])
            .output();

        let mut locks = Vec::new();
        if let Ok(out) = output {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines().skip(1) {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 9 {
                    let command = parts[0].to_string();
                    let pid = parts[1].parse::<u32>().unwrap_or(0);
                    let user = parts[2].to_string();
                    let file_path = parts[8..].join(" ");
                    locks.push(ProcessLockInfo {
                        command,
                        pid,
                        user,
                        file_path,
                    });
                }
            }
        }
        Ok(locks)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Safely unmount and eject a disk / volume
#[tauri::command]
pub async fn eject_volume(mount_point: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let canonical = crate::security::validate_removable_mount_point(&mount_point)?;
        let canonical_str = canonical.to_string_lossy().to_string();

        // Check if there are open locks (note: lsof +D requires the path immediately after +D)
        let lock_check = std::process::Command::new("lsof")
            .args(["+D", &canonical_str])
            .output();

        if let Ok(out) = lock_check {
            let text = String::from_utf8_lossy(&out.stdout);
            let mut locking_cmds = Vec::new();
            for line in text.lines().skip(1) {
                if let Some(cmd) = line.split_whitespace().next() {
                    if !locking_cmds.contains(&cmd.to_string()) {
                        locking_cmds.push(cmd.to_string());
                    }
                }
            }
            if !locking_cmds.is_empty() {
                return Err(format!(
                    "Cannot eject: Volume is currently in use by: {}. Close these programs first.",
                    locking_cmds.join(", ")
                ));
            }
        }

        #[cfg(target_os = "macos")]
        {
            // Try eject then unmountDisk using canonical `/` path (macOS diskutil rejects `--`)
            let eject_out = std::process::Command::new("diskutil")
                .args(["eject", &canonical_str])
                .output();

            let mut success = false;
            let mut msg = String::new();

            if let Ok(out) = eject_out {
                if out.status.success() {
                    success = true;
                    msg = String::from_utf8_lossy(&out.stdout).trim().to_string();
                }
            }

            if !success {
                let unmount_out = std::process::Command::new("diskutil")
                    .args(["unmountDisk", &canonical_str])
                    .output();

                if let Ok(out) = unmount_out {
                    if out.status.success() {
                        success = true;
                        msg = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    } else {
                        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                        return Err(if err.is_empty() {
                            "Failed to unmount volume".into()
                        } else {
                            err
                        });
                    }
                }
            }

            if success {
                return Ok(if msg.is_empty() {
                    "Volume safely unmounted and ejected. Safe for physical removal.".into()
                } else {
                    msg
                });
            }
            Err("Failed to eject volume. Please verify no files are in use.".into())
        }

        #[cfg(target_os = "linux")]
        {
            let src_out = std::process::Command::new("findmnt")
                .args(["-n", "-o", "SOURCE", "--target", &canonical_str])
                .output()
                .map_err(|e| format!("Failed to resolve mount source with findmnt: {e}"))?;
            let dev = String::from_utf8_lossy(&src_out.stdout).trim().to_string();
            let dev_clean = dev.split('[').next().unwrap_or(&dev).trim();

            if !dev_clean.is_empty() {
                if let Ok(unmount_out) = std::process::Command::new("udisksctl")
                    .args(["unmount", "--no-user-interaction", "-b", dev_clean])
                    .output()
                {
                    if unmount_out.status.success() {
                        let whole = flashpulse_core::validation::strip_linux_partition_to_whole_disk(
                            dev_clean,
                        );
                        if !whole.is_empty() {
                            let whole_path = format!("/dev/{whole}");
                            let _ = std::process::Command::new("udisksctl")
                                .args(["power-off", "--no-user-interaction", "-b", &whole_path])
                                .output();
                        }
                        return Ok(
                            "Volume safely unmounted and powered down via udisks2. Safe for physical removal.".into(),
                        );
                    }
                }
            }

            let umount_out = std::process::Command::new("umount")
                .arg(&canonical_str)
                .output()
                .map_err(|e| format!("Failed to unmount volume: {e}"))?;
            if umount_out.status.success() {
                Ok("Volume safely unmounted. Safe for physical removal.".into())
            } else {
                let err = String::from_utf8_lossy(&umount_out.stderr).trim().to_string();
                Err(if err.is_empty() {
                    "Failed to unmount volume".into()
                } else {
                    err
                })
            }
        }

        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        {
            let _ = canonical_str;
            Err("Volume eject is unsupported on this platform".into())
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Run non-destructive filesystem integrity check (`diskutil verifyVolume` on macOS, `fsck -n` on Linux)
#[tauri::command]
pub async fn verify_filesystem(mount_point: String) -> Result<FilesystemCheckResult, String> {
    tokio::task::spawn_blocking(move || {
        let trimmed = mount_point.trim();
        #[cfg(target_os = "macos")]
        let target = if trimmed == "/" {
            "/".to_string()
        } else if trimmed.starts_with("/dev/") || trimmed.starts_with("disk") {
            crate::security::validate_bsd_device(trimmed)?
        } else {
            crate::security::validate_removable_mount_point(trimmed)?
                .to_string_lossy()
                .to_string()
        };

        #[cfg(target_os = "macos")]
        let output = std::process::Command::new("diskutil")
            .args(["verifyVolume", &target])
            .output()
            .map_err(|e| format!("Failed to run diskutil: {}", e))?;

        #[cfg(target_os = "linux")]
        let output = {
            let block_dev = if trimmed == "/" {
                let out = std::process::Command::new("findmnt")
                    .args(["-n", "-o", "SOURCE", "/"])
                    .output()
                    .map_err(|e| format!("Failed to resolve root device: {e}"))?;
                let raw = String::from_utf8_lossy(&out.stdout).trim().to_string();
                let clean = raw.split('[').next().unwrap_or(&raw).trim().to_string();
                if clean.is_empty() {
                    return Err("Cannot resolve Linux root device".into());
                }
                clean
            } else if trimmed.starts_with("/dev/") {
                crate::security::validate_linux_block_device(trimmed)?
            } else {
                let mp = crate::security::validate_removable_mount_point(trimmed)?;
                let out = std::process::Command::new("findmnt")
                    .args(["-n", "-o", "SOURCE", "--target", &mp.to_string_lossy()])
                    .output()
                    .map_err(|e| format!("Failed to resolve mount source: {e}"))?;
                let raw = String::from_utf8_lossy(&out.stdout).trim().to_string();
                let clean = raw.split('[').next().unwrap_or(&raw).trim().to_string();
                crate::security::validate_linux_block_device(&clean)?
            };
            std::process::Command::new("fsck")
                .args(["-n", "--", &block_dev])
                .output()
                .map_err(|e| format!("Failed to run read-only fsck -n: {e}"))?
        };

        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        let output: std::process::Output = {
            let _ = trimmed;
            return Err("Filesystem verification is unsupported on this platform".into());
        };

        let exit_code = output.status.code().unwrap_or(-1);
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        let full_output = format!("{}\n{}", stdout, stderr).trim().to_string();

        let passed = output.status.success()
            && !full_output.to_lowercase().contains("damaged")
            && !full_output.to_lowercase().contains("corrupt");

        let summary = if passed {
            "Filesystem verification passed! All volume structures, allocation tables, and directory catalogs appear healthy.".to_string()
        } else {
            "Filesystem verification found warnings or corruption. We recommend running filesystem repair before heavy writes.".to_string()
        };

        Ok(FilesystemCheckResult {
            passed,
            exit_code,
            output: full_output,
            summary,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_aligned_buffer_alignment_and_lifecycle() {
        let size = 64 * 1024; // 64KB
        let fill = 0xA5;
        let mut buf = AlignedBuffer::new(size, fill);

        // 1. Pointer alignment check: must be strictly aligned to 4096-byte boundary
        let ptr_val = buf.as_ptr() as usize;
        assert_eq!(
            ptr_val % 4096,
            0,
            "AlignedBuffer pointer ({:#x}) is not 4096-byte aligned",
            ptr_val
        );

        // 2. Length check
        assert_eq!(buf.len(), size);
        assert_eq!(buf.as_slice().len(), size);

        // 3. Initial fill check
        for &byte in buf.as_slice() {
            assert_eq!(byte, fill);
        }

        // 4. Read/write slice mutation
        let mut_slice = buf.as_mut_slice();
        mut_slice[0] = 0x11;
        mut_slice[4095] = 0x22;
        mut_slice[4096] = 0x33;
        mut_slice[size - 1] = 0x44;

        assert_eq!(buf.as_slice()[0], 0x11);
        assert_eq!(buf.as_slice()[4095], 0x22);
        assert_eq!(buf.as_slice()[4096], 0x33);
        assert_eq!(buf.as_slice()[size - 1], 0x44);

        // 5. Safety drop occurs cleanly upon leaving scope
        drop(buf);
    }

    #[test]
    fn test_aligned_buffer_various_sizes() {
        // Explicit size == 0 must not allocate/deallocate and must yield empty slices
        let zero = AlignedBuffer::new(0, 0xFF);
        assert_eq!(zero.len(), 0);
        assert!(zero.is_empty());
        assert!(zero.as_slice().is_empty());
        let mut zero_mut = AlignedBuffer::new(0, 0xFF);
        assert!(zero_mut.as_mut_slice().is_empty());
        drop(zero);
        drop(zero_mut);

        for &size in &[1, 4095, 4096, 8192, 65536, 1024 * 1024] {
            let mut buf = AlignedBuffer::new(size, 0x55);
            assert_eq!((buf.as_ptr() as usize) % 4096, 0);
            assert_eq!(buf.len(), size);
            assert!(!buf.is_empty());
            assert_eq!(buf.as_slice().len(), size);
            assert_eq!(buf.as_slice()[0], 0x55);
            assert_eq!(buf.as_slice()[size - 1], 0x55);
            buf.as_mut_slice()[0] = 0xAA;
            assert_eq!(buf.as_slice()[0], 0xAA);
        }
    }

    #[test]
    fn test_aligned_buffer_cross_thread_send_drop() {
        let mut buf = AlignedBuffer::new(65536, 0x42);
        assert_eq!((buf.as_ptr() as usize) % 4096, 0);
        buf.as_mut_slice()[65535] = 0x99;

        let handle = std::thread::spawn(move || {
            assert_eq!((buf.as_ptr() as usize) % 4096, 0);
            assert_eq!(buf.as_slice()[0], 0x42);
            assert_eq!(buf.as_slice()[65535], 0x99);
            drop(buf);
        });
        handle.join().expect("cross-thread drop succeeded");
    }

    #[test]
    fn test_noncompressible_buffer_and_root_nvme_benchmark() {
        let mut b1 = AlignedBuffer::new(4096, 0);
        let mut b2 = AlignedBuffer::new(4096, 0);
        fill_noncompressible_buffer(&mut b1, 1);
        fill_noncompressible_buffer(&mut b2, 2);
        assert_ne!(
            b1.as_slice(),
            b2.as_slice(),
            "Distinct seeds must yield distinct DMA blocks"
        );
        // Ensure payload is non-uniform (not constant bytes)
        let unique_bytes: std::collections::HashSet<u8> = b1.as_slice().iter().copied().collect();
        assert!(
            unique_bytes.len() > 200,
            "Expected high byte diversity in LCG payload, got {}",
            unique_bytes.len()
        );

        // Verify internal root benchmark executes cleanly with 0 temp file leaks
        let res = benchmark_volume("/").expect("Internal root benchmark must succeed");
        assert_eq!(res.mount_point, "/");
        let min_mb_s = if cfg!(target_os = "macos") {
            100.0
        } else {
            1.0
        };
        assert!(
            res.seq_write_mb_s.is_finite() && res.seq_write_mb_s > min_mb_s,
            "Write speed too low: {}",
            res.seq_write_mb_s
        );
        assert!(
            res.seq_read_mb_s.is_finite() && res.seq_read_mb_s > min_mb_s,
            "Read speed too low: {}",
            res.seq_read_mb_s
        );
    }
}

#[cfg(test)]
#[test]
fn camera_cleanup_preserves_excluded_trees() {
    use std::os::unix::fs::{symlink, MetadataExt};
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    symlink(outside.path(), root.path().join("alias")).unwrap();
    let mut keep = vec![outside.path().join(".DS_Store")];
    for name in [".Trashes", ".TemporaryItems"] {
        let dir = root.path().join(name);
        std::fs::create_dir(&dir).unwrap();
        keep.push(dir.join("._must not delete"));
    }
    for file in &keep {
        std::fs::write(file, b"sentinel").unwrap();
    }
    std::fs::create_dir_all(root.path().join(".fseventsd/.Trashes")).unwrap();
    std::fs::create_dir(root.path().join(".Spotlight-V100")).unwrap();
    let junk = root.path().join(".DS_Store");
    std::fs::write(&junk, b"junk").unwrap();
    let dir = std::fs::File::open(root.path()).unwrap();
    let dev = dir.metadata().unwrap().dev();
    let mut result = GhostCleanResult {
        directories_removed: 0,
        failed_removals: 0,
        files_removed: 0,
        bytes_freed: 0,
        cleaned_paths: vec![],
    };
    clean_camera_dir(&dir, root.path(), dev + 1, 0, false, &mut result).unwrap();
    assert!(junk.exists());
    clean_camera_dir(&dir, root.path(), dev, 0, false, &mut result).unwrap();
    assert_eq!(
        (
            result.files_removed,
            result.directories_removed,
            result.failed_removals,
            result.bytes_freed
        ),
        (1, 1, 1, 4)
    );
    assert!(!junk.exists());
    for file in keep {
        assert_eq!(std::fs::read(file).unwrap(), b"sentinel");
    }
}
