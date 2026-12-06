mod commands;
mod db;
mod models;

use db::{init_db_at_path, DbState};
use std::sync::Mutex;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .expect("Failed to resolve app_data_dir");
            std::fs::create_dir_all(&app_data_dir)
                .expect("Failed to create app_data_dir");

            let db_path = app_data_dir.join("journ_ex.db");
            let conn = init_db_at_path(&db_path)
                .expect("Failed to initialize SQLite database");

            app.manage(DbState(Mutex::new(conn)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::set_setting,
            commands::get_payment_methods,
            commands::create_payment_method,
            commands::update_payment_method,
            commands::delete_payment_method,
            commands::add_transaction,
            commands::delete_transaction,
            commands::get_day_transactions,
            commands::get_totals_summary,
            commands::get_year_calendar,
            commands::sync_periodic_rules,
            commands::get_periodic_rules,
            commands::create_periodic_rule,
            commands::update_periodic_rule,
            commands::delete_periodic_rule,
            commands::get_savings_target,
            commands::upsert_savings_target,
            commands::mark_savings_checked,
            commands::is_savings_target_due,
            commands::export_backup_json,
            commands::import_backup_json,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
