// Shared types used across frontend and backend via Tauri IPC

use serde::{Deserialize, Serialize};

// ─── Volume / Disk ─────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Volume {
    pub name: String,
    pub mount_point: String,
    pub total_space: u64,
    pub available_space: u64,
    pub used_space: u64,
    pub file_system: String,
    pub is_removable: bool,
    pub is_read_only: bool,
    pub device_name: Option<String>,
    pub kind: VolumeKind,
    pub bus_protocol: Option<String>,
    pub media_name: Option<String>,
    pub allocation_block_size: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum VolumeKind {
    Internal,
    SdCard,
    Usb,
    ExternalSsd,
    TimeMachine,
    External,
    Network,
    Unknown,
}

// ─── File Node (Treemap) ────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileNode {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub kind: FileKind,
    pub file_type: FileCategory,
    pub children: Option<Vec<FileNode>>,
    pub child_count: usize,
    pub last_modified: Option<i64>, // Unix timestamp
    pub last_accessed: Option<i64>,
    pub is_symlink: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedScan {
    pub mount_point: String,
    pub scan_timestamp: i64,
    pub total_bytes: u64,
    pub file_count: usize,
    pub root_node: FileNode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedScanSummary {
    pub mount_point: String,
    pub scan_timestamp: i64,
    pub total_bytes: u64,
    pub file_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionDeltaReport {
    pub mount_point: String,
    pub previous_timestamp: Option<i64>,
    pub current_timestamp: i64,
    pub previous_used_bytes: Option<u64>,
    pub current_used_bytes: u64,
    pub delta_bytes: i64,
    pub delta_human: String,
    pub is_growth: bool,
    pub sync_status: String,
    pub cached_tree_available: bool,
    pub top_delta_dirs: Vec<DeltaFolderItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeltaFolderItem {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub modified_timestamp: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WearActuarialModel {
    pub device: String,
    pub nominal_tbw_rating: f64,
    pub data_written_tb: Option<f64>,
    pub percentage_used: Option<u8>,
    pub daily_burn_rate_gb: Option<f64>,
    pub annual_burn_rate_tb: Option<f64>,
    pub estimated_remaining_years: Option<f64>,
    pub write_amplification_index: Option<f64>,
    pub actuarial_grade: String,
    pub explanation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileKind {
    Directory,
    File,
    Symlink,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum FileCategory {
    Developer,      // node_modules, target, .venv, git, code
    XcodeData,      // DerivedData, iOS simulators, archives
    Virtualization, // Docker, .vmdk, .qcow2, .iso, Parallels, UTM
    MediaRaw,       // Camera RAW photos & ProRes video
    Creative3D,     // Blender, PSD, AI, Figma, 3D models
    DatabaseLog,    // SQLite, Realm, DB dumps, system logs, crash dumps
    Application,    // .app, .framework
    Document,       // pdf, docx, pages, xlsx, etc.
    Image,          // png, jpg, webp, etc.
    Video,          // mp4, mov, mkv, etc.
    Audio,          // mp3, flac, logicx, etc.
    Archive,        // zip, tar, gz, dmg, etc.
    SystemCache,    // Caches, Homebrew cache, npm cache
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryItem {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub kind: FileKind,
    pub file_type: FileCategory,
    pub last_modified: Option<i64>,
    pub parent_path: String,
    pub child_count: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeedTier {
    pub id: String,
    pub name: String,
    pub tech: String,
    pub typical_read_mb_s: u32,
    pub typical_write_mb_s: u32,
    pub bus_limit: String,
    pub is_current: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareIntelReport {
    pub arch_type: String,
    pub architecture_name: String,
    pub silicon_tech: String,
    pub bus_interface: String,
    pub bus_limit: String,
    pub typical_read_mb_s: u32,
    pub typical_write_mb_s: u32,
    pub written_tb: f64,
    pub estimated_total_tbw: u64,
    pub percent_used: f64,
    pub projected_years_left: String,
    pub tb_per_year: f64,
    pub wear_tier: String,
    pub is_apple_silicon: bool,
    pub is_removable: bool,
    pub speed_tiers: Vec<SpeedTier>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategorySummary {
    pub category: FileCategory,
    pub total_bytes: u64,
    pub file_count: usize,
    pub dir_count: usize,
}

impl FileCategory {
    /// Hex color for treemap rendering (mirrors frontend FILE_COLORS)
    #[allow(dead_code)]
    pub fn color(&self) -> &'static str {
        match self {
            FileCategory::Developer => "#06b6d4",      // cyan
            FileCategory::XcodeData => "#0284c7",      // light blue
            FileCategory::Virtualization => "#8b5cf6", // purple
            FileCategory::MediaRaw => "#ec4899",       // pink
            FileCategory::Creative3D => "#f43f5e",     // rose
            FileCategory::DatabaseLog => "#10b981",    // emerald
            FileCategory::Application => "#6366f1",    // indigo
            FileCategory::Document => "#3b82f6",       // blue
            FileCategory::Image => "#22c55e",          // green
            FileCategory::Video => "#f59e0b",          // amber
            FileCategory::Audio => "#a855f7",          // violet
            FileCategory::Archive => "#f97316",        // orange (matches frontend)
            FileCategory::SystemCache => "#64748b",    // slate
            FileCategory::Other => "#94a3b8",          // stone
        }
    }
}

// ─── Scan Progress ──────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanProgress {
    pub scan_id: u64,
    pub root_path: String,
    pub files_scanned: u64,
    pub dirs_scanned: u64,
    pub bytes_scanned: u64,
    pub current_path: String,
    pub is_complete: bool,
}

// ─── Drive Health ───────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriveHealth {
    pub device: String, // e.g. /dev/disk0
    pub model: String,
    pub serial: Option<String>,
    pub firmware: Option<String>,
    pub capacity_bytes: u64,
    pub interface: DriveInterface,
    pub drive_type: DriveType,
    pub smart_status: SmartStatus,
    pub health_score: u8, // 0–100
    pub temperature_celsius: Option<u8>,
    pub power_on_hours: Option<u64>,
    pub power_cycle_count: Option<u64>,
    pub percentage_used: Option<u8>, // NVMe: wear indicator
    pub available_spare: Option<u8>, // NVMe
    pub data_written_tb: Option<f64>,
    pub data_read_tb: Option<f64>,
    pub unsafe_shutdowns: Option<u64>,
    pub reallocated_sectors: Option<u64>, // HDD
    pub pending_sectors: Option<u64>,     // HDD
    pub trim_enabled: Option<bool>,
    pub attributes: Vec<SmartAttribute>,
    pub warnings: Vec<String>,
    pub timestamp: i64,
    pub thermal_estimate: Option<ThermalEstimate>,
    pub sd_metadata: Option<SdCardMetadata>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum DriveInterface {
    Nvme,
    Sata,
    Usb,
    SdCard,
    Thunderbolt,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum DriveType {
    Ssd,
    Hdd,
    SdCard,
    FlashMemory,
    AppleSilicon,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ThermalZone {
    Cool,
    Warm,
    Hot,
    Warning,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThermalEstimate {
    pub estimated_celsius: u8,
    pub confidence_percent: u8,
    pub chassis_baseline_celsius: u8,
    pub active_heat_delta: u8,
    pub thermal_zone: ThermalZone,
    pub recommendation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SdCardMetadata {
    pub manufacturer_name: String,
    pub manufacturer_id: String,
    pub manufacturing_date: Option<String>,
    pub product_name: Option<String>,
    pub product_revision: Option<String>,
    pub serial_number: Option<String>,
    pub spec_version: Option<String>,
    pub link_speed: Option<String>,
    pub write_protected: bool,
    pub allocation_block_size: Option<u64>,
    pub partition_scheme: Option<String>,
    pub controller_architecture: Option<String>,
    pub wear_leveling_grade: Option<String>,
    pub bunnie_huang_intel: Option<String>,
    pub factory_age_years: Option<f32>,
    pub estimated_retention_years: Option<f32>,
    pub dielectric_fatigue_score: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum SmartStatus {
    Passed,
    Failed,
    NotSupported,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartAttribute {
    pub id: u8,
    pub name: String,
    pub value: Option<i64>,
    pub raw_string: Option<String>,
    pub is_critical: bool,
}

// ─── TRIM ───────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrimStatus {
    pub device: String,
    pub enabled: bool,
    pub drive_type: DriveType,
    pub is_apple_internal: bool,
    pub can_enable: bool,
    pub notes: String,
}

// ─── Hygiene ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LargeFile {
    pub path: String,
    pub size: u64,
    pub category: FileCategory,
    pub last_accessed: Option<i64>,
    pub last_modified: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub size: u64,
    pub hash: String,
    pub files: Vec<String>,
    pub wasted_space: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheEntry {
    pub app_name: String,
    pub path: String,
    pub size: u64,
    pub is_safe_to_delete: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotInfo {
    pub name: String,
    pub date: String,
    pub size_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GhostCleanResult {
    pub files_removed: usize,
    pub directories_removed: usize,
    pub failed_removals: usize,
    pub bytes_freed: u64,
    pub cleaned_paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlashIntegrityResult {
    pub tested_mb: usize,
    pub passed: bool,
    pub corrupted_mb: usize,
    pub message: String,
}

// ─── Benchmark ──────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkResult {
    pub mount_point: String,
    pub seq_read_mb_s: f64,
    pub seq_write_mb_s: f64,
    pub duration_secs: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkChunkResult {
    pub test_name: String,
    pub chunk_size_bytes: usize,
    pub total_bytes: usize,
    pub write_mb_s: f64,
    pub read_mb_s: f64,
    pub write_iops: Option<f64>,
    pub read_iops: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkSuiteResult {
    pub mount_point: String,
    pub peak_read_mb_s: f64,
    pub peak_write_mb_s: f64,
    pub duration_secs: f64,
    pub chunks: Vec<BenchmarkChunkResult>,
    pub video_class_rating: Option<String>,
    pub app_class_rating: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkHistoryRecord {
    pub id: i64,
    pub device: String,
    pub mount_point: String,
    pub timestamp: i64,
    pub peak_read_mb_s: f64,
    pub peak_write_mb_s: f64,
    pub video_class: Option<String>,
    pub app_class: Option<String>,
}

// ─── Continuous Stress Test & Mission Readiness ─────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StressTestConfig {
    pub mount_point: String,
    pub duration_seconds: Option<u64>,
    pub target_mb: Option<u64>,
    pub workload_mode: String,
    pub verify_integrity: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StressTestSample {
    #[serde(default)]
    pub run_id: u64,
    pub timestamp_ms: u64,
    pub elapsed_secs: f64,
    pub round_number: u32,
    pub phase: String,
    pub chunk_size_bytes: usize,
    pub chunk_size_label: String,
    pub instant_mb_s: f64,
    pub avg_mb_s: f64,
    pub min_mb_s: f64,
    pub max_mb_s: f64,
    pub latency_ms: f64,
    pub max_latency_ms: f64,
    pub iops: Option<f64>,
    pub total_bytes_written: u64,
    pub total_bytes_verified: u64,
    pub corrupt_bytes: u64,
    pub buffer_dropouts_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StressTestSummary {
    #[serde(default)]
    pub run_id: u64,
    pub mount_point: String,
    pub total_duration_secs: f64,
    pub total_bytes_written: u64,
    pub total_bytes_verified: u64,
    pub peak_seq_write_mb_s: f64,
    pub sustained_seq_write_mb_s: f64,
    pub min_instant_write_mb_s: f64,
    pub peak_random_iops: f64,
    pub p99_latency_ms: f64,
    pub max_latency_ms: f64,
    pub thermal_throttling_detected: bool,
    pub speed_degradation_pct: f64,
    pub buffer_dropouts: u32,
    pub corruption_detected: bool,
    pub corrupt_bytes: u64,
    pub certification_badge: String,
    pub recommendation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StressTestStatus {
    pub is_running: bool,
    pub mount_point: Option<String>,
    pub current_sample: Option<StressTestSample>,
    pub summary: Option<StressTestSummary>,
}

// ─── Process Lock & Filesystem Check ────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessLockInfo {
    pub command: String,
    pub pid: u32,
    pub user: String,
    pub file_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilesystemCheckResult {
    pub passed: bool,
    pub exit_code: i32,
    pub output: String,
    pub summary: String,
}

// ─── Flash Diagnostics (The 6 Tells & FTL Pumping) ──────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatencyJitterResult {
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub min_ms: f64,
    pub max_ms: f64,
    pub mean_ms: f64,
    pub std_dev_ms: f64,
    pub jitter_ratio: f64,
    pub samples_count: usize,
    pub rating: String,
    pub explanation: String,
    pub research_citation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FtlPumpingResult {
    pub cycles_tested: u32,
    pub block_size_bytes: usize,
    pub initial_speed_mb_s: f64,
    pub final_speed_mb_s: f64,
    pub average_speed_mb_s: f64,
    pub speed_retention_pct: f64,
    pub cycle_speeds: Vec<f64>,
    pub cycle_latencies_ms: Vec<f64>,
    pub wear_leveling_tier: String,
    pub verdict: String,
    pub bunnie_huang_notes: String,
    pub research_citation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadDisturbResult {
    pub read_cycles: u32,
    pub baseline_read_mb_s: f64,
    pub final_read_mb_s: f64,
    pub drift_pct: f64,
    pub soft_ecc_stress_detected: bool,
    pub verdict: String,
    pub research_citation: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlashSixTellsSummary {
    pub jitter: Option<LatencyJitterResult>,
    pub pumping: Option<FtlPumpingResult>,
    pub read_disturb: Option<ReadDisturbResult>,
    pub factory_age_years: Option<f32>,
    pub estimated_life_remaining_pct: u8,
    pub retention_recommendation: String,
}

// ─── SD Card CSD Register & Bus Specifications ─────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CsdRegisterInfo {
    pub csd_structure_version: String,
    pub raw_hex: String,
    pub max_tran_speed_mhz: f64,
    pub read_bl_len_bytes: u32,
    pub card_capacity_bytes: u64,
    pub perm_write_protect: bool,
    pub tmp_write_protect: bool,
    pub copy_flag: bool,
    pub erase_block_size_sectors: u32,
    pub wp_group_enable: bool,
    pub is_counterfeit_risk: bool,
    pub counterfeit_notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusSpeedSpec {
    pub mode_name: String,
    pub bus_width_bits: u8,
    pub clock_freq_mhz: f64,
    pub max_transfer_rate_mb_s: f64,
    pub voltage_volts: f64,
    pub pin_architecture: String,
    pub latency_budget_us: u32,
    pub camera_compatibility: String,
}

// ─── Wear Leveling & ISPP Simulators ────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WearBlockState {
    pub block_id: usize,
    pub pe_cycles: u32,
    pub is_cold_data: bool,
    pub is_hot_data: bool,
    pub is_overprovisioned: bool,
    pub is_bad: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WearLevelingSimResult {
    pub algorithm: String,
    pub total_writes_performed: u32,
    pub max_block_pe: u32,
    pub min_block_pe: u32,
    pub average_pe: f64,
    pub std_dev_pe: f64,
    pub bad_blocks_retired: usize,
    pub projected_lifespan_writes: u64,
    pub blocks: Vec<WearBlockState>,
    pub explanation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IsppPulse {
    pub step_number: u32,
    pub voltage_volts: f64,
    pub duration_us: f64,
    pub passed_verification: bool,
    pub electrons_tunneled: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IsppSimResult {
    pub cell_condition: String,
    pub target_threshold_voltage: f64,
    pub total_pulses_needed: u32,
    pub total_programming_time_us: f64,
    pub baseline_pulses: u32,
    pub latency_inflation_factor: f64,
    pub pulses: Vec<IsppPulse>,
    pub scientific_verdict: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArrheniusRetentionResult {
    pub ambient_temp_celsius: f64,
    pub pe_cycle_count: u32,
    pub rated_pe_limit: u32,
    pub activation_energy_ev: f64,
    pub estimated_retention_days: f64,
    pub estimated_retention_years: f64,
    pub acceleration_factor: f64,
    pub room_temp_comparison_ratio: f64,
    pub physics_explanation: String,
    pub recommendation: String,
}

// ─── SD Forensic & Silicon Optimization Types ───────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SdAlignmentReport {
    pub partition_start_lba: u64,
    pub offset_bytes: u64,
    pub detected_au_size_mb: u32,
    pub is_aligned: bool,
    pub write_amplification_factor: f32,
    pub thermal_penalty_percent: u32,
    pub alignment_grade: String,
    pub verdict: String,
    pub technical_recommendation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SdA2CompatReport {
    pub is_a2_card: bool,
    pub card_app_class: String,
    pub darwin_driver_cq_enabled: bool,
    pub darwin_cache_flush_supported: bool,
    pub benchmark_iops_expected_darwin: u32,
    pub benchmark_iops_expected_linux_android: u32,
    pub latency_impact: String,
    pub technical_explanation: String,
    pub optimization_tip: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuloProbeBoundary {
    pub test_lba_gb: u32,
    pub physical_target_gb: u32,
    pub status: String,
    pub is_corrupted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuloProbeResult {
    pub advertised_capacity_gb: u32,
    pub actual_silicon_gb: u32,
    pub wrapping_threshold_gb: u32,
    pub boundaries: Vec<ModuloProbeBoundary>,
    pub summary: String,
}

// ─── Security Defense & Audit Types ─────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityCheckItem {
    pub name: String,
    pub category: String,
    pub passed: bool,
    pub details: String,
    pub severity: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityAuditReport {
    pub overall_security_score: u8,
    pub security_grade: String,
    pub checks_passed: usize,
    pub checks_total: usize,
    pub checks: Vec<SecurityCheckItem>,
    pub timestamp_utc: String,
}

// ─── SD Card & Removable Drive Cluster Size Sweep Lab Types ──────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClusterSweepConfig {
    pub device_node: String,
    pub mount_point: String,
    pub volume_label: String,
    pub cluster_sizes_kb: Vec<u32>,
    pub probe_size_mb: u32,
    pub auto_apply_winner: bool,
    #[serde(default)]
    pub sweep_mode: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClusterSweepResult {
    pub cluster_size_kb: u32,
    #[serde(default)]
    pub cluster_bytes: u64,
    pub seq_write_mb_s: f64,
    pub seq_read_mb_s: f64,
    pub random_write_iops: u32,
    #[serde(default)]
    pub random_read_iops: u32,
    pub avg_latency_ms: f64,
    pub slack_waste_pct: f64,
    #[serde(default)]
    pub test_duration_secs: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClusterSweepProgress {
    pub is_running: bool,
    pub is_complete: bool,
    pub current_cluster_kb: Option<u32>,
    pub current_stage: String,
    pub completed_sizes: usize,
    pub total_sizes: usize,
    pub live_speed_mb_s: f64,
    pub results: Vec<ClusterSweepResult>,
    pub winner_cluster_kb: Option<u32>,
    pub speedup_vs_baseline_pct: Option<f64>,
    pub current_mount_point: Option<String>,
    pub error: Option<String>,
    pub log_messages: Vec<String>,
    pub final_verification: Option<ClusterSweepResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClusterSweepHistoryRecord {
    pub id: i64,
    pub device_node: String,
    pub mount_point: String,
    pub volume_label: String,
    pub timestamp: i64,
    pub sweep_mode: String,
    pub probe_size_mb: u32,
    pub winner_cluster_kb: Option<u32>,
    pub baseline_cluster_kb: Option<u32>,
    pub speedup_pct: Option<f64>,
    pub peak_write_mb_s: Option<f64>,
    pub peak_read_mb_s: Option<f64>,
    pub results: Vec<ClusterSweepResult>,
    pub notes: Option<String>,
    pub final_verification: Option<ClusterSweepResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormatStageEvent {
    pub stage: String,
    pub stage_index: u32,
    pub total_stages: u32,
    pub percentage: u32,
    pub message: String,
    pub log_line: Option<String>,
    pub new_mount_point: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormatResult {
    pub success: bool,
    pub device_node: String,
    pub old_mount_point: String,
    pub new_mount_point: String,
    pub volume_label: String,
    pub cluster_size_kb: u32,
    pub cluster_bytes: u64,
    pub duration_secs: f64,
    pub message: String,
    pub verified_write_mb_s: Option<f64>,
    pub verified_read_mb_s: Option<f64>,
    pub verified_random_iops: Option<u32>,
    pub verified_latency_ms: Option<f64>,
}

// ─── File Recovery & Rescue Data Models ─────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoverableFile {
    pub id: String,
    pub original_path: String,
    pub file_name: String,
    pub size_bytes: u64,
    pub source_category: String,
    pub file_type: String,
    pub detected_extension: String,
    pub recovery_confidence: String, // "high", "moderate", "carved"
    pub confidence_label: String,
    pub modified_timestamp: Option<i64>,
    pub exif_camera_model: Option<String>,
    pub exif_date_time: Option<String>,
    pub preview_available: bool,
    pub preview_snippet: Option<String>,
    pub embedded_jpeg_available: bool,
    pub unclosed_video_stream: bool,
    pub wav_salvage_available: bool,
    pub hex_preview: Option<String>,
    pub suggested_restored_name: Option<String>,
    pub companion_file_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoveryScanResult {
    pub mount_point: String,
    pub total_recoverable_files: usize,
    pub total_recoverable_bytes: u64,
    pub photos_count: usize,
    pub videos_count: usize,
    pub documents_count: usize,
    pub audio_count: usize,
    pub others_count: usize,
    pub items: Vec<RecoverableFile>,
    pub scan_duration_secs: f64,
    pub scan_log: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoverItemRequest {
    pub id: String,
    pub original_path: String,
    pub target_file_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoveryExecutionResult {
    pub success: bool,
    pub destination_dir: String,
    pub files_recovered: usize,
    pub bytes_recovered: u64,
    pub recovered_file_paths: Vec<String>,
    pub errors: Vec<String>,
    pub duration_secs: f64,
}
