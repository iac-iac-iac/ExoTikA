pub mod app_log;
pub mod commands;
pub mod crash;
mod paths;
mod redaction;
pub mod settings;
pub mod telemetry;

pub use settings::apply_settings_from_db;

use tauri::AppHandle;

pub fn bootstrap_filesystem(
    app: &AppHandle,
) -> Result<(), String> {
    let logs_dir = paths::logs_dir(app)?;
    let crash_d = paths::crash_dir(app)?;
    std::fs::create_dir_all(&logs_dir).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&crash_d).map_err(|e| e.to_string())?;
    crash::init(crash_d);
    app_log::init(logs_dir);
    app_log::log_line("obs", "ExoTikA bootstrap complete");
    Ok(())
}
