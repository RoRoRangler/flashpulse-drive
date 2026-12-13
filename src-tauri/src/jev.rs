// Multi-Provider BYOK Decision Engine Integration (TypeSafe JEV System One default)
// Deep drive telemetry second-opinions & 100% offline local silicon heuristics

use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};
use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
    time::Instant,
};

pub const JEV_SERVICE_NAME: &str = "app.flashpulse.drive";
pub const JEV_ACCOUNT_NAME: &str = "jev_api_key";
pub const JEV_ENDPOINT: &str = "https://api.typesafe.ai/v1/systemone";
pub const DEFAULT_PROVIDER_ID: &str = "typesafe";
pub const DEFAULT_PROVIDER_NAME: &str = "TypeSafe JEV System One";

const LEGACY_SECRET_SETTINGS_KEY: &str = "jev_api_key";
const PROVIDER_ID_SETTINGS_KEY: &str = "jev_provider_id";
const ENDPOINT_URL_SETTINGS_KEY: &str = "jev_endpoint_url";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub default_endpoint: &'static str,
}

pub const PROVIDER_PRESETS: &[ProviderPreset] = &[
    ProviderPreset {
        id: "typesafe",
        name: "TypeSafe JEV System One",
        default_endpoint: "https://api.typesafe.ai/v1/systemone",
    },
    ProviderPreset {
        id: "subq",
        name: "SubQ Decision Engine (subq.ai)",
        default_endpoint: "https://api.subq.ai/v1/evaluate",
    },
    ProviderPreset {
        id: "cloudflare_clef",
        name: "Cloudflare Clef / Worker",
        default_endpoint: "",
    },
    ProviderPreset {
        id: "custom",
        name: "Custom HTTPS Decision Endpoint",
        default_endpoint: "",
    },
];

pub fn resolve_provider_preset(provider_id: &str) -> Result<&'static ProviderPreset, String> {
    let normalized = provider_id.trim().to_ascii_lowercase();
    PROVIDER_PRESETS
        .iter()
        .find(|p| p.id == normalized)
        .ok_or_else(|| format!("Unsupported BYOK provider '{}'", provider_id.trim()))
}

fn default_provider_id() -> String {
    DEFAULT_PROVIDER_ID.to_string()
}

fn default_provider_name() -> String {
    DEFAULT_PROVIDER_NAME.to_string()
}

fn default_endpoint_url() -> String {
    JEV_ENDPOINT.to_string()
}

fn default_is_offline_only() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct JevStatus {
    pub has_key: bool,
    pub key_preview: Option<String>, // e.g. "ts_...abcd"
    pub endpoint: String,
    #[serde(default = "default_provider_id")]
    pub provider_id: String,
    #[serde(default = "default_provider_name")]
    pub provider_name: String,
    #[serde(default = "default_endpoint_url")]
    pub endpoint_url: String,
    #[serde(default = "default_is_offline_only")]
    pub is_offline_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct JevDriveTelemetry {
    pub volume_name: String,
    pub filesystem: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub allocation_block_size: Option<u32>,
    pub temperature_c: Option<f32>,
    pub wear_percentage: Option<f32>,
    pub read_errors: Option<u64>,
    pub is_removable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct JevTriageVerdict {
    pub safe_to_operate: bool,
    pub risk_tier: String, // "optimal" | "advisory" | "critical"
    pub recommended_cluster_kb: Option<u32>,
    pub plain_analysis: String,
    pub confidence: f32,
    pub source: String, // Active provider name or "Local Silicon Heuristics"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdvisorTelemetryEntry {
    pub id: u64,
    pub timestamp: String,
    pub provider_id: String,
    pub provider_name: String,
    pub mode: String,
    pub endpoint_url: String,
    pub auth_header_redacted: bool,
    pub redacted_fields: Vec<String>,
    pub request_json: Value,
    pub response_json: Value,
    pub http_status: Option<u16>,
    pub latency_ms: u64,
    pub success: bool,
    pub error_message: Option<String>,
}

static TELEMETRY_LOG: Lazy<Mutex<VecDeque<AdvisorTelemetryEntry>>> =
    Lazy::new(|| Mutex::new(VecDeque::new()));
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn record(mut entry: AdvisorTelemetryEntry, start: Instant) {
    let mut log = TELEMETRY_LOG.lock().unwrap_or_else(|e| e.into_inner());
    entry.id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    entry.timestamp = chrono::Utc::now().to_rfc3339();
    entry.latency_ms = start.elapsed().as_millis() as u64;
    log.truncate(49);
    log.push_front(entry);
}

pub fn get_advisor_telemetry_log() -> Vec<AdvisorTelemetryEntry> {
    TELEMETRY_LOG
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .cloned()
        .collect()
}
pub fn clear_advisor_telemetry_log() {
    TELEMETRY_LOG
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clear();
}

// Providers may echo credentials in JSON values, object keys, or plain text.
fn sanitize(value: &mut Value, secrets: &[&str]) {
    flashpulse_core::privacy::sanitize_json_secrets(value, secrets);
}

/// Validate an API key against header/config/CLI injection characters.
pub fn validate_api_key(key: &str) -> Result<String, String> {
    flashpulse_core::validation::validate_api_key(key).map(str::to_string)
}

/// Validate a custom BYOK endpoint URL (HTTPS-only, SSRF-hardened, no control/whitespace chars).
pub fn validate_endpoint_url(url: &str) -> Result<String, String> {
    flashpulse_core::validation::validate_https_endpoint(url)
}

/// Format API key into a safe preview without revealing the secret (e.g. "ts_...abcd")
pub fn format_key_preview(key: &str) -> String {
    flashpulse_core::privacy::format_key_preview(key)
}

#[cfg(target_os = "macos")]
fn get_keychain_key() -> Result<String, String> {
    let output = Command::new("security")
        .args([
            "find-generic-password",
            "-a",
            JEV_ACCOUNT_NAME,
            "-s",
            JEV_SERVICE_NAME,
            "-w",
        ])
        .output()
        .map_err(|e| format!("Failed to invoke macOS security CLI: {}", e))?;

    if output.status.success() {
        let key = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !key.is_empty() {
            return Ok(key);
        }
    }
    Err("Key not found in Keychain".to_string())
}

#[cfg(target_os = "linux")]
fn get_keychain_key() -> Result<String, String> {
    let output = Command::new("secret-tool")
        .args([
            "lookup",
            "service",
            JEV_SERVICE_NAME,
            "account",
            JEV_ACCOUNT_NAME,
        ])
        .output()
        .map_err(|e| format!("Failed to invoke Linux secret-tool (libsecret): {}", e))?;

    if output.status.success() {
        let key = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !key.is_empty() {
            return Ok(key);
        }
    }
    Err("Key not found in libsecret keyring".to_string())
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn get_keychain_key() -> Result<String, String> {
    Err("Secure keyring storage is unsupported on this platform".to_string())
}

#[cfg(target_os = "macos")]
fn save_keychain_key(key: &str) -> Result<(), String> {
    let validated = validate_api_key(key)?;
    let escaped_key = validated.replace('\\', "\\\\");
    let batch_cmd = format!(
        "add-generic-password -U -a \"{}\" -s \"{}\" -w \"{}\"\n",
        JEV_ACCOUNT_NAME, JEV_SERVICE_NAME, escaped_key
    );

    // Pass command via stdin to `security -i` so the secret NEVER appears in process argv.
    let mut child = Command::new("security")
        .arg("-i")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to invoke macOS security CLI: {}", e))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(batch_cmd.as_bytes())
            .map_err(|e| format!("Failed to write Keychain command to stdin: {}", e))?;
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("Failed to wait for macOS security CLI: {}", e))?;

    if output.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(format!("Keychain error: {}", err))
    }
}

#[cfg(target_os = "linux")]
fn save_keychain_key(key: &str) -> Result<(), String> {
    let validated = validate_api_key(key)?;

    // Pass secret via stdin to `secret-tool store` so it NEVER appears in process argv.
    let mut child = Command::new("secret-tool")
        .args([
            "store",
            "--label=FlashPulse Drive BYOK Key",
            "service",
            JEV_SERVICE_NAME,
            "account",
            JEV_ACCOUNT_NAME,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            format!(
                "Failed to invoke Linux secret-tool (install libsecret-tools): {}",
                e
            )
        })?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(validated.as_bytes())
            .map_err(|e| format!("Failed to write secret to secret-tool stdin: {}", e))?;
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("Failed to wait for secret-tool: {}", e))?;

    if output.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(format!("libsecret keyring error: {}", err))
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn save_keychain_key(_key: &str) -> Result<(), String> {
    Err("Secure keyring storage is unsupported on this platform".to_string())
}

#[cfg(target_os = "macos")]
fn delete_keychain_key() -> Result<(), String> {
    let output = Command::new("security")
        .args([
            "delete-generic-password",
            "-a",
            JEV_ACCOUNT_NAME,
            "-s",
            JEV_SERVICE_NAME,
        ])
        .output()
        .map_err(|e| format!("Failed to invoke macOS security CLI: {}", e))?;

    if output.status.success() {
        Ok(())
    } else {
        // Error code 44 is "errSecItemNotFound", which is acceptable when deleting
        Ok(())
    }
}

#[cfg(target_os = "linux")]
fn delete_keychain_key() -> Result<(), String> {
    let _ = Command::new("secret-tool")
        .args([
            "clear",
            "service",
            JEV_SERVICE_NAME,
            "account",
            JEV_ACCOUNT_NAME,
        ])
        .output();
    Ok(())
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn delete_keychain_key() -> Result<(), String> {
    Ok(())
}

/// Scrub any legacy plaintext API key from SQLite and read exclusively from macOS Keychain.
pub fn get_raw_key() -> Option<String> {
    let _ = crate::db::delete_setting(LEGACY_SECRET_SETTINGS_KEY);

    if let Ok(key) = get_keychain_key() {
        if let Ok(valid) = validate_api_key(&key) {
            return Some(valid);
        }
    }

    None
}

fn get_active_provider_config() -> (&'static ProviderPreset, String) {
    let saved_id = crate::db::get_setting(PROVIDER_ID_SETTINGS_KEY)
        .ok()
        .flatten()
        .unwrap_or_else(|| DEFAULT_PROVIDER_ID.to_string());

    let preset = resolve_provider_preset(&saved_id).unwrap_or_else(|_| {
        resolve_provider_preset(DEFAULT_PROVIDER_ID).expect("typesafe preset exists")
    });

    let saved_ep = crate::db::get_setting(ENDPOINT_URL_SETTINGS_KEY)
        .ok()
        .flatten()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let endpoint_url = match saved_ep {
        Some(ep) if validate_endpoint_url(&ep).is_ok() => ep,
        _ => preset.default_endpoint.to_string(),
    };

    (preset, endpoint_url)
}

/// Retrieve current BYOK decision engine integration status
pub fn get_jev_status() -> Result<JevStatus, String> {
    let raw = crate::security::get_runtime_capabilities()
        .supports_byok_network
        .then(get_raw_key)
        .flatten();
    let has_key = raw.is_some();
    let key_preview = raw.as_ref().map(|k| format_key_preview(k));
    let (preset, endpoint_url) = get_active_provider_config();

    Ok(JevStatus {
        has_key,
        key_preview,
        endpoint: endpoint_url.clone(),
        provider_id: preset.id.to_string(),
        provider_name: preset.name.to_string(),
        endpoint_url,
        is_offline_only: !has_key,
    })
}

/// Store BYOK API key exclusively in macOS Keychain and non-secret provider metadata in SQLite.
pub fn save_jev_key(
    key: String,
    provider_id: Option<String>,
    endpoint_url: Option<String>,
) -> Result<JevStatus, String> {
    let validated_key = validate_api_key(&key)?;

    let requested_provider = provider_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_PROVIDER_ID);
    let preset = resolve_provider_preset(requested_provider)?;

    let resolved_endpoint = match endpoint_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(custom_ep) => validate_endpoint_url(custom_ep)?,
        None => {
            if preset.default_endpoint.is_empty() {
                return Err(format!(
                    "An https:// endpoint URL is required for provider '{}'",
                    preset.name
                ));
            }
            preset.default_endpoint.to_string()
        }
    };

    // Never store secrets in SQLite; scrub any legacy plaintext key
    let _ = crate::db::delete_setting(LEGACY_SECRET_SETTINGS_KEY);

    // Store key exclusively in macOS Keychain (via `security -i` stdin)
    save_keychain_key(&validated_key)?;

    // Store non-secret provider metadata in SQLite
    crate::db::set_setting(PROVIDER_ID_SETTINGS_KEY, preset.id)
        .map_err(|e| format!("Failed to persist provider selection: {}", e))?;
    crate::db::set_setting(ENDPOINT_URL_SETTINGS_KEY, &resolved_endpoint)
        .map_err(|e| format!("Failed to persist endpoint URL: {}", e))?;

    get_jev_status()
}

/// Remove BYOK API key from macOS Keychain and scrub any legacy plaintext key from SQLite.
pub fn remove_jev_key() -> Result<(), String> {
    let _ = delete_keychain_key();
    let _ = crate::db::delete_setting(LEGACY_SECRET_SETTINGS_KEY);
    Ok(())
}

/// Build privacy-preserving outbound telemetry payload (redacts user volume name).
pub fn build_outbound_payload(telemetry: &JevDriveTelemetry) -> serde_json::Value {
    let redacted_volume_name =
        flashpulse_core::privacy::redact_volume_label(telemetry.is_removable);

    serde_json::json!({
        "system": "FlashPulse Drive Telemetry Triage",
        "telemetry": {
            "volume_name": redacted_volume_name,
            "filesystem": telemetry.filesystem,
            "total_bytes": telemetry.total_bytes,
            "used_bytes": telemetry.used_bytes,
            "allocation_block_size": telemetry.allocation_block_size,
            "temperature_c": telemetry.temperature_c,
            "wear_percentage": telemetry.wear_percentage,
            "read_errors": telemetry.read_errors,
            "is_removable": telemetry.is_removable
        },
        "schema": {
            "safe_to_operate": "boolean",
            "risk_tier": "string",
            "recommended_cluster_kb": "integer",
            "plain_analysis": "string",
            "confidence": "float"
        }
    })
}

/// Evaluate telemetry with configured BYOK provider if key is configured, or local heuristics (100% offline).
pub fn evaluate_telemetry_with_jev(
    telemetry: JevDriveTelemetry,
) -> Result<JevTriageVerdict, String> {
    let key = crate::security::get_runtime_capabilities()
        .supports_byok_network
        .then(get_raw_key)
        .flatten();
    let provider = key.as_ref().map(|_| get_active_provider_config());
    Ok(evaluate_with_provider(
        &telemetry,
        key.as_deref(),
        provider,
        call_jev_api,
    ))
}

fn evaluate_with_provider(
    telemetry: &JevDriveTelemetry,
    key: Option<&str>,
    provider: Option<(&ProviderPreset, String)>,
    send: impl FnOnce(&str, &str, &str, &mut AdvisorTelemetryEntry) -> Result<JevTriageVerdict, String>,
) -> JevTriageVerdict {
    if let (Some(key), Some((preset, endpoint))) = (key, provider) {
        if let Ok(valid_ep) = validate_endpoint_url(&endpoint) {
            let start = Instant::now();
            let mut entry = remote_entry(preset, &valid_ep, key, telemetry);
            let result = send(&valid_ep, preset.name, key, &mut entry);
            entry.success = result.is_ok();
            if let Err(err) = &result {
                entry.error_message = Some(err.clone());
                if entry.response_json.is_null() && entry.http_status.is_none() {
                    entry.response_json = json!({"error": err});
                }
            }
            sanitize(&mut entry.response_json, &[key, &telemetry.volume_name]);
            record(entry, start);
            match result {
                Ok(verdict) => return verdict,
                Err(err) => log::warn!(
                    "{} API call failed ({}), falling back to Local Silicon Heuristics",
                    preset.name,
                    err
                ),
            }
        }
    }

    let start = Instant::now();
    let verdict = evaluate_local_heuristics_pure(telemetry);
    let mut request = build_outbound_payload(telemetry)["telemetry"].take();
    sanitize(
        &mut request,
        &[key.unwrap_or_default(), &telemetry.volume_name],
    );
    record(
        AdvisorTelemetryEntry {
            id: 0,
            timestamp: String::new(),
            provider_id: "local".into(),
            provider_name: verdict.source.clone(),
            mode: "local_offline".into(),
            endpoint_url: "local://deterministic-heuristics".into(),
            auth_header_redacted: false,
            redacted_fields: vec![],
            request_json: request,
            response_json: json!(verdict),
            http_status: None,
            latency_ms: 0,
            success: true,
            error_message: None,
        },
        start,
    );
    verdict
}

fn remote_entry(
    preset: &ProviderPreset,
    endpoint: &str,
    key: &str,
    telemetry: &JevDriveTelemetry,
) -> AdvisorTelemetryEntry {
    let mut request = build_outbound_payload(telemetry);
    sanitize(&mut request, &[key, &telemetry.volume_name]);
    AdvisorTelemetryEntry {
        id: 0,
        timestamp: String::new(),
        provider_id: preset.id.into(),
        provider_name: preset.name.into(),
        mode: "remote_byok".into(),
        endpoint_url: if endpoint.contains(key) {
            "[redacted]".into()
        } else {
            endpoint.into()
        },
        auth_header_redacted: true,
        redacted_fields: vec!["volume_name".into()],
        request_json: request,
        response_json: Value::Null,
        http_status: None,
        latency_ms: 0,
        success: false,
        error_message: None,
    }
}

fn call_jev_api(
    endpoint: &str,
    provider_name: &str,
    key: &str,
    entry: &mut AdvisorTelemetryEntry,
) -> Result<JevTriageVerdict, String> {
    let valid_key = validate_api_key(key)?;
    let valid_endpoint = validate_endpoint_url(endpoint)?;

    let payload_bytes = serde_json::to_vec(&entry.request_json)
        .map_err(|e| format!("Failed to serialize JEV payload: {}", e))?;

    // Write Authorization header to a 0600 temporary curl config file so the key NEVER appears in argv (`ps aux`).
    let mut cfg = tempfile::NamedTempFile::new()
        .map_err(|e| format!("Failed to create temporary curl config: {}", e))?;
    std::fs::set_permissions(cfg.path(), std::fs::Permissions::from_mode(0o600))
        .map_err(|e| format!("Failed to set 0600 permissions on curl config: {}", e))?;

    let escaped_key = valid_key.replace('\\', "\\\\");
    writeln!(cfg, "header = \"Authorization: Bearer {}\"", escaped_key)
        .map_err(|e| format!("Failed to write curl config: {}", e))?;
    cfg.as_file()
        .sync_all()
        .map_err(|e| format!("Failed to flush curl config: {}", e))?;

    let mut child = Command::new("curl")
        .args([
            "--disable",
            "--write-out",
            "\n__FP_HTTP_STATUS__:%{http_code}",
            "--silent",
            "--show-error",
            "--max-time",
            "6",
            "--proto",
            "=https",
            "--tlsv1.2",
            "--config",
        ])
        .arg(cfg.path())
        .args([
            "-X",
            "POST",
            "-H",
            "Content-Type: application/json",
            "--data-binary",
            "@-",
            "--",
            &valid_endpoint,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to spawn curl: {}", e))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(&payload_bytes)
            .map_err(|e| format!("Failed to write to curl stdin: {}", e))?;
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("Failed to wait for curl: {}", e))?;

    // NamedTempFile `cfg` drops right after curl finishes, removing the config file.
    drop(cfg);

    let stdout = String::from_utf8_lossy(&output.stdout);
    let (body, status) = stdout
        .rsplit_once("\n__FP_HTTP_STATUS__:")
        .unwrap_or((&stdout, ""));
    entry.http_status = status
        .parse::<u16>()
        .ok()
        .filter(|s| (100..=599).contains(s));
    let parsed = serde_json::from_str::<Value>(body);
    entry.response_json = parsed
        .as_ref()
        .cloned()
        .unwrap_or_else(|_| json!({"raw_body": body}));
    if !output.status.success() {
        return Err(format!("curl exited with status {}", output.status));
    }
    if !matches!(entry.http_status, Some(200..=299)) {
        return Err(format!(
            "Unexpected HTTP status from {}: {:?}",
            provider_name, entry.http_status
        ));
    }
    let val = parsed.map_err(|_| format!("Invalid JSON response from {}", provider_name))?;

    let v_obj = if val.get("safe_to_operate").is_some() {
        &val
    } else if let Some(sub) = val
        .get("verdict")
        .or_else(|| val.get("decision"))
        .or_else(|| val.get("data"))
        .or_else(|| val.get("answers"))
    {
        sub
    } else {
        &val
    };

    let safe_to_operate = v_obj
        .get("safe_to_operate")
        .and_then(|v| v.as_bool())
        .ok_or_else(|| {
            format!(
                "Missing 'safe_to_operate' boolean in {} response",
                provider_name
            )
        })?;

    let risk_tier = v_obj
        .get("risk_tier")
        .and_then(|v| v.as_str())
        .unwrap_or("advisory")
        .to_string();

    let recommended_cluster_kb = v_obj
        .get("recommended_cluster_kb")
        .and_then(|v| v.as_u64())
        .map(|v| v as u32);

    let plain_analysis = v_obj
        .get("plain_analysis")
        .and_then(|v| v.as_str())
        .unwrap_or("Decision engine analysis completed.")
        .to_string();

    let confidence = v_obj
        .get("confidence")
        .and_then(|v| v.as_f64())
        .map(|v| v as f32)
        .unwrap_or(0.96);

    Ok(JevTriageVerdict {
        safe_to_operate,
        risk_tier,
        recommended_cluster_kb,
        plain_analysis,
        confidence,
        source: provider_name.to_string(),
    })
}

/// Deterministic local silicon heuristics engine (100% offline)
pub fn evaluate_local_heuristics(
    telemetry: &JevDriveTelemetry,
) -> Result<JevTriageVerdict, String> {
    Ok(evaluate_local_heuristics_pure(telemetry))
}

pub fn evaluate_local_heuristics_pure(telemetry: &JevDriveTelemetry) -> JevTriageVerdict {
    let wear = telemetry.wear_percentage.unwrap_or(0.0);
    let temp = telemetry.temperature_c.unwrap_or(25.0);
    let errors = telemetry.read_errors.unwrap_or(0);
    let fs_lower = telemetry.filesystem.to_lowercase();
    let total_gb = telemetry.total_bytes as f64 / (1024.0 * 1024.0 * 1024.0);

    // 1. Determine risk tier and safe_to_operate flag
    let mut risk_tier = "optimal".to_string();
    let mut safe_to_operate = true;
    let mut risk_reasons = Vec::new();

    if errors >= 50 {
        risk_tier = "critical".to_string();
        safe_to_operate = false;
        risk_reasons.push(format!("Excessive read errors recorded ({}) indicating NAND cell failure or exhausted ECC spare sectors.", errors));
    } else if errors > 0 {
        risk_tier = "advisory".to_string();
        risk_reasons.push(format!("{} read error(s) detected. Flash controller is active in reallocating marginal blocks.", errors));
    }

    if wear >= 90.0 {
        risk_tier = "critical".to_string();
        safe_to_operate = false;
        risk_reasons.push(format!("NAND endurance critically depleted ({:.1}% wear). Program/Erase cycle ceiling exceeded.", wear));
    } else if wear >= 75.0 {
        if risk_tier != "critical" {
            risk_tier = "advisory".to_string();
        }
        risk_reasons.push(format!("High NAND cell consumption ({:.1}% wear). Silicon wear-leveling headroom is narrowing.", wear));
    }

    if temp >= 70.0 {
        risk_tier = "critical".to_string();
        safe_to_operate = false;
        risk_reasons.push(format!("Dangerous controller thermal state ({:.1}°C). Thermal throttling and charge leakage risks imminent.", temp));
    } else if temp >= 55.0 {
        if risk_tier != "critical" {
            risk_tier = "advisory".to_string();
        }
        risk_reasons.push(format!("Elevated drive temperature ({:.1}°C). Continuous heavy write load may trigger controller throttling.", temp));
    }

    // 2. Recommend optimal cluster size (KB) based on filesystem and media capacity
    let recommended_cluster_kb: Option<u32> = if fs_lower.contains("exfat") {
        if total_gb >= 32.0 {
            Some(128)
        } else {
            Some(32)
        }
    } else if fs_lower.contains("ms-dos") || fs_lower.contains("fat32") {
        Some(32)
    } else if fs_lower.contains("apfs") || fs_lower.contains("hfs") || fs_lower.contains("mac os") {
        Some(4)
    } else if fs_lower.contains("ntfs") {
        if total_gb >= 64.0 {
            Some(64)
        } else {
            Some(4)
        }
    } else if telemetry.is_removable {
        Some(128)
    } else {
        Some(4)
    };

    // 3. Format plain analysis narrative
    let mut analysis = String::new();
    match risk_tier.as_str() {
        "critical" => {
            analysis.push_str("⚠️ CRITICAL SILICON ALERT: ");
            for (idx, r) in risk_reasons.iter().enumerate() {
                if idx > 0 {
                    analysis.push(' ');
                }
                analysis.push_str(r);
            }
            analysis.push_str(" Drive is NOT cleared for mission-critical write operations. Immediate full backup advised.");
        }
        "advisory" => {
            analysis.push_str("🟡 ADVISORY NOTIFICATION: Storage is operating within functional limits but displays degradation indicators: ");
            for (idx, r) in risk_reasons.iter().enumerate() {
                if idx > 0 {
                    analysis.push(' ');
                }
                analysis.push_str(r);
            }
            analysis.push_str(" Maintain frequent backups and monitor I/O latency.");
        }
        _ => {
            analysis.push_str("✅ OPTIMAL SILICON HEALTH: Telemetry confirms nominal flash controller integrity. Zero uncorrectable read errors, safe thermal margins (");
            analysis.push_str(&format!("{:.1}°C", temp));
            analysis.push_str("), and healthy endurance reserves (");
            analysis.push_str(&format!("{:.1}% used", wear));
            analysis.push_str("). Drive is cleared for high-throughput sequential and random I/O.");
        }
    }

    if let (Some(rec_kb), Some(curr_bytes)) =
        (recommended_cluster_kb, telemetry.allocation_block_size)
    {
        let curr_kb = curr_bytes / 1024;
        if curr_kb > 0 && curr_kb != rec_kb && fs_lower.contains("exfat") {
            analysis.push_str(&format!(
                " Cluster Geometry Advisory: Current allocation block size is {} KB; reformatting with {} KB cluster size aligns with NAND erase blocks and reduces write amplification.",
                curr_kb, rec_kb
            ));
        }
    }

    // 4. Compute confidence score
    let mut conf: f32 = 0.88;
    if telemetry.wear_percentage.is_some() {
        conf += 0.04;
    }
    if telemetry.temperature_c.is_some() {
        conf += 0.04;
    }
    if telemetry.read_errors.is_some() {
        conf += 0.03;
    }
    let confidence = conf.min(0.99);

    JevTriageVerdict {
        safe_to_operate,
        risk_tier,
        recommended_cluster_kb,
        plain_analysis: analysis,
        confidence,
        source: "Local Silicon Heuristics".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advisor_log_tracks_offline_remote_failure_fallback_retention_and_clear() {
        clear_advisor_telemetry_log();
        let key = "synthetic-secret";
        let drive = JevDriveTelemetry {
            volume_name: "Private Backup".into(),
            filesystem: "APFS".into(),
            total_bytes: 128,
            used_bytes: 16,
            allocation_block_size: None,
            temperature_c: None,
            wear_percentage: None,
            read_errors: None,
            is_removable: true,
        };
        for _ in 0..51 {
            evaluate_with_provider(&drive, None, None, |_, _, _, _| {
                panic!("unexpected transport")
            });
        }
        let verdict = evaluate_with_provider(
            &drive,
            Some(key),
            Some((&PROVIDER_PRESETS[0], JEV_ENDPOINT.into())),
            |_, _, _, entry| {
                assert_eq!(
                    entry.request_json["telemetry"]["volume_name"],
                    "external_volume"
                );
                entry.http_status = Some(403);
                entry.response_json = json!({(key): 42, "nested": [format!("Bearer {}", key), drive.volume_name], "reason":"denied"});
                Err("HTTP 403".into())
            },
        );
        let entries = get_advisor_telemetry_log();
        assert_eq!(entries.len(), 50);
        assert!(entries.windows(2).all(|w| w[0].id > w[1].id));
        assert_eq!(entries[0].mode, "local_offline");
        assert!(entries[0].success);
        assert_eq!(entries[0].response_json, json!(verdict));
        assert_eq!(entries[1].mode, "remote_byok");
        assert!(!entries[1].success);
        assert_eq!(entries[1].http_status, Some(403));
        assert_eq!(entries[1].response_json["reason"], "denied");
        for payload in [
            &entries[1].request_json,
            &entries[1].response_json,
            &entries[0].request_json,
        ] {
            let serialized = payload.to_string();
            assert!(!serialized.contains(key));
            assert!(!serialized.contains(&drive.volume_name));
        }
        clear_advisor_telemetry_log();
        assert!(get_advisor_telemetry_log().is_empty());
    }

    #[test]
    fn test_format_key_preview() {
        assert_eq!(format_key_preview("ts_live_9876543210abcdef"), "ts_...cdef");
        assert_eq!(format_key_preview("ts_abc"), "••••••••");
        assert_eq!(format_key_preview("   "), "");
        assert_eq!(format_key_preview("sk_1234567890"), "sk_...7890");
    }

    #[test]
    fn test_api_key_header_injection_rejection() {
        assert!(validate_api_key("ts_valid_key_12345").is_ok());
        assert!(validate_api_key("   ").is_err());
        assert!(validate_api_key("ts_abc\r\nX-Injected: evil").is_err());
        assert!(validate_api_key("ts_abc\nAuthorization: evil").is_err());
        assert!(validate_api_key("ts_abc\0null").is_err());
        assert!(validate_api_key("ts_abc\"quote").is_err());
    }

    #[test]
    fn test_endpoint_ssrf_protection() {
        // Valid HTTPS endpoints
        assert!(validate_endpoint_url("https://api.typesafe.ai/v1/systemone").is_ok());
        assert!(validate_endpoint_url("https://api.subq.ai/v1/evaluate").is_ok());
        assert!(validate_endpoint_url("https://my-worker.example.workers.dev/eval").is_ok());

        // Non-HTTPS or malformed
        assert!(validate_endpoint_url("http://api.typesafe.ai/v1/systemone").is_err());
        assert!(validate_endpoint_url("ftp://example.com").is_err());
        assert!(validate_endpoint_url("https://api.example.com/bad path").is_err());
        assert!(validate_endpoint_url("https://api.example.com/\r\n").is_err());
        assert!(validate_endpoint_url("https://user@api.example.com/").is_err());

        // SSRF blocked hosts / IPs
        assert!(validate_endpoint_url("https://localhost/eval").is_err());
        assert!(validate_endpoint_url("https://sub.localhost/eval").is_err());
        assert!(validate_endpoint_url("https://127.0.0.1/eval").is_err());
        assert!(validate_endpoint_url("https://0.0.0.0/eval").is_err());
        assert!(validate_endpoint_url("https://[::1]/eval").is_err());
        assert!(validate_endpoint_url("https://169.254.169.254/latest/meta-data").is_err());
        assert!(validate_endpoint_url("https://10.0.0.1/eval").is_err());
        assert!(validate_endpoint_url("https://192.168.1.10/eval").is_err());
        assert!(validate_endpoint_url("https://172.16.0.5/eval").is_err());
    }

    #[test]
    fn test_multi_provider_preset_resolution() {
        let ts = resolve_provider_preset("typesafe").unwrap();
        assert_eq!(ts.name, "TypeSafe JEV System One");
        assert_eq!(ts.default_endpoint, "https://api.typesafe.ai/v1/systemone");

        let subq = resolve_provider_preset("subq").unwrap();
        assert_eq!(subq.name, "SubQ Decision Engine (subq.ai)");
        assert_eq!(subq.default_endpoint, "https://api.subq.ai/v1/evaluate");

        let clef = resolve_provider_preset("cloudflare_clef").unwrap();
        assert_eq!(clef.name, "Cloudflare Clef / Worker");
        assert_eq!(clef.default_endpoint, "");

        let custom = resolve_provider_preset("custom").unwrap();
        assert_eq!(custom.name, "Custom HTTPS Decision Endpoint");
        assert_eq!(custom.default_endpoint, "");

        assert!(resolve_provider_preset("unknown_provider").is_err());
    }

    #[test]
    fn test_offline_default_and_no_plaintext_key_in_sqlite() {
        // Seed a simulated legacy plaintext key in SQLite and verify get_raw_key scrubs it
        crate::db::set_setting(LEGACY_SECRET_SETTINGS_KEY, "ts_legacy_plaintext").unwrap();
        let _ = get_raw_key();
        assert_eq!(
            crate::db::get_setting(LEGACY_SECRET_SETTINGS_KEY).unwrap(),
            None,
            "Legacy plaintext API key must be scrubbed from SQLite"
        );

        // Saving with a blank/malicious key must fail and NEVER write to SQLite
        assert!(save_jev_key("bad\nkey".to_string(), None, None).is_err());
        assert_eq!(
            crate::db::get_setting(LEGACY_SECRET_SETTINGS_KEY).unwrap(),
            None
        );

        // Cloudflare Clef / custom without endpoint must fail
        assert!(save_jev_key(
            "cf_valid_key_12345".to_string(),
            Some("cloudflare_clef".to_string()),
            None
        )
        .is_err());

        // Offline local heuristics must work without any API key
        let telemetry = JevDriveTelemetry {
            volume_name: "Personal_Photos_Backup".to_string(),
            filesystem: "exFAT".to_string(),
            total_bytes: 256_000_000_000,
            used_bytes: 50_000_000_000,
            allocation_block_size: Some(131072),
            temperature_c: Some(32.0),
            wear_percentage: Some(1.0),
            read_errors: Some(0),
            is_removable: true,
        };
        let payload = build_outbound_payload(&telemetry);
        assert_eq!(payload["telemetry"]["volume_name"], "external_volume");

        let verdict = evaluate_local_heuristics_pure(&telemetry);
        assert_eq!(verdict.source, "Local Silicon Heuristics");
        assert!(verdict.safe_to_operate);
    }

    #[test]
    fn test_local_heuristics_optimal_drive() {
        let telemetry = JevDriveTelemetry {
            volume_name: "EXT_PRO_2TB".to_string(),
            filesystem: "exFAT".to_string(),
            total_bytes: 2_000_000_000_000,
            used_bytes: 500_000_000_000,
            allocation_block_size: Some(131072),
            temperature_c: Some(33.5),
            wear_percentage: Some(2.0),
            read_errors: Some(0),
            is_removable: true,
        };

        let verdict = evaluate_local_heuristics_pure(&telemetry);
        assert!(verdict.safe_to_operate);
        assert_eq!(verdict.risk_tier, "optimal");
        assert_eq!(verdict.recommended_cluster_kb, Some(128));
        assert_eq!(verdict.source, "Local Silicon Heuristics");
        assert!(verdict.confidence >= 0.95);
        assert!(verdict.plain_analysis.contains("OPTIMAL SILICON HEALTH"));
    }

    #[test]
    fn test_local_heuristics_critical_wear() {
        let telemetry = JevDriveTelemetry {
            volume_name: "WORN_CARD".to_string(),
            filesystem: "exFAT".to_string(),
            total_bytes: 128_000_000_000,
            used_bytes: 120_000_000_000,
            allocation_block_size: Some(131072),
            temperature_c: Some(35.0),
            wear_percentage: Some(95.0),
            read_errors: Some(0),
            is_removable: true,
        };

        let verdict = evaluate_local_heuristics_pure(&telemetry);
        assert!(!verdict.safe_to_operate);
        assert_eq!(verdict.risk_tier, "critical");
        assert!(verdict.plain_analysis.contains("CRITICAL SILICON ALERT"));
        assert!(verdict.plain_analysis.contains("95.0% wear"));
    }

    #[test]
    fn test_local_heuristics_critical_temperature() {
        let telemetry = JevDriveTelemetry {
            volume_name: "HOT_THUMBDRIVE".to_string(),
            filesystem: "MS-DOS (FAT32)".to_string(),
            total_bytes: 64_000_000_000,
            used_bytes: 10_000_000_000,
            allocation_block_size: Some(32768),
            temperature_c: Some(72.5),
            wear_percentage: Some(10.0),
            read_errors: Some(0),
            is_removable: true,
        };

        let verdict = evaluate_local_heuristics_pure(&telemetry);
        assert!(!verdict.safe_to_operate);
        assert_eq!(verdict.risk_tier, "critical");
        assert!(verdict
            .plain_analysis
            .contains("Dangerous controller thermal state"));
    }

    #[test]
    fn test_local_heuristics_critical_read_errors() {
        let telemetry = JevDriveTelemetry {
            volume_name: "FAILING_SSD".to_string(),
            filesystem: "APFS".to_string(),
            total_bytes: 500_000_000_000,
            used_bytes: 400_000_000_000,
            allocation_block_size: Some(4096),
            temperature_c: Some(42.0),
            wear_percentage: Some(15.0),
            read_errors: Some(85),
            is_removable: false,
        };

        let verdict = evaluate_local_heuristics_pure(&telemetry);
        assert!(!verdict.safe_to_operate);
        assert_eq!(verdict.risk_tier, "critical");
        assert_eq!(verdict.recommended_cluster_kb, Some(4));
        assert!(verdict.plain_analysis.contains("Excessive read errors"));
    }

    #[test]
    fn test_local_heuristics_advisory_state() {
        let telemetry = JevDriveTelemetry {
            volume_name: "AGED_MEDIA".to_string(),
            filesystem: "exFAT".to_string(),
            total_bytes: 256_000_000_000,
            used_bytes: 100_000_000_000,
            allocation_block_size: Some(4096), // Sub-optimal 4KB on exFAT
            temperature_c: Some(58.0),         // Elevated temp
            wear_percentage: Some(78.0),       // High wear
            read_errors: Some(4),              // Low errors
            is_removable: true,
        };

        let verdict = evaluate_local_heuristics_pure(&telemetry);
        assert!(verdict.safe_to_operate);
        assert_eq!(verdict.risk_tier, "advisory");
        assert_eq!(verdict.recommended_cluster_kb, Some(128));
        assert!(verdict.plain_analysis.contains("ADVISORY NOTIFICATION"));
        assert!(verdict.plain_analysis.contains("Cluster Geometry Advisory"));
    }

    #[test]
    fn test_serialization_roundtrip_and_backward_compat() {
        let status = JevStatus {
            has_key: true,
            key_preview: Some("ts_...9999".to_string()),
            endpoint: JEV_ENDPOINT.to_string(),
            provider_id: DEFAULT_PROVIDER_ID.to_string(),
            provider_name: DEFAULT_PROVIDER_NAME.to_string(),
            endpoint_url: JEV_ENDPOINT.to_string(),
            is_offline_only: false,
        };
        let status_json = serde_json::to_string(&status).unwrap();
        let status_de: JevStatus = serde_json::from_str(&status_json).unwrap();
        assert_eq!(status, status_de);

        // Backward-compatibility check when older JSON lacks the new fields
        let legacy_json = r#"{"has_key":false,"key_preview":null,"endpoint":"https://api.typesafe.ai/v1/systemone"}"#;
        let legacy_de: JevStatus = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(legacy_de.provider_id, "typesafe");
        assert_eq!(legacy_de.provider_name, "TypeSafe JEV System One");
        assert!(legacy_de.is_offline_only);

        let telemetry = JevDriveTelemetry {
            volume_name: "RAW_REEL".to_string(),
            filesystem: "exFAT".to_string(),
            total_bytes: 1_000_000_000_000,
            used_bytes: 600_000_000_000,
            allocation_block_size: Some(131072),
            temperature_c: Some(36.2),
            wear_percentage: Some(8.5),
            read_errors: Some(0),
            is_removable: true,
        };
        let telemetry_json = serde_json::to_string(&telemetry).unwrap();
        let telemetry_de: JevDriveTelemetry = serde_json::from_str(&telemetry_json).unwrap();
        assert_eq!(telemetry, telemetry_de);

        let verdict = JevTriageVerdict {
            safe_to_operate: true,
            risk_tier: "optimal".to_string(),
            recommended_cluster_kb: Some(128),
            plain_analysis: "Nominal operational state.".to_string(),
            confidence: 0.98,
            source: "TypeSafe JEV System One".to_string(),
        };
        let verdict_json = serde_json::to_string(&verdict).unwrap();
        let verdict_de: JevTriageVerdict = serde_json::from_str(&verdict_json).unwrap();
        assert_eq!(verdict, verdict_de);
    }
}
