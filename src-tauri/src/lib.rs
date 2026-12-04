// FlashPulse — macOS Drive Health & Storage Visualizer
// Main entry point

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod db;
pub mod diagnostics;
mod health;
mod hygiene;
pub mod jev;
mod scanner;
pub mod security;
mod types;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .try_init()
        .ok();

    #[cfg_attr(any(target_os = "android", target_os = "ios"), allow(unused_mut))]
    let mut builder = tauri::Builder::default();
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        builder = builder.plugin(tauri_plugin_shell::init());
    }
    builder
        .setup(|app| {
            // Initialize SQLite database (migrate legacy driveduster.db -> flashpulse.db if needed)
            let app_data_dir = app
                .path()
                .app_data_dir()
                .expect("Failed to get app data directory");
            std::fs::create_dir_all(&app_data_dir).ok();

            let legacy_db_path = app_data_dir.join("driveduster.db");
            let db_path = app_data_dir.join("flashpulse.db");
            if legacy_db_path.exists() && !db_path.exists() {
                match std::fs::copy(&legacy_db_path, &db_path) {
                    Ok(_) => {
                        for suffix in ["-wal", "-shm"] {
                            let legacy_sidecar =
                                app_data_dir.join(format!("driveduster.db{}", suffix));
                            let new_sidecar =
                                app_data_dir.join(format!("flashpulse.db{}", suffix));
                            if legacy_sidecar.exists() && !new_sidecar.exists() {
                                let _ = std::fs::copy(&legacy_sidecar, &new_sidecar);
                            }
                        }
                        log::info!("Migrated legacy database driveduster.db to flashpulse.db");
                    }
                    Err(e) => {
                        log::warn!(
                            "Failed to copy driveduster.db to flashpulse.db ({}); falling back to driveduster.db",
                            e
                        );
                    }
                }
            }

            let target_db = if db_path.exists() || !legacy_db_path.exists() {
                db_path
            } else {
                legacy_db_path
            };
            db::init(target_db).expect("Failed to initialize database");

            #[cfg(target_os = "macos")]
            {
                let menu = tauri::menu::Menu::default(app.handle())?;
                use tauri::{Emitter, menu::{MenuItem, HELP_SUBMENU_ID}};
                let item = menu.get(HELP_SUBMENU_ID).ok_or("Missing default Help menu")?;
                let help = item.as_submenu().ok_or("Invalid default Help menu")?;
                for (id, label) in [
                    ("help-quick-start", "Quick Start: What FlashPulse Does"),
                    ("help-permissions", "Permissions & Privacy Guide"),
                    ("help-security", "Security & Formal Testing"),
                    ("help-telemetry", "Inspect Advisor Telemetry Log (Sent & Received)"),
                ] {
                    help.append(&MenuItem::with_id(app, id, label, true, None::<&str>)?)?;
                }
                app.set_menu(menu)?;
                app.on_menu_event(|app_handle, event| {
                    let (channel, page) = match event.id().as_ref() {
                        "help-quick-start" => ("menu-open-help", "quickstart"),
                        "help-security" => ("menu-open-help", "security"),
                        "help-permissions" => ("menu-open-security", "permissions"),
                        "help-telemetry" => ("menu-open-advisor-telemetry", "telemetry"),
                        _ => return,
                    };
                    let _ = app_handle.emit(channel, page);
                });
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            security::get_runtime_capabilities,
            // Scanner commands
            commands::scanner::get_volumes,
            commands::scanner::scan_directory,
            commands::scanner::get_cached_scan,
            commands::scanner::get_cached_scan_summary,
            commands::scanner::quick_check_directory,
            commands::scanner::cancel_scan,
            commands::scanner::prune_scan_caches,
            commands::scanner::get_category_files,
            commands::scanner::get_category_summary,
            commands::scanner::get_session_delta_report,
            // Health commands
            commands::health::get_drive_health,
            commands::health::get_all_drives_health,
            commands::health::get_trim_status,
            commands::health::enable_trim,
            commands::health::get_health_history,
            commands::health::check_smartctl_status,
            commands::health::install_smartmontools,
            commands::health::get_host_arch,
            commands::health::get_hardware_intel_report,
            commands::health::get_wear_actuarial_model,
            // Flash Diagnostics & Health Tells commands
            commands::diagnostics::probe_latency_jitter,
            commands::diagnostics::probe_ftl_pumping,
            commands::diagnostics::probe_read_disturb,
            // Hygiene commands
            commands::hygiene::find_large_files,
            commands::hygiene::find_duplicates,
            commands::hygiene::scan_caches,
            commands::hygiene::list_time_machine_snapshots,
            commands::hygiene::delete_time_machine_snapshot,
            commands::hygiene::find_old_downloads,
            commands::hygiene::get_storage_insights,
            // Utility commands
            commands::util::trash_path,
            commands::util::open_in_finder,
            commands::util::get_file_info,
            commands::util::run_benchmark,
            commands::util::run_multi_size_benchmark,
            commands::util::clean_camera_ghost_files,
            commands::util::verify_flash_integrity,
            commands::util::get_drive_locks,
            commands::util::eject_volume,
            commands::util::verify_filesystem,
            commands::util::get_benchmark_history,
            commands::util::check_full_disk_access,
            commands::util::open_full_disk_access_settings,
            commands::util::check_for_updates,
            // File Recovery commands
            commands::recovery::scan_recoverable_files,
            commands::recovery::recover_selected_files,
            commands::recovery::get_default_recovery_dir,
            commands::recovery::extract_embedded_jpeg,
            commands::recovery::salvage_damaged_media,
            commands::recovery::get_file_hex_preview,
            // SD Card & Controller Lab commands
            commands::sd_card::get_sd_card_controller_info,
            commands::sd_card::get_sd_card_csd_info,
            commands::sd_card::get_sd_bus_spec_matrix,
            commands::sd_card::calculate_arrhenius_retention,
            commands::sd_card::get_sd_alignment_report,
            commands::sd_card::get_sd_a2_compat_report,
            commands::sd_card::simulate_modulo_probe_report,
            commands::controller_lab::get_packaging_teardown,
            commands::controller_lab::probe_quantum_entropy,
            commands::controller_lab::simulate_ghost_hsm_challenge,
            commands::controller_lab::get_ftl_stealth_analysis,
            commands::controller_lab::simulate_wear_leveling,
            commands::controller_lab::simulate_ispp_pulse_train,
            // Continuous Stress Test & Mission Readiness
            commands::stress_test::start_continuous_stress_test,
            commands::stress_test::stop_continuous_stress_test,
            commands::stress_test::get_stress_test_status,
            // Cluster Size Sweep & Format Lab
            commands::format_lab::start_cluster_size_sweep,
            commands::format_lab::stop_cluster_size_sweep,
            commands::format_lab::get_cluster_sweep_status,
            commands::format_lab::issue_format_approval,
            commands::format_lab::apply_cluster_format,
            commands::format_lab::get_cluster_sweep_history,
            commands::format_lab::delete_cluster_sweep_history,
            commands::format_lab::clear_cluster_sweep_history,
            // Security Defense Shield
            security::get_security_audit_report,
            // TypeSafe JEV System One Integration
            commands::jev::get_advisor_telemetry_log,
            commands::jev::clear_advisor_telemetry_log,
            commands::jev::get_jev_status,
            commands::jev::save_jev_key,
            commands::jev::remove_jev_key,
            commands::jev::evaluate_drive_with_jev,
        ])
        .run(tauri::generate_context!())
        .expect("error while running flashpulse");
}
