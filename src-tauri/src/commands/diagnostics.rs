// Tauri command handlers for flash diagnostics and the 6 health tells

use crate::diagnostics;
use crate::types::{FtlPumpingResult, LatencyJitterResult, ReadDisturbResult};
use tauri::command;

#[command]
pub async fn probe_latency_jitter(mount_point: String) -> Result<LatencyJitterResult, String> {
    tokio::task::spawn_blocking(move || diagnostics::probe_latency_jitter(&mount_point))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[command]
pub async fn probe_ftl_pumping(
    mount_point: String,
    cycles: Option<u32>,
) -> Result<FtlPumpingResult, String> {
    tokio::task::spawn_blocking(move || diagnostics::probe_ftl_pumping(&mount_point, cycles))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[command]
pub async fn probe_read_disturb(mount_point: String) -> Result<ReadDisturbResult, String> {
    tokio::task::spawn_blocking(move || diagnostics::probe_read_disturb(&mount_point))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}
