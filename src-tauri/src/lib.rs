pub mod commands;
pub mod db;
pub mod domain;
pub mod error;

use std::sync::Mutex;

use tauri::Manager;

use crate::commands::AppState;
use crate::db::open_db;
use crate::domain::backup::run_daily_auto_backup;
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
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let db_path = data_dir.join("dorous_layliya.db");
            let backups_dir = data_dir.join("backups");
            let mut conn = open_db(&db_path)?;
            let today = today_local();

            // Automatic daily snapshot via VACUUM INTO (retains last 30).
            let _ = run_daily_auto_backup(&conn, &backups_dir, today);

            let clock_check = sync_charges_if_clock_safe(&mut conn, today)?;
            app.manage(AppState {
                db: Mutex::new(conn),
                clock_check: Mutex::new(clock_check),
                db_path,
                backups_dir,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_info,
            commands::cmd_get_settings,
            commands::cmd_set_language,
            commands::cmd_set_default_fees,
            commands::cmd_update_settings,
            commands::cmd_complete_onboarding,
            commands::cmd_list_groups,
            commands::cmd_create_group,
            commands::cmd_update_group,
            commands::cmd_archive_group,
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
            commands::cmd_pause_student,
            commands::cmd_resume_student,
            commands::cmd_leave_student,
            commands::cmd_restore_student,
            commands::cmd_holiday_pause,
            commands::cmd_holiday_resume,
            commands::cmd_get_attendance_sheet,
            commands::cmd_set_attendance_mark,
            commands::cmd_get_absence_alerts,
            commands::cmd_get_monthly_accounting,
            commands::cmd_add_expense,
            commands::cmd_delete_expense,
            commands::cmd_export_month_csv,
            commands::cmd_export_backup,
            commands::cmd_restore_backup,
            commands::cmd_is_pin_enabled,
            commands::cmd_enable_pin,
            commands::cmd_verify_pin,
            commands::cmd_disable_pin,
            commands::cmd_recover_pin,
            commands::cmd_open_whatsapp,
        ])
        .run(tauri::generate_context!())
        .expect("error while running dorous-layliya");
}
