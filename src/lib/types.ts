// Shared TypeScript types mirroring Rust types

export interface Volume {
  name: string;
  mount_point: string;
  total_space: number;
  available_space: number;
  used_space: number;
  file_system: string;
  is_removable: boolean;
  is_read_only: boolean;
  device_name: string | null;
  kind: "internal" | "sd_card" | "usb" | "external_ssd" | "external" | "network" | "time_machine" | "unknown";
  bus_protocol?: string | null;
  media_name?: string | null;
  allocation_block_size?: number | null;
}

export interface FileNode {
  name: string;
  path: string;
  size: number;
  kind: "directory" | "file" | "symlink";
  file_type: FileCategory;
  children: FileNode[] | null;
  child_count: number;
  last_modified: number | null;
  last_accessed: number | null;
  is_symlink: boolean;
}

export interface CachedScan {
  mount_point: string;
  scan_timestamp: number;
  total_bytes: number;
  file_count: number;
  root_node: FileNode;
}

export interface CachedScanSummary {
  mount_point: string;
  scan_timestamp: number;
  total_bytes: number;
  file_count: number;
}

export interface DeltaFolderItem {
  path: string;
  name: string;
  size: number;
  modified_timestamp: number;
}

export interface SessionDeltaReport {
  mount_point: string;
  previous_timestamp: number | null;
  current_timestamp: number;
  previous_used_bytes: number | null;
  current_used_bytes: number;
  delta_bytes: number;
  delta_human: string;
  is_growth: boolean;
  sync_status: string;
  cached_tree_available: boolean;
  top_delta_dirs: DeltaFolderItem[];
}

export interface WearActuarialModel {
  device: string;
  nominal_tbw_rating: number;
  data_written_tb: number | null;
  percentage_used: number | null;
  daily_burn_rate_gb: number | null;
  annual_burn_rate_tb: number | null;
  estimated_remaining_years: number | null;
  write_amplification_index: number | null;
  actuarial_grade: string;
  explanation: string;
}

export type FileCategory =
  | "developer"
  | "xcode_data"
  | "virtualization"
  | "media_raw"
  | "creative_3d"
  | "database_log"
  | "application"
  | "document"
  | "image"
  | "video"
  | "audio"
  | "archive"
  | "system_cache"
  | "other";

export const FILE_COLORS: Record<FileCategory, string> = {
  developer:      "#06b6d4",
  xcode_data:     "#0284c7",
  virtualization: "#8b5cf6",
  media_raw:      "#ec4899",
  creative_3d:    "#f43f5e",
  database_log:   "#10b981",
  application:    "#6366f1",
  document:       "#3b82f6",
  image:          "#22c55e",
  video:          "#f59e0b",
  audio:          "#a855f7",
  archive:        "#f97316",
  system_cache:   "#64748b",
  other:          "#94a3b8",
};

export interface CategoryMeta {
  label: string;
  shortLabel: string;
  icon: string;
  color: string;
  description: string;
  safetyAdvice?: string;
  extensions?: string[];
}

export const CATEGORY_INFO: Record<FileCategory, CategoryMeta> = {
  developer: {
    label: "Developer & Code",
    shortLabel: "Developer",
    icon: "💻",
    color: "#06b6d4",
    description: "Source code, node_modules, Rust targets, compiler artifacts, and project dependencies",
  },
  xcode_data: {
    label: "Xcode & Simulators",
    shortLabel: "Xcode Data",
    icon: "🛠️",
    color: "#0284c7",
    description: "Xcode DerivedData, build indexes, iOS simulator runtime runtimes, and archives",
  },
  virtualization: {
    label: "Virtualization & Containers",
    shortLabel: "Virtualization",
    icon: "📦",
    color: "#8b5cf6",
    description: "Docker disk images, virtual machines (UTM, Parallels, VMware), and ISO images",
  },
  media_raw: {
    label: "Camera RAW & Digital Negatives",
    shortLabel: "Camera RAW",
    icon: "📷",
    color: "#ec4899",
    description: "Uncompressed camera RAW files (Sony ARW, Canon CR3, Nikon NEF, DNG, RED R3D, Blackmagic BRAW)",
  },
  creative_3d: {
    label: "3D & Creative Design",
    shortLabel: "3D / Design",
    icon: "🎨",
    color: "#f43f5e",
    description: "Blender, Maya, CAD models, Adobe Photoshop (PSD), Illustrator, Premiere, and After Effects projects",
  },
  database_log: {
    label: "Databases & System Logs",
    shortLabel: "DB & Logs",
    icon: "🗄️",
    color: "#10b981",
    description: "SQLite databases, Realm files, application logs, system crash reports, and diagnostics",
  },
  application: {
    label: "Applications & Packages",
    shortLabel: "Applications",
    icon: "⚡",
    color: "#6366f1",
    description: "macOS application bundles (.app), installer packages (.pkg), and application binaries",
  },
  document: {
    label: "Documents & Spreadsheets",
    shortLabel: "Documents",
    icon: "📄",
    color: "#3b82f6",
    description: "PDFs, Word documents, Excel sheets, presentations, Markdown notes, and text files",
  },
  image: {
    label: "Photos & Raster Images",
    shortLabel: "Images",
    icon: "🖼️",
    color: "#22c55e",
    description: "Standard photos and graphics (JPEG, PNG, HEIC, WebP, TIFF, SVG, GIF)",
  },
  video: {
    label: "Video & Movies",
    shortLabel: "Videos",
    icon: "🎬",
    color: "#f59e0b",
    description: "Encoded video recordings, screen captures, movies, and clips (MP4, MOV, MKV, ProRes)",
  },
  audio: {
    label: "Audio & Music",
    shortLabel: "Audio",
    icon: "🎵",
    color: "#a855f7",
    description: "High-resolution audio recordings, music tracks, samples, and Logic Pro / DAW sessions",
  },
  archive: {
    label: "Compressed Archives & Disk Images",
    shortLabel: "Archives & Installers",
    icon: "📦",
    color: "#f97316",
    description: "Installer disk images (.dmg), zip files (.zip), compressed tarballs (.tar.gz), and package installers (.pkg). Frequently contains leftover installers that can be safely moved to Trash once installed.",
    safetyAdvice: "Disk images (.dmg) and installers (.pkg) in Downloads are usually safe to move to Trash once installed.",
    extensions: [".dmg", ".zip", ".pkg", ".tar.gz", ".iso", ".7z", ".rar"],
  },
  system_cache: {
    label: "System & App Caches",
    shortLabel: "Caches",
    icon: "🗂️",
    color: "#64748b",
    description: "Browser caches, Homebrew bottles, Spotify cache, and operating system temporary files",
  },
  other: {
    label: "Other Files",
    shortLabel: "Other",
    icon: "📁",
    color: "#94a3b8",
    description: "Uncategorized data files, custom formats, and system files",
  },
};

export interface ScanProgress {
  scan_id: number;
  root_path: string;
  files_scanned: number;
  dirs_scanned: number;
  bytes_scanned: number;
  current_path: string;
  is_complete: boolean;
}

export type ThermalZone = "cool" | "warm" | "hot" | "warning";

export interface ThermalEstimate {
  estimated_celsius: number;
  confidence_percent: number;
  chassis_baseline_celsius: number;
  active_heat_delta: number;
  thermal_zone: ThermalZone;
  recommendation: string;
}

export interface SdCardMetadata {
  manufacturer_name: string;
  manufacturer_id: string;
  manufacturing_date: string | null;
  product_name: string | null;
  product_revision: string | null;
  serial_number: string | null;
  spec_version: string | null;
  link_speed: string | null;
  write_protected: boolean;
  allocation_block_size: number | null;
  partition_scheme: string | null;
  controller_architecture?: string | null;
  wear_leveling_grade?: string | null;
  bunnie_huang_intel?: string | null;
  factory_age_years?: number | null;
  estimated_retention_years?: number | null;
  dielectric_fatigue_score?: number | null;
}

export interface DriveHealth {
  device: string;
  model: string;
  serial: string | null;
  firmware: string | null;
  capacity_bytes: number;
  interface: "nvme" | "sata" | "usb" | "sd_card" | "thunderbolt" | "unknown";
  drive_type: "ssd" | "hdd" | "sd_card" | "flash_memory" | "apple_silicon" | "unknown";
  smart_status: "passed" | "failed" | "not_supported" | "unknown";
  health_score: number; // 0–100
  temperature_celsius: number | null;
  power_on_hours: number | null;
  power_cycle_count: number | null;
  percentage_used: number | null;
  available_spare: number | null;
  data_written_tb: number | null;
  data_read_tb: number | null;
  unsafe_shutdowns: number | null;
  reallocated_sectors: number | null;
  pending_sectors: number | null;
  trim_enabled: boolean | null;
  attributes: SmartAttribute[];
  warnings: string[];
  timestamp: number;
  thermal_estimate?: ThermalEstimate | null;
  sd_metadata?: SdCardMetadata | null;
}

export interface SmartAttribute {
  id: number;
  name: string;
  value: number | null;
  raw_string: string | null;
  is_critical: boolean;
}

export interface TrimStatus {
  device: string;
  enabled: boolean;
  drive_type: "ssd" | "hdd" | "apple_silicon" | "sd_card" | "flash_memory" | "unknown";
  is_apple_internal: boolean;
  can_enable: boolean;
  notes: string;
}

export interface LargeFile {
  path: string;
  size: number;
  category: FileCategory;
  last_accessed: number | null;
  last_modified: number | null;
}

export interface DuplicateGroup {
  size: number;
  hash: string;
  files: string[];
  wasted_space: number;
}

export interface CacheEntry {
  app_name: string;
  path: string;
  size: number;
  is_safe_to_delete: boolean;
}

export interface SnapshotInfo {
  name: string;
  date: string;
  size_bytes: number | null;
}

export interface GhostCleanResult {
  files_removed: number;
  directories_removed: number;
  failed_removals: number;
  bytes_freed: number;
  cleaned_paths: string[];
}

export interface FlashIntegrityResult {
  tested_mb: number;
  passed: boolean;
  corrupted_mb: number;
  message: string;
}

export interface BenchmarkResult {
  mount_point: string;
  seq_read_mb_s: number;
  seq_write_mb_s: number;
  duration_secs: number;
}

export interface BenchmarkChunkResult {
  test_name: string;
  chunk_size_bytes: number;
  total_bytes: number;
  write_mb_s: number;
  read_mb_s: number;
  write_iops: number | null;
  read_iops: number | null;
}

export interface BenchmarkSuiteResult {
  mount_point: string;
  peak_read_mb_s: number;
  peak_write_mb_s: number;
  duration_secs: number;
  chunks: BenchmarkChunkResult[];
  video_class_rating: string | null;
  app_class_rating: string | null;
}

export interface BenchmarkHistoryRecord {
  id: number;
  device: string;
  mount_point: string;
  timestamp: number;
  peak_read_mb_s: number;
  peak_write_mb_s: number;
  video_class: string | null;
  app_class: string | null;
}

// ─── Continuous Stress Test & Mission Readiness ─────────────────────────────

export interface StressTestConfig {
  mount_point: string;
  duration_seconds?: number | null;
  target_mb?: number | null;
  workload_mode: "comprehensive" | "video_stream" | "iops_torture" | "counterfeit_verify";
  verify_integrity: boolean;
}

export interface StressTestSample {
  run_id?: number | null;
  timestamp_ms: number;
  elapsed_secs: number;
  round_number: number;
  phase: string;
  chunk_size_bytes: number;
  chunk_size_label: string;
  instant_mb_s: number;
  avg_mb_s: number;
  min_mb_s: number;
  max_mb_s: number;
  latency_ms: number;
  max_latency_ms: number;
  iops?: number | null;
  total_bytes_written: number;
  total_bytes_verified: number;
  corrupt_bytes: number;
  buffer_dropouts_count: number;
}

export interface StressTestSummary {
  run_id?: number | null;
  mount_point: string;
  total_duration_secs: number;
  total_bytes_written: number;
  total_bytes_verified: number;
  peak_seq_write_mb_s: number;
  sustained_seq_write_mb_s: number;
  min_instant_write_mb_s: number;
  peak_random_iops: number;
  p99_latency_ms: number;
  max_latency_ms: number;
  thermal_throttling_detected: boolean;
  speed_degradation_pct: number;
  buffer_dropouts: number;
  corruption_detected: boolean;
  corrupt_bytes: number;
  certification_badge: string;
  recommendation: string;
}

export interface StressTestStatus {
  is_running: boolean;
  mount_point?: string | null;
  current_sample?: StressTestSample | null;
  summary?: StressTestSummary | null;
}

export interface ProcessLockInfo {
  command: string;
  pid: number;
  user: string;
  file_path: string;
}

export interface FilesystemCheckResult {
  passed: boolean;
  exit_code: number;
  output: string;
  summary: string;
}

export interface UpdateInfo {
  current_version: string;
  latest_version: string;
  update_available: boolean;
  release_url: string;
}

export interface LatencyJitterResult {
  p50_ms: number;
  p95_ms: number;
  p99_ms: number;
  min_ms: number;
  max_ms: number;
  mean_ms: number;
  std_dev_ms: number;
  jitter_ratio: number;
  samples_count: number;
  rating: string;
  explanation: string;
  research_citation: string;
}

export interface FtlPumpingResult {
  cycles_tested: number;
  block_size_bytes: number;
  initial_speed_mb_s: number;
  final_speed_mb_s: number;
  average_speed_mb_s: number;
  speed_retention_pct: number;
  cycle_speeds: number[];
  cycle_latencies_ms: number[];
  wear_leveling_tier: string;
  verdict: string;
  bunnie_huang_notes: string;
  research_citation: string;
}

export interface ReadDisturbResult {
  read_cycles: number;
  baseline_read_mb_s: number;
  final_read_mb_s: number;
  drift_pct: number;
  soft_ecc_stress_detected: boolean;
  verdict: string;
  research_citation: string;
}

export interface FlashSixTellsSummary {
  jitter?: LatencyJitterResult | null;
  pumping?: FtlPumpingResult | null;
  read_disturb?: ReadDisturbResult | null;
  factory_age_years?: number | null;
  estimated_life_remaining_pct: number;
  retention_recommendation: string;
}

export interface HealthSnapshot {
  timestamp: number;
  health_score: number;
  temperature: number | null;
  percentage_used: number | null;
  available_spare: number | null;
  power_on_hours: number | null;
  data_written_tb: number | null;
}

export interface CategoryItem {
  name: string;
  path: string;
  size: number;
  kind: "directory" | "file" | "symlink";
  file_type: FileCategory;
  last_modified: number | null;
  parent_path: string;
  child_count?: number;
}

export interface CategorySummary {
  category: FileCategory;
  total_bytes: number;
  file_count: number;
  dir_count: number;
}

export interface PackagingTeardown {
  package_form_factor: string;
  internal_architecture: string;
  dimensions_mm: string;
  surface_area_mm2: number;
  thermal_dissipation_factor: string;
  decapping_difficulty: string;
  write_protect_mechanism: string;
  pin_count: number;
  bus_topology: string;
  is_monolith: boolean;
  silicon_die_count_estimate: number;
  teardown_notes: string;
}

export interface QuantumEntropyResult {
  samples_count: number;
  shannon_entropy_bits: number;
  min_entropy_bits: number;
  jitter_variance_ns: number;
  bitstream_hex: string;
  entropy_quality: string;
  physical_source: string;
  explanation: string;
}

export interface GhostHsmResult {
  algorithm: string;
  isolated_core: string;
  challenge_hex: string;
  signature_hex: string;
  public_key_fingerprint: string;
  host_ram_exposure: string;
  execution_time_us: number;
  security_verdict: string;
}

export interface FtlStealthAnalysis {
  total_advertised_lba_bytes: number;
  estimated_raw_nand_bytes: number;
  controller_reserve_bytes: number;
  over_provisioning_percent: number;
  dual_ftl_feasibility: string;
  knock_sequence_supported: boolean;
  stealth_vault_capacity_estimate: number;
  technical_breakdown: string;
}

export interface SpeedTier {
  id: string;
  name: string;
  tech: string;
  typical_read_mb_s: number;
  typical_write_mb_s: number;
  bus_limit: string;
  is_current: boolean;
}

export interface HardwareIntelReport {
  arch_type: string;
  architecture_name: string;
  silicon_tech: string;
  bus_interface: string;
  bus_limit: string;
  typical_read_mb_s: number;
  typical_write_mb_s: number;
  written_tb: number;
  estimated_total_tbw: number;
  percent_used: number;
  projected_years_left: string;
  tb_per_year: number;
  wear_tier: string;
  is_apple_silicon: boolean;
  is_removable: boolean;
  speed_tiers: SpeedTier[];
}

export interface CsdRegisterInfo {
  csd_structure_version: string;
  raw_hex: string;
  max_tran_speed_mhz: number;
  read_bl_len_bytes: number;
  card_capacity_bytes: number;
  perm_write_protect: boolean;
  tmp_write_protect: boolean;
  copy_flag: boolean;
  erase_block_size_sectors: number;
  wp_group_enable: boolean;
  is_counterfeit_risk: boolean;
  counterfeit_notes: string;
}

export interface BusSpeedSpec {
  mode_name: string;
  bus_width_bits: number;
  clock_freq_mhz: number;
  max_transfer_rate_mb_s: number;
  voltage_volts: number;
  pin_architecture: string;
  latency_budget_us: number;
  camera_compatibility: string;
}

export interface WearBlockState {
  block_id: number;
  pe_cycles: number;
  is_cold_data: boolean;
  is_hot_data: boolean;
  is_overprovisioned: boolean;
  is_bad: boolean;
}

export interface WearLevelingSimResult {
  algorithm: string;
  total_writes_performed: number;
  max_block_pe: number;
  min_block_pe: number;
  average_pe: number;
  std_dev_pe: number;
  bad_blocks_retired: number;
  projected_lifespan_writes: number;
  blocks: WearBlockState[];
  explanation: string;
}

export interface IsppPulse {
  step_number: number;
  voltage_volts: number;
  duration_us: number;
  passed_verification: boolean;
  electrons_tunneled: number;
}

export interface IsppSimResult {
  cell_condition: string;
  target_threshold_voltage: number;
  total_pulses_needed: number;
  total_programming_time_us: number;
  baseline_pulses: number;
  latency_inflation_factor: number;
  pulses: IsppPulse[];
  scientific_verdict: string;
}

export interface ArrheniusRetentionResult {
  ambient_temp_celsius: number;
  pe_cycle_count: number;
  rated_pe_limit: number;
  activation_energy_ev: number;
  estimated_retention_days: number;
  estimated_retention_years: number;
  acceleration_factor: number;
  room_temp_comparison_ratio: number;
  physics_explanation: string;
  recommendation: string;
}

export interface SdCardCid {
  manufacturer: string;
  manufacturer_id: string;
  oem_id: string;
  product_name: string;
  product_revision: string;
  serial_number: string;
  manufacturing_date: string;
  raw_date: string;
  speed_class: string;
  spec_version: string;
  capacity_bytes: number;
  capacity_formatted: string;
  erase_block_size_kb: number;
  bsd_name: string;
  mount_point: string;

  controller_architecture: string;
  microcontroller_core: string;
  wear_leveling_grade: string;
  wear_leveling_tier: string;
  bunnie_huang_intel: string;
  factory_age_years?: number | null;
  expected_retention_years?: number | null;
  dielectric_fatigue_score?: number | null;

  authenticity_rating: string;
  authenticity_badge_color: string;
  authenticity_summary: string;
  tells_passed: number;
  tells_total: number;
  tell_mid_status: string;
  tell_mid_passed: boolean;
  tell_serial_status: string;
  tell_serial_passed: boolean;
  tell_date_status: string;
  tell_date_passed: boolean;
  tell_product_name_status: string;
  tell_product_name_passed: boolean;
  tell_firmware_status: string;
  tell_firmware_passed: boolean;
  tell_capacity_status: string;
  tell_capacity_passed: boolean;

  crc7_checksum_valid: boolean;
  crc7_checksum_hex: string;

  data_source: string;
}

export interface SdAlignmentReport {
  partition_start_lba: number;
  offset_bytes: number;
  detected_au_size_mb: number;
  is_aligned: boolean;
  write_amplification_factor: number;
  thermal_penalty_percent: number;
  alignment_grade: string;
  verdict: string;
  technical_recommendation: string;
}

export interface SdA2CompatReport {
  is_a2_card: boolean;
  card_app_class: string;
  darwin_driver_cq_enabled: boolean;
  darwin_cache_flush_supported: boolean;
  benchmark_iops_expected_darwin: number;
  benchmark_iops_expected_linux_android: number;
  latency_impact: string;
  technical_explanation: string;
  optimization_tip: string;
}

export interface ModuloProbeBoundary {
  test_lba_gb: number;
  physical_target_gb: number;
  status: string;
  is_corrupted: boolean;
}

export interface ModuloProbeResult {
  advertised_capacity_gb: number;
  actual_silicon_gb: number;
  wrapping_threshold_gb: number;
  boundaries: ModuloProbeBoundary[];
  summary: string;
}

export interface SecurityCheckItem {
  name: string;
  category: string;
  passed: boolean;
  details: string;
  severity: string;
}

export interface SecurityAuditReport {
  overall_security_score: number;
  security_grade: string;
  checks_passed: number;
  checks_total: number;
  checks: SecurityCheckItem[];
  timestamp_utc: string;
}

// ─── Cluster Sweep & Format Optimization Lab Types ─────────────────────────

export interface ClusterSweepConfig {
  device_node: string;
  mount_point: string;
  volume_label: string;
  cluster_sizes_kb: number[];
  probe_size_mb: number;
  auto_apply_winner: boolean;
  sweep_mode?: 'fast_silicon' | 'exhaustive_reformat';
}

export interface ClusterSweepResult {
  cluster_size_kb: number;
  cluster_bytes: number;
  seq_write_mb_s: number;
  seq_read_mb_s: number;
  random_write_iops: number;
  random_read_iops: number;
  avg_latency_ms: number;
  slack_waste_pct: number;
  test_duration_secs: number;
}

export interface ClusterSweepProgress {
  is_running: boolean;
  is_complete: boolean;
  current_cluster_kb: number | null;
  current_stage: string;
  completed_sizes: number;
  total_sizes: number;
  live_speed_mb_s: number;
  results: ClusterSweepResult[];
  winner_cluster_kb: number | null;
  speedup_vs_baseline_pct: number | null;
  current_mount_point: string | null;
  error: string | null;
  log_messages: string[];
  final_verification?: ClusterSweepResult | null;
}

export interface ClusterSweepHistoryRecord {
  id: number;
  device_node: string;
  mount_point: string;
  volume_label: string;
  timestamp: number;
  sweep_mode: string;
  probe_size_mb: number;
  winner_cluster_kb: number | null;
  baseline_cluster_kb: number | null;
  speedup_pct: number | null;
  peak_write_mb_s: number | null;
  peak_read_mb_s: number | null;
  results: ClusterSweepResult[];
  notes: string | null;
  final_verification?: ClusterSweepResult | null;
}

export interface FormatStageEvent {
  stage: 'validating' | 'unmounting' | 'writing_geometry' | 'remounting' | 'verifying' | 'complete' | 'error';
  stage_index: number;
  total_stages: number;
  percentage: number;
  message: string;
  log_line?: string | null;
  new_mount_point?: string | null;
  error?: string | null;
}

export interface FormatResult {
  success: boolean;
  device_node: string;
  old_mount_point: string;
  new_mount_point: string;
  volume_label: string;
  cluster_size_kb: number;
  cluster_bytes: number;
  duration_secs: number;
  message: string;
  verified_write_mb_s?: number | null;
  verified_read_mb_s?: number | null;
  verified_random_iops?: number | null;
  verified_latency_ms?: number | null;
}



// Utilities
export function formatBytes(bytes: number, decimals = 1): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  if (bytes < 1) return "< 1 B";
  const k = 1024;
  const dm = Number.isFinite(decimals) && decimals >= 0 ? Math.floor(decimals) : 0;
  const units = ["B", "KB", "MB", "GB", "TB", "PB"];
  const rawIndex = Math.floor(Math.log(bytes) / Math.log(k));
  const i = Math.max(0, Math.min(rawIndex, units.length - 1));
  return `${parseFloat((bytes / Math.pow(k, i)).toFixed(dm))} ${units[i]}`;
}

export function formatDate(ts: number | null): string {
  if (!ts) return "—";
  const ms = ts > 10_000_000_000 ? ts : ts * 1000;
  return new Date(ms).toLocaleDateString("en-US", {
    year: "numeric", month: "short", day: "numeric", hour: "2-digit", minute: "2-digit"
  });
}

export function healthColor(score: number): string {
  if (score >= 80) return "#22c55e";
  if (score >= 50) return "#f59e0b";
  return "#ef4444";
}

export function healthLabel(score: number): string {
  if (score >= 80) return "Healthy";
  if (score >= 50) return "Fair";
  if (score >= 20) return "Poor";
  return "Critical";
}

// ─── Container & Cluster Navigation Models ─────────────────────────────────

export interface FileContainerGroup {
  id: string;
  name: string;
  path: string;
  icon: string;
  totalSize: number;
  files: LargeFile[];
  dominantCategory: FileCategory;
  categoryBreakdown: { category: FileCategory; bytes: number; count: number }[];
}

export interface HeavyweightContainer {
  name: string;
  path: string;
  size: number;
  child_count: number;
  pctOfDrive: number;
  icon: string;
  dominantCategory: FileCategory;
  categoryBreakdown: { category: FileCategory; bytes: number; pct: number }[];
  topChildren: { name: string; path: string; size: number; kind: "directory" | "file" | "symlink" }[];
}

export function extractContainerInfo(filePath: string): { id: string; name: string; path: string; icon: string; category?: FileCategory } {
  const norm = filePath.replace(/\\/g, "/");

  // Xcode DerivedData
  if (norm.includes("/Library/Developer/Xcode/DerivedData")) {
    const match = norm.match(/^(.*\/Library\/Developer\/Xcode\/DerivedData(?:\/[^/]+)?)/);
    const containerPath = match ? match[1] : norm.split("/Library/Developer/Xcode/DerivedData")[0] + "/Library/Developer/Xcode/DerivedData";
    const subName = containerPath.split("/").pop();
    return {
      id: containerPath,
      name: subName && subName !== "DerivedData" ? `Xcode: ${subName}` : "Xcode DerivedData",
      path: containerPath,
      icon: "🛠️",
      category: "xcode_data",
    };
  }

  // iOS Simulator Runtimes & Devices
  if (norm.includes("/Library/Developer/CoreSimulator")) {
    const match = norm.match(/^(.*\/Library\/Developer\/CoreSimulator(?:\/Devices)?)/);
    const containerPath = match ? match[1] : norm;
    return {
      id: containerPath,
      name: "iOS Simulator Devices & Runtimes",
      path: containerPath,
      icon: "📱",
      category: "xcode_data",
    };
  }

  // Docker disk and VM images
  if (norm.includes("/com.docker.docker") || norm.includes("/.docker")) {
    const match = norm.match(/^(.*(?:\/Library\/Containers\/com\.docker\.docker|\/\.docker))/);
    const containerPath = match ? match[1] : norm;
    return {
      id: containerPath,
      name: "Docker VM & Container Storage",
      path: containerPath,
      icon: "🐳",
      category: "virtualization",
    };
  }

  // macOS App Sandboxes: ~/Library/Containers/<bundle-id>
  const sandboxMatch = norm.match(/^(.*\/Library\/Containers\/([^/]+))/);
  if (sandboxMatch) {
    const containerPath = sandboxMatch[1];
    const bundleId = sandboxMatch[2];
    const friendly = bundleId.split(".").pop() || bundleId;
    return {
      id: containerPath,
      name: `Sandbox: ${friendly}`,
      path: containerPath,
      icon: "📦",
      category: "application",
    };
  }

  // macOS App Group Containers: ~/Library/Group Containers/<id>
  const groupMatch = norm.match(/^(.*\/Library\/Group Containers\/([^/]+))/);
  if (groupMatch) {
    const containerPath = groupMatch[1];
    const id = groupMatch[2];
    const friendly = id.split(".").pop() || id;
    return {
      id: containerPath,
      name: `Group: ${friendly}`,
      path: containerPath,
      icon: "👥",
      category: "system_cache",
    };
  }

  // macOS Caches: ~/Library/Caches/<app>
  const cacheMatch = norm.match(/^(.*\/Library\/Caches\/([^/]+))/);
  if (cacheMatch) {
    const containerPath = cacheMatch[1];
    const app = cacheMatch[2];
    return {
      id: containerPath,
      name: `Cache: ${app}`,
      path: containerPath,
      icon: "🗂️",
      category: "system_cache",
    };
  }

  // macOS App Support: ~/Library/Application Support/<app>
  const appSupportMatch = norm.match(/^(.*\/Library\/Application Support\/([^/]+))/);
  if (appSupportMatch) {
    const containerPath = appSupportMatch[1];
    const app = appSupportMatch[2];
    return {
      id: containerPath,
      name: `App Support: ${app}`,
      path: containerPath,
      icon: "⚙️",
      category: "application",
    };
  }

  // Downloads Folder
  const downloadsMatch = norm.match(/^(.*\/Downloads(?:\/[^/]+)?)/);
  if (norm.includes("/Downloads")) {
    const match = norm.match(/^(.*\/Downloads)/);
    const containerPath = match ? match[1] : norm;
    return {
      id: containerPath,
      name: "Downloads Folder",
      path: containerPath,
      icon: "📥",
      category: "other",
    };
  }

  // Desktop Folder
  if (norm.includes("/Desktop")) {
    const match = norm.match(/^(.*\/Desktop)/);
    const containerPath = match ? match[1] : norm;
    return {
      id: containerPath,
      name: "Desktop",
      path: containerPath,
      icon: "🖥️",
      category: "other",
    };
  }

  // Virtualization / VM Images
  if (
    norm.includes("/Virtual Machines") ||
    norm.includes(".utm") ||
    norm.includes(".pvm") ||
    norm.includes(".vdi") ||
    norm.includes(".qcow2")
  ) {
    const lastSlash = norm.lastIndexOf("/");
    const containerPath = lastSlash > 0 ? norm.substring(0, lastSlash) : norm;
    const folderName = containerPath.split("/").pop() || "Virtual Machines";
    return {
      id: containerPath,
      name: folderName.endsWith(".localized") ? folderName.replace(".localized", "") : folderName,
      path: containerPath,
      icon: "💻",
      category: "virtualization",
    };
  }

  // Rust toolchains & crates
  if (norm.includes("/.cargo") || norm.includes("/.rustup")) {
    const match = norm.match(/^(.*(?:\/\.cargo|\/\.rustup))/);
    const containerPath = match ? match[1] : norm;
    return {
      id: containerPath,
      name: "Rust Toolchain & Cargo Crates",
      path: containerPath,
      icon: "🦀",
      category: "developer",
    };
  }

  // Node modules
  if (norm.includes("/node_modules")) {
    const match = norm.match(/^(.*\/node_modules)/);
    const containerPath = match ? match[1] : norm;
    const parentFolder = containerPath.split("/").slice(-2, -1)[0] || "project";
    return {
      id: containerPath,
      name: `node_modules (${parentFolder})`,
      path: containerPath,
      icon: "📦",
      category: "developer",
    };
  }

  // Generic Parent Directory
  const lastSlash = norm.lastIndexOf("/");
  if (lastSlash > 0) {
    const parent = norm.substring(0, lastSlash);
    const name = parent.split("/").pop() || parent;
    return {
      id: parent,
      name: name,
      path: parent,
      icon: "📁",
    };
  }

  return {
    id: norm,
    name: norm.split("/").pop() || norm,
    path: norm,
    icon: "📁",
  };
}

export function groupFilesByContainer(files: LargeFile[]): FileContainerGroup[] {
  const map = new Map<string, { info: ReturnType<typeof extractContainerInfo>; files: LargeFile[] }>();
  for (const f of files) {
    const info = extractContainerInfo(f.path);
    if (!map.has(info.id)) {
      map.set(info.id, { info, files: [] });
    }
    map.get(info.id)!.files.push(f);
  }

  const groups: FileContainerGroup[] = [];
  for (const [, entry] of map.entries()) {
    const totalSize = entry.files.reduce((acc, f) => acc + f.size, 0);
    // Sort files in container by size desc
    entry.files.sort((a, b) => b.size - a.size);

    // Compute category breakdown
    const catMap = new Map<FileCategory, { bytes: number; count: number }>();
    for (const f of entry.files) {
      const existing = catMap.get(f.category) ?? { bytes: 0, count: 0 };
      existing.bytes += f.size;
      existing.count += 1;
      catMap.set(f.category, existing);
    }
    const categoryBreakdown = Array.from(catMap.entries())
      .map(([category, val]) => ({ category, bytes: val.bytes, count: val.count }))
      .sort((a, b) => b.bytes - a.bytes);

    const dominantCategory = categoryBreakdown[0]?.category ?? "other";

    groups.push({
      id: entry.info.id,
      name: entry.info.name,
      path: entry.info.path,
      icon: entry.info.icon,
      totalSize,
      files: entry.files,
      dominantCategory,
      categoryBreakdown,
    });
  }

  // Sort groups by total size desc
  groups.sort((a, b) => b.totalSize - a.totalSize);
  return groups;
}

export function findHeavyweightContainers(
  root: FileNode,
  minBytes = 50_000_000,
  maxContainers = 16
): HeavyweightContainer[] {
  const candidates: FileNode[] = [];

  function search(node: FileNode, depth: number) {
    if (depth > 4) return;
    if (node.kind !== "directory" || !node.children) return;

    for (const child of node.children) {
      if (child.kind === "directory" && child.size >= minBytes) {
        const isClusterRoot =
          child.name === "DerivedData" ||
          child.name === "Containers" ||
          child.name === "Caches" ||
          child.name === "Application Support" ||
          child.name === "Downloads" ||
          child.name === "Virtual Machines" ||
          child.name === ".docker" ||
          child.name === "node_modules" ||
          child.name === "Developer";

        if (
          isClusterRoot ||
          depth >= 2 ||
          !child.children ||
          child.children.length === 0 ||
          child.children.every((c) => c.size < child.size * 0.7)
        ) {
          candidates.push(child);
        } else {
          search(child, depth + 1);
        }
      }
    }
  }

  search(root, 1);
  if (candidates.length === 0 && root.children) {
    for (const child of root.children) {
      if (child.kind === "directory" && child.size > 0) {
        candidates.push(child);
      }
    }
  }

  candidates.sort((a, b) => b.size - a.size);
  const selected = candidates.slice(0, maxContainers);

  return selected.map((node) => {
    const info = extractContainerInfo(node.path);
    const pctOfDrive = root.size > 0 ? (node.size / root.size) * 100 : 0;

    const catMap = new Map<FileCategory, number>();
    function tally(n: FileNode) {
      if (n.kind !== "directory") {
        catMap.set(n.file_type, (catMap.get(n.file_type) ?? 0) + n.size);
      }
      if (n.children) {
        for (const c of n.children) tally(c);
      }
    }
    tally(node);

    const categoryBreakdown = Array.from(catMap.entries())
      .map(([cat, bytes]) => ({ category: cat, bytes, pct: node.size > 0 ? (bytes / node.size) * 100 : 0 }))
      .sort((a, b) => b.bytes - a.bytes);

    const dominantCategory = categoryBreakdown[0]?.category ?? node.file_type ?? "other";

    const topChildren = (node.children ?? [])
      .slice()
      .sort((a, b) => b.size - a.size)
      .slice(0, 4)
      .map((c) => ({ name: c.name, path: c.path, size: c.size, kind: c.kind }));

    return {
      name: info.name !== node.name && info.name !== "Unknown" ? `${info.name}` : node.name,
      path: node.path,
      size: node.size,
      child_count: node.child_count,
      pctOfDrive,
      icon: info.icon,
      dominantCategory,
      categoryBreakdown,
      topChildren,
    };
  });
}

// ─── File & Container Safety Classification System ─────────────────────────

export type SafetyTier = "safe_to_purge" | "review_contents" | "high_caution";

export interface FileSafetyInfo {
  tier: SafetyTier;
  badgeLabel: string;
  badgeIcon: string;
  badgeColor: string;
  badgeBg: string;
  headline: string;
  explanation: string;
  reassurance: string;
  isInstaller: boolean;
  isBuildArtifact: boolean;
}

export function evaluateFileSafety(filePath?: string | null, category?: FileCategory | null): FileSafetyInfo {
  if (!filePath) {
    return {
      tier: "review_contents",
      badgeLabel: "Review File",
      badgeIcon: "🟡",
      badgeColor: "#f59e0b",
      badgeBg: "rgba(245, 158, 11, 0.12)",
      headline: "File Information",
      explanation: "Verify this item before taking action.",
      reassurance: "🛡️ Safe to Trash: Can be recovered from macOS Trash at any time if needed.",
      isInstaller: false,
      isBuildArtifact: false,
    };
  }
  const norm = filePath.replace(/\\/g, "/").toLowerCase();

  // 🔴 High Caution FIRST: Protected user data, credentials, databases, VMs, and active repos
  // Must run before cache/temp heuristics so e.g. Application Support/.cache/state.sqlite is never safe_to_purge.
  const isVirtualDisk =
    norm.endsWith(".vmdk") || norm.endsWith(".qcow2") || norm.endsWith(".vdi") || norm.endsWith(".pvm");
  const isDb =
    norm.endsWith(".sqlite") || norm.endsWith(".sqlite3") || norm.endsWith(".db") || norm.endsWith(".realm");
  const isCredentialOrKey =
    norm.includes(".keychain") ||
    norm.endsWith(".p12") ||
    norm.endsWith(".pem") ||
    norm.includes("/.ssh/") ||
    norm.endsWith("/.ssh");
  const isSystemAppSupport =
    norm.includes("application support") || norm.includes("/library/preferences/");
  const isProtectedUserFolder =
    norm.includes("/documents/") ||
    norm.endsWith("/documents") ||
    norm.includes("/desktop/") ||
    norm.endsWith("/desktop") ||
    norm.includes("/photos/") ||
    norm.endsWith("/photos") ||
    norm.includes("/mail/") ||
    norm.endsWith("/mail");
  const isGitRepo = norm.includes("/.git/") || norm.endsWith("/.git");

  if (
    isVirtualDisk ||
    isDb ||
    isCredentialOrKey ||
    isSystemAppSupport ||
    isProtectedUserFolder ||
    isGitRepo ||
    category === "virtualization" ||
    category === "database_log"
  ) {
    return {
      tier: "high_caution",
      badgeLabel: "High Caution",
      badgeIcon: "🔴",
      badgeColor: "#ef4444",
      badgeBg: "rgba(239, 68, 68, 0.12)",
      headline: isVirtualDisk
        ? "Active Virtual Machine Disk"
        : isCredentialOrKey
          ? "Protected Credentials / Keys"
          : isProtectedUserFolder
            ? "Protected Personal Data"
            : "Active Database / System Data",
      explanation:
        "Trashing this file may break virtual machines, database tables, repositories, credentials, or personal documents. Double check before deleting.",
      reassurance: "⚠️ Exercise Caution: Placed in macOS Trash so you can put it back if an app stops opening.",
      isInstaller: false,
      isBuildArtifact: false,
    };
  }

  // 🟢 Safe to Purge: Installers, DMGs, PKGs, ISOs, Caches, DerivedData, node_modules, target
  const isDmgOrPkg = norm.endsWith(".dmg") || norm.endsWith(".pkg") || norm.endsWith(".iso");
  const isCacheOrArtifact =
    norm.includes("/deriveddata") ||
    norm.includes("/coresimulator") ||
    norm.includes("/library/caches") ||
    norm.includes("/caches/") ||
    norm.endsWith("/caches") ||
    norm.includes("/.cache") ||
    norm.includes("/node_modules") ||
    norm.includes("/target/debug") ||
    norm.includes("/target/release") ||
    norm.includes("/homebrew/downloads") ||
    norm.endsWith(".crdownload") ||
    norm.endsWith(".tmp");

  if (isDmgOrPkg || isCacheOrArtifact || category === "xcode_data" || category === "system_cache") {
    return {
      tier: "safe_to_purge",
      badgeLabel: isDmgOrPkg ? "Leftover Installer" : "Rebuildable Cache",
      badgeIcon: "🟢",
      badgeColor: "#22c55e",
      badgeBg: "rgba(34, 197, 94, 0.12)",
      headline: isDmgOrPkg ? "Leftover Installer Disk Image" : "Rebuildable Cache / Build Artifact",
      explanation: isDmgOrPkg
        ? "This file is an installer (.dmg/.pkg). If this app is already dragged to Applications, this installer is 100% redundant."
        : "This file is a cache or build artifact. Tools like Xcode, Cargo, or Homebrew regenerate it automatically when needed.",
      reassurance: "🛡️ Safe to Trash: Can be recovered from macOS Trash at any time if needed.",
      isInstaller: isDmgOrPkg,
      isBuildArtifact: isCacheOrArtifact,
    };
  }

  // 🟡 Review Before Trashing: General Archives (.zip, .tar), Media, Documents, etc.
  const isZipArchive =
    norm.endsWith(".zip") || norm.endsWith(".tar") || norm.endsWith(".gz") || norm.endsWith(".7z") || norm.endsWith(".rar");
  return {
    tier: "review_contents",
    badgeLabel: isZipArchive ? "Review Archive" : "Review File",
    badgeIcon: "🟡",
    badgeColor: "#f59e0b",
    badgeBg: "rgba(245, 158, 11, 0.12)",
    headline: isZipArchive ? "Compressed Archive" : "Personal File or Media Asset",
    explanation: isZipArchive
      ? "This is a compressed archive. Verify you don't need its contents or have already unpacked what you need."
      : "Verify this file is no longer needed before moving it to Trash.",
    reassurance: "🛡️ Moved to macOS Trash: You can easily restore it from your Trash bin at any time.",
    isInstaller: false,
    isBuildArtifact: false,
  };
}

export function evaluateContainerSafety(group: FileContainerGroup): {
  dominantTier: SafetyTier;
  badgeLabel: string;
  badgeIcon: string;
  badgeColor: string;
  badgeBg: string;
  actionLabel: string;
  explanation: string;
  dmgCount: number;
  totalSize: number;
} {
  const safeties = group.files.map((f) => evaluateFileSafety(f.path, f.category));
  const hasCaution = safeties.some((s) => s.tier === "high_caution");
  const allSafe = safeties.every((s) => s.tier === "safe_to_purge");
  const dmgCount = group.files.filter((f) => {
    const l = (f.path || "").toLowerCase();
    return l.endsWith(".dmg") || l.endsWith(".pkg") || l.endsWith(".iso");
  }).length;

  if (hasCaution) {
    return {
      dominantTier: "high_caution",
      badgeLabel: "Contains VM / Database",
      badgeIcon: "🔴",
      badgeColor: "#ef4444",
      badgeBg: "rgba(239, 68, 68, 0.14)",
      actionLabel: "⚠️ Trash with Caution",
      explanation: "Contains virtual disks or database files. Double check before moving to Trash.",
      dmgCount,
      totalSize: group.totalSize,
    };
  }

  if (allSafe || (dmgCount > 0 && dmgCount === group.files.length)) {
    return {
      dominantTier: "safe_to_purge",
      badgeLabel: dmgCount > 0 ? `${dmgCount} Leftover Installers (Safe)` : "Safe Rebuildable Cache",
      badgeIcon: "🟢",
      badgeColor: "#22c55e",
      badgeBg: "rgba(34, 197, 94, 0.14)",
      actionLabel: dmgCount > 0 ? "✨ Clean Installers" : "✨ Purge Cache",
      explanation: "All files in this container are installer disk images or regenerable caches.",
      dmgCount,
      totalSize: group.totalSize,
    };
  }

  return {
    dominantTier: "review_contents",
    badgeLabel: "Review Contents First",
    badgeIcon: "🟡",
    badgeColor: "#f59e0b",
    badgeBg: "rgba(245, 158, 11, 0.14)",
    actionLabel: "🗑️ Move to Trash",
    explanation: "Contains personal archives, downloads, or media files.",
    dmgCount,
    totalSize: group.totalSize,
  };
}

export function evaluateHeavyweightSafety(container?: HeavyweightContainer | null): {
  tier: SafetyTier;
  badgeLabel: string;
  badgeIcon: string;
  badgeColor: string;
  badgeBg: string;
  explanation: string;
} {
  const norm = (container?.path || "").replace(/\\/g, "/").toLowerCase();

  if (
    norm.includes("virtual machines") ||
    norm.includes(".docker") ||
    norm.includes("parallels") ||
    norm.includes("application support") ||
    norm.includes("/.ssh") ||
    norm.includes("/documents") ||
    norm.includes("/desktop") ||
    norm.includes("/photos") ||
    norm.includes("/mail")
  ) {
    return {
      tier: "high_caution",
      badgeLabel: "Protected / VM Hub",
      badgeIcon: "🔴",
      badgeColor: "#ef4444",
      badgeBg: "rgba(239, 68, 68, 0.14)",
      explanation: "Contains active guest OS images, app data, or protected personal files.",
    };
  }

  if (norm.includes("downloads")) {
    return {
      tier: "review_contents",
      badgeLabel: "Review Recommended",
      badgeIcon: "🟡",
      badgeColor: "#f59e0b",
      badgeBg: "rgba(245, 158, 11, 0.14)",
      explanation: "May contain important personal downloads alongside leftover installer disk images and archives.",
    };
  }

  if (
    norm.includes("deriveddata") ||
    norm.includes("coresimulator") ||
    norm.includes("caches") ||
    norm.includes("node_modules")
  ) {
    return {
      tier: "safe_to_purge",
      badgeLabel: "Rebuildable Cache",
      badgeIcon: "🟢",
      badgeColor: "#22c55e",
      badgeBg: "rgba(34, 197, 94, 0.14)",
      explanation: "Build artifacts and caches that rebuild automatically on demand.",
    };
  }

  return {
    tier: "review_contents",
    badgeLabel: "Storage Cluster",
    badgeIcon: "🟡",
    badgeColor: "#f59e0b",
    badgeBg: "rgba(245, 158, 11, 0.14)",
    explanation: "High-density folder cluster.",
  };
}

// ─── File Recovery & Rescue Data Models ─────────────────────────────────────

export interface RecoverableFile {
  id: string;
  original_path: string;
  file_name: string;
  size_bytes: number;
  source_category: string;
  file_type: string;
  detected_extension: string;
  recovery_confidence: "high" | "moderate" | "carved";
  confidence_label: string;
  modified_timestamp?: number | null;
  exif_camera_model?: string | null;
  exif_date_time?: string | null;
  preview_available: boolean;
  preview_snippet?: string | null;
  embedded_jpeg_available: boolean;
  unclosed_video_stream: boolean;
  wav_salvage_available: boolean;
  hex_preview?: string | null;
  suggested_restored_name?: string | null;
  companion_file_path?: string | null;
}

export interface RecoveryScanResult {
  mount_point: string;
  total_recoverable_files: number;
  total_recoverable_bytes: number;
  photos_count: number;
  videos_count: number;
  documents_count: number;
  audio_count: number;
  others_count: number;
  items: RecoverableFile[];
  scan_duration_secs: number;
  scan_log: string[];
}

export interface RecoverItemRequest {
  id: string;
  original_path: string;
  target_file_name: string;
}

export interface RecoveryExecutionResult {
  success: boolean;
  destination_dir: string;
  files_recovered: number;
  bytes_recovered: number;
  recovered_file_paths: string[];
  errors: string[];
  duration_secs: number;
}

// TypeSafe JEV System One Integration types
export interface JevStatus {
  has_key: boolean;
  key_preview: string | null;
  endpoint: string;
  provider_id?: string;
  provider_name?: string;
  endpoint_url?: string;
  is_offline_only?: boolean;
}

export interface JevDriveTelemetry {
  volume_name: string;
  filesystem: string;
  total_bytes: number;
  used_bytes: number;
  allocation_block_size?: number | null;
  temperature_c?: number | null;
  wear_percentage?: number | null;
  read_errors?: number | null;
  is_removable: boolean;
}

export interface JevTriageVerdict {
  safe_to_operate: boolean;
  risk_tier: "optimal" | "advisory" | "critical" | string;
  recommended_cluster_kb?: number | null;
  plain_analysis: string;
  confidence: number;
  source: string;
}




export interface AdvisorTelemetryEntry {
  id: number;
  timestamp: string;
  provider_id: string;
  provider_name: string;
  mode: "remote_byok" | "local_offline" | string;
  endpoint_url: string;
  auth_header_redacted: boolean;
  redacted_fields: string[];
  request_json: unknown;
  response_json: unknown;
  http_status?: number | null;
  latency_ms: number;
  success: boolean;
  error_message?: string | null;
}

export interface RuntimeCapabilities {
  platform: "macos" | "linux" | "ios" | "other";
  edition: "direct_lab" | "mac_app_store" | "ios_app_store";
  is_app_sandboxed: boolean;
  supports_raw_smart: boolean;
  supports_destructive_format: boolean;
  supports_tm_snapshots: boolean;
  supports_byok_network: boolean;
  supports_speed_test: boolean;
  supports_folder_scan: boolean;
}
