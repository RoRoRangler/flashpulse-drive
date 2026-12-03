// Hygiene Tauri commands

use crate::hygiene;
use crate::types::{CacheEntry, DuplicateGroup, LargeFile, SnapshotInfo};

#[tauri::command]
pub async fn find_large_files(
    path: String,
    min_size_mb: Option<f64>,
    max_results: Option<usize>,
) -> Result<Vec<LargeFile>, String> {
    let min_bytes = (min_size_mb.unwrap_or(100.0) * 1024.0 * 1024.0) as u64;
    let limit = max_results.unwrap_or(500);

    tokio::task::spawn_blocking(move || {
        hygiene::find_large_files(std::path::Path::new(&path), min_bytes, limit)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn find_duplicates(
    path: String,
    min_size_kb: Option<f64>,
) -> Result<Vec<DuplicateGroup>, String> {
    let min_bytes = (min_size_kb.unwrap_or(1.0) * 1024.0) as u64;

    tokio::task::spawn_blocking(move || {
        hygiene::find_duplicates(std::path::Path::new(&path), min_bytes)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn scan_caches() -> Result<Vec<CacheEntry>, String> {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/Users".into());

    tokio::task::spawn_blocking(move || hygiene::scan_caches(std::path::Path::new(&home)))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_time_machine_snapshots() -> Result<Vec<SnapshotInfo>, String> {
    if !crate::security::get_runtime_capabilities().supports_tm_snapshots {
        return Err("Snapshots are unavailable in this edition".into());
    }
    tokio::task::spawn_blocking(hygiene::list_time_machine_snapshots)
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_time_machine_snapshot(name: String) -> Result<(), String> {
    if !crate::security::get_runtime_capabilities().supports_tm_snapshots {
        return Err("Snapshots are unavailable in this edition".into());
    }
    tokio::task::spawn_blocking(move || hygiene::delete_time_machine_snapshot(&name))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn find_old_downloads(older_than_days: Option<u64>) -> Result<Vec<LargeFile>, String> {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/Users".into());
    let days = older_than_days.unwrap_or(90);

    tokio::task::spawn_blocking(move || {
        hygiene::find_old_downloads(std::path::Path::new(&home), days)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_storage_insights(
    mount_point: Option<String>,
) -> Result<Vec<hygiene::StorageInsight>, String> {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/Users".into());
    tokio::task::spawn_blocking(move || {
        hygiene::get_storage_insights(std::path::Path::new(&home), mount_point.as_deref())
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}
