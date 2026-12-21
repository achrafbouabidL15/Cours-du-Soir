pub mod commands;
pub mod db;
pub mod domain;
pub mod error;

use std::sync::Mutex;

use tauri::Manager;

use crate::commands::AppState;
use crate::db::open_db;
use crate::domain::dashboard::sync_charges_if_clock_safe;
use crate::domain::dates::today_local;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default();

    // Must be registered first to intercept duplicate launches on desktop.
    #[cfg(desktop)]
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }));
    }

    builder
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let db_path = data_dir.join("dorous_layliya.db");
            let mut conn = open_db(&db_path)?;
            let clock_check = sync_charges_if_clock_safe(&mut conn, today_local())?;
            app.manage(AppState {
                db: Mutex::new(conn),
                clock_check: Mutex::new(clock_check),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_info,
            commands::cmd_get_settings,
            commands::cmd_set_language,
            commands::cmd_set_default_fees,
            commands::cmd_complete_onboarding,
            commands::cmd_list_groups,
            commands::cmd_confirm_clock,
            commands::cmd_get_dashboard,
            commands::cmd_list_students,
            commands::cmd_get_student_detail,
            commands::cmd_check_duplicates,
            commands::cmd_create_student,
            commands::cmd_update_student,
            commands::cmd_record_payment,
            commands::cmd_void_payment,
            commands::cmd_unvoid_payment,
            commands::cmd_open_whatsapp,
        ])
        .run(tauri::generate_context!())
        .expect("error while running dorous-layliya");
}
