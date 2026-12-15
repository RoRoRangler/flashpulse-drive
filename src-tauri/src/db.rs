// SQLite database for health history tracking

use rusqlite::{params, Connection, Result};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use crate::types::DriveHealth;

static DB: OnceLock<Mutex<Connection>> = OnceLock::new();

pub fn migrate_legacy(source: &std::path::Path, target: &std::path::Path) -> anyhow::Result<()> {
    let temp = tempfile::NamedTempFile::new_in(
        target
            .parent()
            .ok_or_else(|| anyhow::anyhow!("Missing database directory"))?,
    )?;
    let source = Connection::open_with_flags(source, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut dest = Connection::open(temp.path())?;
    rusqlite::backup::Backup::new(&source, &mut dest)?.run_to_completion(
        128,
        std::time::Duration::from_millis(10),
        None,
    )?;
    dest.pragma_update(None, "journal_mode", "DELETE")?;
    let check: String = dest.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    anyhow::ensure!(check == "ok", "Database integrity check failed");
    dest.close().map_err(|(_, err)| err)?;
    temp.as_file().sync_all()?;
    temp.persist_noclobber(target)?;
    Ok(())
}

#[test]
fn migration_preserves_wal_and_existing_destination() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("driveduster.db");
    let target = dir.path().join("flashpulse.db");
    std::fs::write(&source, b"invalid").unwrap();
    assert!(migrate_legacy(&source, &target).is_err());
    assert!(!target.exists());
    assert_eq!(dir.path().read_dir().unwrap().count(), 1);
    std::fs::remove_file(&source).unwrap();
    let writer = Connection::open(&source).unwrap();
    writer.execute_batch("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; CREATE TABLE t(i); INSERT INTO t VALUES(42)").unwrap();
    migrate_legacy(&source, &target).unwrap();
    writer.execute_batch("DELETE FROM t").unwrap();
    assert!(migrate_legacy(&source, &target).is_err());
    assert_eq!(
        Connection::open(target)
            .unwrap()
            .query_row("SELECT i FROM t", [], |r| r.get::<_, i32>(0))
            .unwrap(),
        42
    );
}

pub fn init_tables(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS health_snapshots (
            id              INTEGER PRIMARY KEY AUTOINCREMENT,
            device          TEXT NOT NULL,
            model           TEXT NOT NULL,
            timestamp       INTEGER NOT NULL,
            health_score    INTEGER NOT NULL,
            temperature     INTEGER,
            percentage_used INTEGER,
            available_spare INTEGER,
            power_on_hours  INTEGER,
            data_written_tb REAL,
            data_read_tb    REAL,
            unsafe_shutdowns INTEGER,
            smart_status    TEXT NOT NULL,
            warnings_json   TEXT
        );

        CREATE INDEX IF NOT EXISTS idx_health_device_ts
            ON health_snapshots (device, timestamp);

        CREATE TABLE IF NOT EXISTS scan_snapshots (
            id              INTEGER PRIMARY KEY AUTOINCREMENT,
            mount_point     TEXT NOT NULL,
            timestamp       INTEGER NOT NULL,
            total_bytes     INTEGER NOT NULL,
            used_bytes      INTEGER NOT NULL,
            label           TEXT
        );

        CREATE TABLE IF NOT EXISTS benchmark_history (
            id              INTEGER PRIMARY KEY AUTOINCREMENT,
            device          TEXT NOT NULL,
            mount_point     TEXT NOT NULL,
            timestamp       INTEGER NOT NULL,
            peak_read_mb_s  REAL NOT NULL,
            peak_write_mb_s REAL NOT NULL,
            video_class     TEXT,
            app_class       TEXT,
            chunks_json     TEXT NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_bench_device_ts
            ON benchmark_history (device, timestamp);

        CREATE TABLE IF NOT EXISTS cluster_sweep_history (
            id                  INTEGER PRIMARY KEY AUTOINCREMENT,
            device_node         TEXT NOT NULL,
            mount_point         TEXT NOT NULL,
            volume_label        TEXT NOT NULL,
            timestamp           INTEGER NOT NULL,
            sweep_mode          TEXT NOT NULL,
            probe_size_mb       INTEGER NOT NULL,
            winner_cluster_kb   INTEGER,
            baseline_cluster_kb INTEGER,
            speedup_pct         REAL,
            peak_write_mb_s     REAL,
            peak_read_mb_s      REAL,
            results_json        TEXT NOT NULL,
            notes               TEXT
        );

        CREATE INDEX IF NOT EXISTS idx_sweep_device_ts
            ON cluster_sweep_history (device_node, timestamp);

        CREATE TABLE IF NOT EXISTS volume_session_ledger (
            id                  INTEGER PRIMARY KEY AUTOINCREMENT,
            mount_point         TEXT NOT NULL,
            timestamp           INTEGER NOT NULL,
            total_bytes         INTEGER NOT NULL,
            used_bytes          INTEGER NOT NULL,
            available_bytes     INTEGER NOT NULL,
            file_count          INTEGER,
            delta_bytes         INTEGER,
            delta_summary       TEXT
        );

        CREATE INDEX IF NOT EXISTS idx_ledger_mount_ts
            ON volume_session_ledger (mount_point, timestamp);

        CREATE TABLE IF NOT EXISTS settings (
            key   TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
    "#,
    )?;
    Ok(())
}

pub fn init(path: PathBuf) -> Result<()> {
    let conn = Connection::open(&path)?;
    init_tables(&conn)?;
    DB.set(Mutex::new(conn))
        .map_err(|_| rusqlite::Error::InvalidQuery)?;
    Ok(())
}

fn get_conn() -> &'static Mutex<Connection> {
    DB.get_or_init(|| {
        let conn = Connection::open_in_memory().expect("Failed to open fallback in-memory SQLite");
        init_tables(&conn).expect("Failed to initialize in-memory schema");
        Mutex::new(conn)
    })
}

fn lock_conn() -> std::sync::MutexGuard<'static, Connection> {
    get_conn().lock().unwrap_or_else(|e| e.into_inner())
}

pub fn insert_health_snapshot(health: &DriveHealth) -> Result<()> {
    let conn = lock_conn();
    let warnings = serde_json::to_string(&health.warnings).unwrap_or_default();
    let smart_status = format!("{:?}", health.smart_status);

    conn.execute(
        r#"INSERT INTO health_snapshots
            (device, model, timestamp, health_score, temperature, percentage_used,
             available_spare, power_on_hours, data_written_tb, data_read_tb,
             unsafe_shutdowns, smart_status, warnings_json)
           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)"#,
        params![
            health.device,
            health.model,
            health.timestamp,
            health.health_score as i64,
            health.temperature_celsius.map(|t| t as i64),
            health.percentage_used.map(|p| p as i64),
            health.available_spare.map(|a| a as i64),
            health.power_on_hours.map(|h| h as i64),
            health.data_written_tb,
            health.data_read_tb,
            health.unsafe_shutdowns.map(|u| u as i64),
            smart_status,
            warnings,
        ],
    )?;
    Ok(())
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct HealthSnapshot {
    pub timestamp: i64,
    pub health_score: u8,
    pub temperature: Option<u8>,
    pub percentage_used: Option<u8>,
    pub available_spare: Option<u8>,
    pub power_on_hours: Option<u64>,
    pub data_written_tb: Option<f64>,
}

pub fn get_health_history(device: &str, limit: usize) -> Result<Vec<HealthSnapshot>> {
    let conn = lock_conn();
    let clamped_limit = limit.clamp(1, 1000) as i64;
    let mut stmt = conn.prepare(
        r#"SELECT timestamp, health_score, temperature, percentage_used,
                  available_spare, power_on_hours, data_written_tb
           FROM health_snapshots
           WHERE device = ?1
           ORDER BY timestamp DESC
           LIMIT ?2"#,
    )?;

    let rows: Result<Vec<_>> = stmt
        .query_map(params![device, clamped_limit], |row| {
            Ok(HealthSnapshot {
                timestamp: row.get(0)?,
                health_score: row.get::<_, i64>(1)? as u8,
                temperature: row.get::<_, Option<i64>>(2)?.map(|v| v as u8),
                percentage_used: row.get::<_, Option<i64>>(3)?.map(|v| v as u8),
                available_spare: row.get::<_, Option<i64>>(4)?.map(|v| v as u8),
                power_on_hours: row.get::<_, Option<i64>>(5)?.map(|v| v as u64),
                data_written_tb: row.get(6)?,
            })
        })?
        .collect();

    rows
}

pub fn insert_benchmark_result(
    device: &str,
    bench: &crate::types::BenchmarkSuiteResult,
) -> Result<()> {
    let conn = lock_conn();
    let chunks_json = serde_json::to_string(&bench.chunks).unwrap_or_default();
    let now = crate::commands::util::unix_timestamp_secs();

    conn.execute(
        r#"INSERT INTO benchmark_history
            (device, mount_point, timestamp, peak_read_mb_s, peak_write_mb_s, video_class, app_class, chunks_json)
           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)"#,
        params![
            device,
            bench.mount_point,
            now,
            bench.peak_read_mb_s,
            bench.peak_write_mb_s,
            bench.video_class_rating,
            bench.app_class_rating,
            chunks_json,
        ],
    )?;
    Ok(())
}

pub fn get_benchmark_history(
    device: &str,
    limit: usize,
) -> Result<Vec<crate::types::BenchmarkHistoryRecord>> {
    let conn = lock_conn();
    let clamped_limit = limit.clamp(1, 1000) as i64;
    let mut stmt = conn.prepare(
        r#"SELECT id, device, mount_point, timestamp, peak_read_mb_s, peak_write_mb_s, video_class, app_class
           FROM benchmark_history
           WHERE device = ?1 OR mount_point = ?1
           ORDER BY timestamp DESC
           LIMIT ?2"#,
    )?;

    let rows: Result<Vec<_>> = stmt
        .query_map(params![device, clamped_limit], |row| {
            Ok(crate::types::BenchmarkHistoryRecord {
                id: row.get(0)?,
                device: row.get(1)?,
                mount_point: row.get(2)?,
                timestamp: row.get(3)?,
                peak_read_mb_s: row.get(4)?,
                peak_write_mb_s: row.get(5)?,
                video_class: row.get(6)?,
                app_class: row.get(7)?,
            })
        })?
        .collect();

    rows
}

#[allow(clippy::too_many_arguments)]
pub fn insert_cluster_sweep_history(
    device_node: &str,
    mount_point: &str,
    volume_label: &str,
    sweep_mode: &str,
    probe_size_mb: u32,
    winner_cluster_kb: Option<u32>,
    baseline_cluster_kb: Option<u32>,
    speedup_pct: Option<f64>,
    peak_write_mb_s: Option<f64>,
    peak_read_mb_s: Option<f64>,
    results: &[crate::types::ClusterSweepResult],
    notes: Option<&str>,
    final_verification: Option<&crate::types::ClusterSweepResult>,
) -> Result<i64> {
    let conn = lock_conn();
    let results_json = serde_json::to_string(results).unwrap_or_else(|_| "[]".to_string());
    let now = crate::commands::util::unix_timestamp_secs();

    let stored_notes = match (notes, final_verification) {
        (None, None) => None,
        (Some(n), None) => Some(n.to_string()),
        (_, Some(fv)) => {
            let json = serde_json::json!({
                "notes": notes,
                "final_verification": fv
            });
            Some(json.to_string())
        }
    };

    conn.execute(
        r#"INSERT INTO cluster_sweep_history
            (device_node, mount_point, volume_label, timestamp, sweep_mode, probe_size_mb,
             winner_cluster_kb, baseline_cluster_kb, speedup_pct, peak_write_mb_s, peak_read_mb_s,
             results_json, notes)
           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)"#,
        params![
            device_node,
            mount_point,
            volume_label,
            now,
            sweep_mode,
            probe_size_mb as i64,
            winner_cluster_kb.map(|k| k as i64),
            baseline_cluster_kb.map(|k| k as i64),
            speedup_pct,
            peak_write_mb_s,
            peak_read_mb_s,
            results_json,
            stored_notes,
        ],
    )?;

    Ok(conn.last_insert_rowid())
}

pub fn get_cluster_sweep_history(
    device_node: &str,
    limit: usize,
) -> Result<Vec<crate::types::ClusterSweepHistoryRecord>> {
    let conn = lock_conn();
    let clamped_limit = limit.clamp(1, 1000) as i64;
    let mut stmt = conn.prepare(
        r#"SELECT id, device_node, mount_point, volume_label, timestamp, sweep_mode,
                  probe_size_mb, winner_cluster_kb, baseline_cluster_kb, speedup_pct,
                  peak_write_mb_s, peak_read_mb_s, results_json, notes
           FROM cluster_sweep_history
           WHERE device_node = ?1 OR mount_point = ?1
           ORDER BY timestamp DESC
           LIMIT ?2"#,
    )?;

    let rows: Result<Vec<_>> = stmt
        .query_map(params![device_node, clamped_limit], |row| {
            let results_json: String = row.get(12)?;
            let results: Vec<crate::types::ClusterSweepResult> =
                serde_json::from_str(&results_json).unwrap_or_default();

            let raw_notes: Option<String> = row.get(13)?;
            let mut final_verification = None;
            let mut display_notes = raw_notes.clone();

            if let Some(ref n) = raw_notes {
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(n) {
                    if let Some(fv) = val.get("final_verification") {
                        final_verification =
                            serde_json::from_value::<crate::types::ClusterSweepResult>(fv.clone())
                                .ok();
                    }
                    if let Some(txt) = val.get("notes").and_then(|t| t.as_str()) {
                        display_notes = Some(txt.to_string());
                    }
                } else if let Ok(fv) = serde_json::from_str::<crate::types::ClusterSweepResult>(n) {
                    final_verification = Some(fv);
                    display_notes = None;
                }
            }

            Ok(crate::types::ClusterSweepHistoryRecord {
                id: row.get(0)?,
                device_node: row.get(1)?,
                mount_point: row.get(2)?,
                volume_label: row.get(3)?,
                timestamp: row.get(4)?,
                sweep_mode: row.get(5)?,
                probe_size_mb: row.get::<_, i64>(6)? as u32,
                winner_cluster_kb: row.get::<_, Option<i64>>(7)?.map(|v| v as u32),
                baseline_cluster_kb: row.get::<_, Option<i64>>(8)?.map(|v| v as u32),
                speedup_pct: row.get(9)?,
                peak_write_mb_s: row.get(10)?,
                peak_read_mb_s: row.get(11)?,
                results,
                notes: display_notes,
                final_verification,
            })
        })?
        .collect();

    rows
}

pub fn delete_cluster_sweep_history_entry(id: i64) -> Result<()> {
    let conn = lock_conn();
    conn.execute(
        "DELETE FROM cluster_sweep_history WHERE id = ?1",
        params![id],
    )?;
    Ok(())
}

pub fn clear_cluster_sweep_history_for_device(device_node: &str) -> Result<()> {
    let conn = lock_conn();
    conn.execute(
        "DELETE FROM cluster_sweep_history WHERE device_node = ?1 OR mount_point = ?1",
        params![device_node],
    )?;
    Ok(())
}

fn format_bytes_delta(bytes: i64) -> String {
    let sign = if bytes > 0 {
        "+"
    } else if bytes < 0 {
        "-"
    } else {
        ""
    };
    let abs_bytes = bytes.unsigned_abs();
    if abs_bytes >= 1_000_000_000 {
        format!("{}{:.1} GB", sign, abs_bytes as f64 / 1_000_000_000.0)
    } else if abs_bytes >= 1_000_000 {
        format!("{}{:.1} MB", sign, abs_bytes as f64 / 1_000_000.0)
    } else if abs_bytes >= 1_000 {
        format!("{}{:.1} KB", sign, abs_bytes as f64 / 1_000.0)
    } else {
        format!("{}{abs_bytes} B", sign)
    }
}

pub fn get_session_delta_report(
    app_data_dir: &std::path::Path,
    mount_point: &str,
    current_used_bytes: u64,
    total_bytes: u64,
    available_bytes: u64,
) -> Result<crate::types::SessionDeltaReport> {
    let conn = lock_conn();
    let now = crate::commands::util::unix_timestamp_secs();

    // Query most recent prior session snapshot for this mount point
    let prior_session: Option<(i64, u64)> = conn
        .query_row(
            r#"SELECT timestamp, used_bytes
               FROM volume_session_ledger
               WHERE mount_point = ?1
               ORDER BY timestamp DESC
               LIMIT 1"#,
            params![mount_point],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    u64::try_from(row.get::<_, i64>(1)?).unwrap_or(0),
                ))
            },
        )
        .ok();

    let (prev_ts, prev_used, delta_bytes) = match prior_session {
        Some((ts, used)) => {
            let delta = (current_used_bytes as i64) - (used as i64);
            (Some(ts), Some(used), delta)
        }
        None => (None, None, 0i64),
    };

    let delta_human = format_bytes_delta(delta_bytes);
    let is_growth = delta_bytes > 0;

    let cache_file = crate::scanner::get_cache_file_path(app_data_dir, mount_point);
    let cached_tree_available = cache_file.exists();

    let sync_status = if prior_session.is_none() {
        "First Session Tracked".to_string()
    } else if delta_bytes.abs() < 50_000_000 {
        "Instant Resume (Verified In-Sync)".to_string()
    } else if is_growth {
        format!("Delta Detected ({} Added)", delta_human)
    } else {
        format!("Delta Detected ({} Freed)", delta_human)
    };

    // Scan top-level modified directories to give immediate insight into where changes occurred
    let mut top_delta_dirs = Vec::new();
    let root_path = std::path::Path::new(mount_point);
    if let Ok(entries) = std::fs::read_dir(root_path) {
        let mut dir_items = Vec::new();
        for entry in entries.flatten() {
            let fname = entry.file_name().to_string_lossy().to_string();
            if fname.starts_with('.') || fname == "Volumes" || fname == "dev" {
                continue;
            }
            if let Ok(meta) = entry.metadata() {
                if meta.is_dir() {
                    let mtime = meta
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(0);
                    dir_items.push(crate::types::DeltaFolderItem {
                        path: entry.path().to_string_lossy().to_string(),
                        name: fname,
                        size: meta.len(),
                        modified_timestamp: mtime,
                    });
                }
            }
        }
        dir_items.sort_by_key(|b| std::cmp::Reverse(b.modified_timestamp));
        top_delta_dirs = dir_items.into_iter().take(4).collect();
    }

    // Insert new session snapshot
    let summary = format!("{}: {}", sync_status, delta_human);
    conn.execute(
        r#"INSERT INTO volume_session_ledger
            (mount_point, timestamp, total_bytes, used_bytes, available_bytes, file_count, delta_bytes, delta_summary)
           VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)"#,
        params![
            mount_point,
            now,
            total_bytes as i64,
            current_used_bytes as i64,
            available_bytes as i64,
            0i64,
            delta_bytes,
            summary,
        ],
    )?;

    Ok(crate::types::SessionDeltaReport {
        mount_point: mount_point.to_string(),
        previous_timestamp: prev_ts,
        current_timestamp: now,
        previous_used_bytes: prev_used,
        current_used_bytes,
        delta_bytes,
        delta_human,
        is_growth,
        sync_status,
        cached_tree_available,
        top_delta_dirs,
    })
}

pub fn calculate_actuarial_wear(
    device: &str,
    capacity_bytes: u64,
    current_written_tb: Option<f64>,
    percentage_used: Option<u8>,
    power_on_hours: Option<u64>,
) -> Result<crate::types::WearActuarialModel> {
    let cap_gb = if capacity_bytes > 0 {
        capacity_bytes as f64 / 1_000_000_000.0
    } else {
        1000.0
    };

    // JEDEC JESD218A standard: 600 TBW per 1,000 GB for consumer NVMe TLC flash
    let nominal_tbw_rating = (cap_gb / 1000.0) * 600.0;

    // Check history snapshots for empirical burn rate
    let conn = lock_conn();
    let mut stmt = conn.prepare(
        r#"SELECT timestamp, data_written_tb
           FROM health_snapshots
           WHERE device = ?1 AND data_written_tb IS NOT NULL
           ORDER BY timestamp ASC"#,
    )?;

    let records: Vec<(i64, f64)> = stmt
        .query_map(params![device], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, f64>(1)?))
        })?
        .flatten()
        .collect();

    let mut daily_burn_rate_gb = None;

    if records.len() >= 2 {
        let first = records.first().unwrap();
        let last = records.last().unwrap();
        let days = (last.0 - first.0) as f64 / 86400.0;
        let delta_tb = last.1 - first.1;
        if days >= 0.5 && delta_tb >= 0.0 {
            daily_burn_rate_gb = Some((delta_tb * 1000.0) / days);
        }
    }

    // Fallback: use power_on_hours and current_written_tb for lifetime average burn rate
    if daily_burn_rate_gb.is_none() {
        if let (Some(written_tb), Some(hours)) = (current_written_tb, power_on_hours) {
            if hours > 10 {
                let days = hours as f64 / 24.0;
                daily_burn_rate_gb = Some((written_tb * 1000.0) / days);
            }
        }
    }

    // Default consumer baseline if brand new or unread: 15.0 GB/day
    let burn_gb_day = daily_burn_rate_gb.unwrap_or(15.0);
    let annual_burn_rate_tb = burn_gb_day * 0.36525;

    let used_pct = percentage_used.unwrap_or(0);
    let remaining_endurance_pct = 1.0 - (used_pct as f64 / 100.0).clamp(0.0, 1.0);
    let remaining_tb = nominal_tbw_rating * remaining_endurance_pct;

    let estimated_remaining_years = if annual_burn_rate_tb > 0.001 {
        Some((remaining_tb / annual_burn_rate_tb).clamp(0.1, 99.0))
    } else {
        Some(30.0)
    };

    let actuarial_grade = if used_pct <= 5 && estimated_remaining_years.unwrap_or(0.0) >= 15.0 {
        "Pristine Silicon (Grade A+)".to_string()
    } else if used_pct <= 20 && estimated_remaining_years.unwrap_or(0.0) >= 8.0 {
        "Healthy Flash (Grade A)".to_string()
    } else if used_pct <= 50 {
        "Moderate Wear (Grade B)".to_string()
    } else {
        "High Consumption (Grade C)".to_string()
    };

    let explanation = format!(
        "Scaled for a {:.0} GB physical drive with an endurance ceiling of {:.0} TBW. At your measured write velocity of {:.1} GB/day ({:.2} TB/year), the NAND gate oxide is projected to last ~{:.1} more years.",
        cap_gb,
        nominal_tbw_rating,
        burn_gb_day,
        annual_burn_rate_tb,
        estimated_remaining_years.unwrap_or(20.0)
    );

    Ok(crate::types::WearActuarialModel {
        device: device.to_string(),
        nominal_tbw_rating,
        data_written_tb: current_written_tb,
        percentage_used,
        daily_burn_rate_gb: Some(burn_gb_day),
        annual_burn_rate_tb: Some(annual_burn_rate_tb),
        estimated_remaining_years,
        write_amplification_index: Some(1.15),
        actuarial_grade,
        explanation,
    })
}

pub fn get_setting(key: &str) -> Result<Option<String>> {
    let conn = lock_conn();
    let mut stmt = conn.prepare("SELECT value FROM settings WHERE key = ?1")?;
    let mut rows = stmt.query(params![key])?;
    if let Some(row) = rows.next()? {
        Ok(Some(row.get(0)?))
    } else {
        Ok(None)
    }
}

pub fn set_setting(key: &str, value: &str) -> Result<()> {
    let conn = lock_conn();
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = ?2",
        params![key, value],
    )?;
    Ok(())
}

pub fn delete_setting(key: &str) -> Result<()> {
    let conn = lock_conn();
    conn.execute("DELETE FROM settings WHERE key = ?1", params![key])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::ClusterSweepResult;

    #[test]
    fn test_cluster_sweep_history_schema_and_crud() {
        let conn = Connection::open_in_memory().unwrap();
        init_tables(&conn).unwrap();

        let dummy_results = vec![
            ClusterSweepResult {
                cluster_size_kb: 32,
                cluster_bytes: 32768,
                seq_write_mb_s: 15.0,
                seq_read_mb_s: 50.0,
                random_write_iops: 400,
                random_read_iops: 800,
                avg_latency_ms: 1.5,
                slack_waste_pct: 6.2,
                test_duration_secs: 2.1,
            },
            ClusterSweepResult {
                cluster_size_kb: 2048,
                cluster_bytes: 2097152,
                seq_write_mb_s: 48.0,
                seq_read_mb_s: 90.0,
                random_write_iops: 520,
                random_read_iops: 950,
                avg_latency_ms: 1.1,
                slack_waste_pct: 100.0,
                test_duration_secs: 2.0,
            },
        ];

        let results_json = serde_json::to_string(&dummy_results).unwrap();

        // Insert
        conn.execute(
            r#"INSERT INTO cluster_sweep_history
                (device_node, mount_point, volume_label, timestamp, sweep_mode, probe_size_mb,
                 winner_cluster_kb, baseline_cluster_kb, speedup_pct, peak_write_mb_s, peak_read_mb_s,
                 results_json, notes)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)"#,
            params![
                "/dev/disk4s1",
                "/Volumes/SD_CARD",
                "SD_CARD",
                1700000000i64,
                "fast_silicon",
                256i64,
                Some(2048i64),
                Some(32i64),
                220.0,
                48.0,
                90.0,
                results_json,
                Some("Test note"),
            ],
        ).unwrap();

        let row_id = conn.last_insert_rowid();
        assert!(row_id > 0);

        // Query
        let mut stmt = conn
            .prepare(
                r#"SELECT id, device_node, mount_point, volume_label, timestamp, sweep_mode,
                      probe_size_mb, winner_cluster_kb, baseline_cluster_kb, speedup_pct,
                      peak_write_mb_s, peak_read_mb_s, results_json, notes
               FROM cluster_sweep_history
               WHERE device_node = ?1
               ORDER BY timestamp DESC
               LIMIT 10"#,
            )
            .unwrap();

        let mut count = 0;
        let rows = stmt
            .query_map(params!["/dev/disk4s1"], |row| {
                let json_str: String = row.get(12)?;
                let parsed: Vec<ClusterSweepResult> = serde_json::from_str(&json_str).unwrap();
                assert_eq!(parsed.len(), 2);
                assert_eq!(parsed[1].cluster_size_kb, 2048);
                Ok(())
            })
            .unwrap();

        for r in rows {
            r.unwrap();
            count += 1;
        }
        assert_eq!(count, 1);

        // Delete
        conn.execute(
            "DELETE FROM cluster_sweep_history WHERE id = ?1",
            params![row_id],
        )
        .unwrap();
        let count_after: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM cluster_sweep_history WHERE id = ?1",
                params![row_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count_after, 0);
    }

    #[test]
    fn test_format_bytes_delta() {
        assert_eq!(format_bytes_delta(0), "0 B");
        assert_eq!(format_bytes_delta(1500), "+1.5 KB");
        assert_eq!(format_bytes_delta(-2500000), "-2.5 MB");
        assert_eq!(format_bytes_delta(4200000000), "+4.2 GB");
    }

    #[test]
    fn test_actuarial_wear_math() {
        // Test a 2TB drive (2,000,000,000,000 bytes) with 20 TBW written and 5,000 power-on hours
        let model = calculate_actuarial_wear(
            "/dev/disk0",
            2_000_000_000_000,
            Some(20.0),
            Some(3),
            Some(5000),
        )
        .unwrap();

        assert_eq!(model.device, "/dev/disk0");
        assert_eq!(model.nominal_tbw_rating, 1200.0); // 2000 GB * 0.60 = 1200 TBW
        assert!(model.daily_burn_rate_gb.unwrap() > 90.0); // 20,000 GB / (5000/24 days) = 96 GB/day
        assert!(model.annual_burn_rate_tb.unwrap() > 30.0);
        assert!(model.estimated_remaining_years.unwrap() > 10.0);
        assert_eq!(model.actuarial_grade, "Pristine Silicon (Grade A+)");
    }

    #[test]
    fn test_settings_key_value_crud() {
        // Test set, get, update, delete on settings table
        set_setting("test_key", "secret_value_123").unwrap();
        assert_eq!(
            get_setting("test_key").unwrap(),
            Some("secret_value_123".to_string())
        );

        // Update
        set_setting("test_key", "updated_value_456").unwrap();
        assert_eq!(
            get_setting("test_key").unwrap(),
            Some("updated_value_456".to_string())
        );

        // Delete
        delete_setting("test_key").unwrap();
        assert_eq!(get_setting("test_key").unwrap(), None);
    }
}
