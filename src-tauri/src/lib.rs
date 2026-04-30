mod auth;
mod backup;
mod chat;
mod db;
mod llm;
mod memory;
mod obs;
mod safety;

use auth::AuthState;
use chat::HttpClient;
use tauri::Manager;
use db::commands::AppDirs;
use db::DbPool;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AuthState::default())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_local_data_dir()
                .map_err(|e| e.to_string())?;
            std::fs::create_dir_all(&data_dir).map_err(|e| e.to_string())?;
            let db_path = data_dir.join("exo.db");
            let backup_dir = data_dir.join("backups");
            std::fs::create_dir_all(&backup_dir).map_err(|e| e.to_string())?;
            obs::bootstrap_filesystem(&app.handle())?;
            app.manage(DbPool::new(db_path));
            app.manage(AppDirs { backup_dir });
            let http = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(120))
                .connect_timeout(std::time::Duration::from_secs(25))
                .build()
                .map_err(|e| e.to_string())?;
            app.manage(HttpClient(http));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            auth::auth_is_setup,
            auth::auth_complete_setup,
            auth::auth_lock,
            auth::auth_unlock_pin,
            auth::auth_unlock_password,
            auth::auth_activity_tick,
            auth::auth_verify_master_password,
            auth::auth_change_pin,
            auth::auth_recover_pin_with_secret,
            auth::auth_recover_pin_with_key,
            auth::auth_rotate_recovery_key,
            auth::auth_get_secret_hint,
            auth::auth_get_lock_settings,
            auth::auth_set_lock_timeout,
            db::commands::data_db_open,
            db::commands::data_schema_version,
            db::commands::data_paths,
            db::commands::data_user_profile_get,
            db::commands::data_backup_status,
            db::commands::data_backup_set_user_path,
            db::commands::data_backup_run_now,
            db::commands::data_backup_tick,
            db::commands::data_backup_restore,
            obs::commands::obs_settings_get,
            obs::commands::obs_settings_set,
            obs::commands::obs_open_logs_folder,
            obs::commands::obs_clear_logs,
            obs::commands::obs_report_js_error,
            chat::commands::llm_openrouter_status,
            chat::commands::llm_openrouter_set_key,
            chat::commands::llm_openrouter_clear_key,
            chat::commands::llm_models_list,
            chat::commands::llm_embedding_models_list,
            chat::commands::chat_settings_get,
            chat::commands::chat_settings_set,
            chat::commands::chat_threads_list,
            chat::commands::chat_thread_create,
            chat::commands::chat_messages_list,
            chat::commands::chat_send,
            chat::commands::chat_retry_message,
            chat::commands::chat_submit_draft,
            chat::commands::chat_usage_totals,
            chat::commands::chat_thread_delete,
            chat::commands::chat_draft_delete,
            chat::commands::raw_notes_list,
            chat::commands::raw_note_create,
            chat::commands::raw_note_send_to_chat,
            chat::commands::raw_note_delete,
            memory::commands::memory_facts_list,
            memory::commands::memory_fact_get,
            memory::commands::memory_fact_update,
            memory::commands::memory_fact_forget,
            memory::commands::memory_fact_restore,
            memory::commands::memory_search,
            memory::commands::memory_tags_list,
            memory::commands::memory_candidates_pending_for_thread,
            memory::commands::memory_candidate_reject,
            memory::commands::memory_candidate_accept,
            memory::commands::memory_events_list,
            memory::commands::memory_suggest_from_assistant_message,
            memory::commands::palace_wings_list,
            memory::commands::palace_wing_create,
            memory::commands::palace_rooms_list,
            memory::commands::palace_room_create,
            memory::commands::palace_drawers_list,
            memory::commands::palace_drawers_recent,
            memory::commands::palace_drawers_search,
            memory::commands::palace_ingest_file,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
