// Tauri commands for TypeSafe JEV System One Integration

use crate::jev::{self, JevDriveTelemetry, JevStatus, JevTriageVerdict};

#[tauri::command]
pub fn get_jev_status() -> Result<JevStatus, String> {
    jev::get_jev_status()
}

#[tauri::command]
pub fn save_jev_key(
    key: String,
    provider_id: Option<String>,
    endpoint_url: Option<String>,
) -> Result<JevStatus, String> {
    if !crate::security::get_runtime_capabilities().supports_byok_network {
        return Err("Provider credentials are unavailable in the offline edition".into());
    }
    jev::save_jev_key(key, provider_id, endpoint_url)
}

#[tauri::command]
pub fn remove_jev_key() -> Result<(), String> {
    jev::remove_jev_key()
}

#[tauri::command]
pub async fn evaluate_drive_with_jev(
    telemetry: JevDriveTelemetry,
) -> Result<JevTriageVerdict, String> {
    tokio::task::spawn_blocking(move || jev::evaluate_telemetry_with_jev(telemetry))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn get_advisor_telemetry_log() -> Result<Vec<crate::jev::AdvisorTelemetryEntry>, String> {
    Ok(jev::get_advisor_telemetry_log())
}

#[tauri::command]
pub fn clear_advisor_telemetry_log() -> Result<(), String> {
    jev::clear_advisor_telemetry_log();
    Ok(())
}
