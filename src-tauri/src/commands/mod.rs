use std::path::PathBuf;
use std::sync::Mutex;

use rusqlite::Connection;
use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::domain::accounting::{
    add_expense, build_month_csv, delete_expense, get_monthly_accounting, MonthlyAccounting,
};
use crate::domain::attendance::{
    find_14_day_absences, get_attendance_sheet, set_attendance_mark, AbsenceAlert,
    AttendanceSheetRow,
};
use crate::domain::backup::{export_external_backup, restore_backup_owned};
use crate::domain::dashboard::{
    confirm_clock_and_sync, get_dashboard, sync_charges_if_clock_safe, DashboardData,
};
use crate::domain::dates::{format_dmy, format_iso, parse_iso, today_local, ClockCheck};
use crate::domain::lifecycle::{
    holiday_pause_tx, holiday_resume_tx, leave_student_tx, pause_student_tx, restore_student_tx,
    resume_student_tx, LeaveDebtChoice, PausePaidChoice, PauseUnpaidChoice,
};
use crate::domain::money::format_cents_plain;
use crate::domain::payments::{
    record_payment, unvoid_payment, void_payment, RecordPaymentInput, RecordPaymentResult,
};
use crate::domain::pin::{
    disable_pin, enable_pin, is_pin_enabled, unlock_and_reset_pin_with_recovery, verify_pin,
};
use crate::domain::settings::{
    archive_group, complete_onboarding, create_group, list_groups, load_settings, set_default_fees,
    set_language, update_group, update_settings, AppSettings, GroupDto, UpdateSettingsInput,
};
use crate::domain::students::{
    create_student, find_duplicates, get_student_detail, list_students, update_student,
    CreateStudentInput, DuplicateWarning, StudentDetail, StudentFilter, StudentInput,
    StudentListItem,
};
use crate::domain::whatsapp::{build_wa_url, render_template};
use crate::error::AppError;

pub struct AppState {
    pub db: Mutex<Connection>,
    pub clock_check: Mutex<ClockCheck>,
    pub db_path: PathBuf,
    pub backups_dir: PathBuf,
}

fn lock_db<'a>(
    state: &'a State<'_, AppState>,
) -> Result<std::sync::MutexGuard<'a, Connection>, String> {
    state.db.lock().map_err(|_| "db_lock_poisoned".to_string())
}

#[derive(Serialize)]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub platform: String,
}

#[tauri::command]
pub fn get_app_info() -> AppInfo {
    AppInfo {
        name: "dorous-layliya".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        platform: std::env::consts::OS.into(),
    }
}

#[tauri::command]
pub fn cmd_get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    let conn = lock_db(&state)?;
    load_settings(&conn).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_set_language(state: State<'_, AppState>, language: String) -> Result<AppSettings, String> {
    let conn = lock_db(&state)?;
    set_language(&conn, &language).map_err(String::from)?;
    load_settings(&conn).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_set_default_fees(
    state: State<'_, AppState>,
    primary_cents: i64,
    middle_cents: i64,
    high_cents: i64,
) -> Result<AppSettings, String> {
    let mut conn = lock_db(&state)?;
    set_default_fees(&mut conn, primary_cents, middle_cents, high_cents).map_err(String::from)?;
    load_settings(&conn).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_update_settings(
    state: State<'_, AppState>,
    input: UpdateSettingsInput,
) -> Result<AppSettings, String> {
    let mut conn = lock_db(&state)?;
    update_settings(&mut conn, &input).map_err(String::from)?;
    load_settings(&conn).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_complete_onboarding(state: State<'_, AppState>) -> Result<AppSettings, String> {
    let conn = lock_db(&state)?;
    complete_onboarding(&conn).map_err(String::from)?;
    load_settings(&conn).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_list_groups(state: State<'_, AppState>) -> Result<Vec<GroupDto>, String> {
    let conn = lock_db(&state)?;
    list_groups(&conn).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_create_group(
    state: State<'_, AppState>,
    name: String,
    days: String,
    time: String,
) -> Result<Vec<GroupDto>, String> {
    let conn = lock_db(&state)?;
    create_group(&conn, &name, &days, &time).map_err(String::from)?;
    list_groups(&conn).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_update_group(
    state: State<'_, AppState>,
    id: i64,
    name: String,
    days: String,
    time: String,
) -> Result<Vec<GroupDto>, String> {
    let conn = lock_db(&state)?;
    update_group(&conn, id, &name, &days, &time).map_err(String::from)?;
    list_groups(&conn).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_archive_group(state: State<'_, AppState>, id: i64) -> Result<Vec<GroupDto>, String> {
    let conn = lock_db(&state)?;
    archive_group(&conn, id).map_err(String::from)?;
    list_groups(&conn).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_confirm_clock(state: State<'_, AppState>) -> Result<DashboardData, String> {
    let today = today_local();
    let mut conn = lock_db(&state)?;
    confirm_clock_and_sync(&mut conn, today).map_err(String::from)?;
    if let Ok(mut ck) = state.clock_check.lock() {
        *ck = ClockCheck::Ok;
    }
    get_dashboard(&conn, today, ClockCheck::Ok).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_get_dashboard(state: State<'_, AppState>) -> Result<DashboardData, String> {
    let today = today_local();
    let mut conn = lock_db(&state)?;
    let check = sync_charges_if_clock_safe(&mut conn, today).map_err(String::from)?;
    if let Ok(mut ck) = state.clock_check.lock() {
        *ck = check.clone();
    }
    get_dashboard(&conn, today, check).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_list_students(
    state: State<'_, AppState>,
    filter: StudentFilter,
) -> Result<Vec<StudentListItem>, String> {
    let today = today_local();
    let conn = lock_db(&state)?;
    list_students(&conn, &filter, today).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_get_student_detail(
    state: State<'_, AppState>,
    student_id: i64,
) -> Result<StudentDetail, String> {
    let today = today_local();
    let conn = lock_db(&state)?;
    get_student_detail(&conn, student_id, today).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_check_duplicates(
    state: State<'_, AppState>,
    first_name: String,
    last_name: String,
    student_phone: String,
    guardian_phone: String,
    whatsapp: String,
    exclude_id: Option<i64>,
) -> Result<Vec<DuplicateWarning>, String> {
    let conn = lock_db(&state)?;
    find_duplicates(
        &conn,
        &first_name,
        &last_name,
        &student_phone,
        &guardian_phone,
        &whatsapp,
        exclude_id,
    )
    .map_err(Into::into)
}

#[tauri::command]
pub fn cmd_create_student(
    state: State<'_, AppState>,
    input: CreateStudentInput,
) -> Result<StudentDetail, String> {
    let today = today_local();
    let mut conn = lock_db(&state)?;
    let student_id = create_student(&mut conn, &input, today).map_err(String::from)?;
    get_student_detail(&conn, student_id, today).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_update_student(
    state: State<'_, AppState>,
    student_id: i64,
    data: StudentInput,
) -> Result<StudentDetail, String> {
    let today = today_local();
    let mut conn = lock_db(&state)?;
    update_student(&mut conn, student_id, &data, today).map_err(String::from)?;
    get_student_detail(&conn, student_id, today).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_record_payment(
    state: State<'_, AppState>,
    input: RecordPaymentInput,
) -> Result<RecordPaymentResult, String> {
    let today = today_local();
    let mut conn = lock_db(&state)?;
    record_payment(&mut conn, &input, today).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_void_payment(
    state: State<'_, AppState>,
    payment_id: i64,
    reason: String,
) -> Result<StudentDetail, String> {
    let today = today_local();
    let mut conn = lock_db(&state)?;
    void_payment(&mut conn, payment_id, today, &reason, today).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_unvoid_payment(
    state: State<'_, AppState>,
    payment_id: i64,
) -> Result<StudentDetail, String> {
    let today = today_local();
    let mut conn = lock_db(&state)?;
    unvoid_payment(&mut conn, payment_id, today).map_err(Into::into)
}

// ---------- Lifecycle (Pause, Resume, Holiday, Leave, Restore) ----------

#[tauri::command]
pub fn cmd_pause_student(
    state: State<'_, AppState>,
    student_id: i64,
    pause_date: String,
    unpaid_choice: PauseUnpaidChoice,
    paid_choice: PausePaidChoice,
    note: String,
) -> Result<StudentDetail, String> {
    let today = today_local();
    let date = parse_iso(&pause_date).map_err(String::from)?;
    let mut conn = lock_db(&state)?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    pause_student_tx(&tx, student_id, date, unpaid_choice, paid_choice, &note)
        .map_err(String::from)?;
    tx.commit().map_err(|e| e.to_string())?;
    get_student_detail(&conn, student_id, today).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_resume_student(
    state: State<'_, AppState>,
    student_id: i64,
    resume_date: String,
    note: String,
) -> Result<StudentDetail, String> {
    let today = today_local();
    let date = parse_iso(&resume_date).map_err(String::from)?;
    let mut conn = lock_db(&state)?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    resume_student_tx(&tx, student_id, date, today, &note).map_err(String::from)?;
    tx.commit().map_err(|e| e.to_string())?;
    get_student_detail(&conn, student_id, today).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_leave_student(
    state: State<'_, AppState>,
    student_id: i64,
    left_date: String,
    reason: String,
    debt_choice: LeaveDebtChoice,
) -> Result<StudentDetail, String> {
    let today = today_local();
    let date = parse_iso(&left_date).map_err(String::from)?;
    let mut conn = lock_db(&state)?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    leave_student_tx(&tx, student_id, date, &reason, debt_choice).map_err(String::from)?;
    tx.commit().map_err(|e| e.to_string())?;
    get_student_detail(&conn, student_id, today).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_restore_student(
    state: State<'_, AppState>,
    student_id: i64,
    restore_date: String,
    note: String,
) -> Result<StudentDetail, String> {
    let today = today_local();
    let date = parse_iso(&restore_date).map_err(String::from)?;
    let mut conn = lock_db(&state)?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    restore_student_tx(&tx, student_id, date, today, &note).map_err(String::from)?;
    tx.commit().map_err(|e| e.to_string())?;
    get_student_detail(&conn, student_id, today).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_holiday_pause(
    state: State<'_, AppState>,
    pause_date: String,
    unpaid_choice: PauseUnpaidChoice,
    paid_choice: PausePaidChoice,
    note: String,
    student_ids: Option<Vec<i64>>,
) -> Result<usize, String> {
    let date = parse_iso(&pause_date).map_err(String::from)?;
    let mut conn = lock_db(&state)?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let count = holiday_pause_tx(
        &tx,
        date,
        unpaid_choice,
        paid_choice,
        &note,
        student_ids.as_deref(),
    )
    .map_err(String::from)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(count)
}

#[tauri::command]
pub fn cmd_holiday_resume(
    state: State<'_, AppState>,
    resume_date: String,
    student_ids: Vec<i64>,
    note: String,
) -> Result<usize, String> {
    let today = today_local();
    let date = parse_iso(&resume_date).map_err(String::from)?;
    let mut conn = lock_db(&state)?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let count = holiday_resume_tx(&tx, date, today, &student_ids, &note).map_err(String::from)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(count)
}

// ---------- Attendance ----------

#[tauri::command]
pub fn cmd_get_attendance_sheet(
    state: State<'_, AppState>,
    group_id: Option<i64>,
    date: String,
) -> Result<Vec<AttendanceSheetRow>, String> {
    let today = today_local();
    let parsed_date = parse_iso(&date).map_err(String::from)?;
    let conn = lock_db(&state)?;
    get_attendance_sheet(&conn, group_id, parsed_date, today).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_set_attendance_mark(
    state: State<'_, AppState>,
    student_id: i64,
    date: String,
    present: bool,
) -> Result<(), String> {
    let parsed_date = parse_iso(&date).map_err(String::from)?;
    let conn = lock_db(&state)?;
    set_attendance_mark(&conn, student_id, parsed_date, present).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_get_absence_alerts(state: State<'_, AppState>) -> Result<Vec<AbsenceAlert>, String> {
    let today = today_local();
    let conn = lock_db(&state)?;
    find_14_day_absences(&conn, today).map_err(Into::into)
}

// ---------- Accounting & Expenses ----------

#[tauri::command]
pub fn cmd_get_monthly_accounting(
    state: State<'_, AppState>,
    year: i32,
    month: u32,
) -> Result<MonthlyAccounting, String> {
    let today = today_local();
    let conn = lock_db(&state)?;
    get_monthly_accounting(&conn, year, month, today).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_add_expense(
    state: State<'_, AppState>,
    date: String,
    amount_cents: i64,
    label: String,
) -> Result<i64, String> {
    let parsed_date = parse_iso(&date).map_err(String::from)?;
    let conn = lock_db(&state)?;
    add_expense(&conn, parsed_date, amount_cents, &label).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_delete_expense(state: State<'_, AppState>, expense_id: i64) -> Result<(), String> {
    let conn = lock_db(&state)?;
    delete_expense(&conn, expense_id).map_err(Into::into)
}

#[tauri::command]
pub async fn cmd_export_month_csv(
    app: AppHandle,
    state: State<'_, AppState>,
    year: i32,
    month: u32,
    lang: String,
) -> Result<Option<String>, String> {
    let default_name = format!("dorous-layliya-{year}-{month:02}.csv");
    let picked = app
        .dialog()
        .file()
        .set_file_name(&default_name)
        .add_filter("CSV", &["csv"])
        .blocking_save_file();

    let Some(file_path) = picked else {
        return Ok(None);
    };
    let path = file_path
        .as_path()
        .map(|p| p.to_path_buf())
        .ok_or_else(|| "invalid_path".to_string())?;

    let today = today_local();
    let csv = {
        let conn = lock_db(&state)?;
        build_month_csv(&conn, year, month, today, &lang).map_err(String::from)?
    };
    std::fs::write(&path, csv.as_bytes()).map_err(|e| e.to_string())?;
    Ok(Some(path.to_string_lossy().to_string()))
}

// ---------- Backup & Restore ----------

#[tauri::command]
pub async fn cmd_export_backup(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let today = today_local();
    let default_name = format!("dorous-layliya-backup-{}.db", format_iso(today));
    let picked = app
        .dialog()
        .file()
        .set_file_name(&default_name)
        .add_filter("SQLite Backup", &["db"])
        .blocking_save_file();

    let Some(file_path) = picked else {
        return Ok(None);
    };
    let path = file_path
        .as_path()
        .map(|p| p.to_path_buf())
        .ok_or_else(|| "invalid_path".to_string())?;

    let conn = lock_db(&state)?;
    export_external_backup(&conn, &path, today).map_err(String::from)?;
    Ok(Some(path.to_string_lossy().to_string()))
}

#[tauri::command]
pub async fn cmd_restore_backup(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let picked = app
        .dialog()
        .file()
        .add_filter("SQLite Backup", &["db"])
        .blocking_pick_file();

    let Some(file_path) = picked else {
        return Ok(None);
    };
    let path = file_path
        .as_path()
        .map(|p| p.to_path_buf())
        .ok_or_else(|| "invalid_path".to_string())?;

    let mut guard = lock_db(&state)?;
    let dummy = Connection::open_in_memory().map_err(|e| e.to_string())?;
    let current = std::mem::replace(&mut *guard, dummy);

    match restore_backup_owned(current, &state.db_path, &state.backups_dir, &path) {
        Ok((reopened, safety_path)) => {
            *guard = reopened;
            Ok(Some(safety_path.to_string_lossy().to_string()))
        }
        Err((old_conn, err)) => {
            *guard = old_conn;
            Err(err.to_string())
        }
    }
}

// ---------- PIN ----------

#[tauri::command]
pub fn cmd_is_pin_enabled(state: State<'_, AppState>) -> Result<bool, String> {
    let conn = lock_db(&state)?;
    is_pin_enabled(&conn).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_enable_pin(state: State<'_, AppState>, pin: String) -> Result<String, String> {
    let conn = lock_db(&state)?;
    enable_pin(&conn, &pin).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_verify_pin(state: State<'_, AppState>, pin: String) -> Result<bool, String> {
    let conn = lock_db(&state)?;
    verify_pin(&conn, &pin).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_disable_pin(state: State<'_, AppState>, current_pin: String) -> Result<(), String> {
    let conn = lock_db(&state)?;
    disable_pin(&conn, &current_pin).map_err(Into::into)
}

#[tauri::command]
pub fn cmd_recover_pin(state: State<'_, AppState>, recovery_code: String) -> Result<(), String> {
    let conn = lock_db(&state)?;
    unlock_and_reset_pin_with_recovery(&conn, &recovery_code).map_err(Into::into)
}

// ---------- WhatsApp ----------

#[tauri::command]
pub fn cmd_open_whatsapp(
    app: AppHandle,
    state: State<'_, AppState>,
    student_id: i64,
    kind: String,
    amount_cents: Option<i64>,
) -> Result<String, String> {
    let today = today_local();
    let url = {
        let conn = lock_db(&state)?;
        let settings = load_settings(&conn).map_err(String::from)?;
        let detail = get_student_detail(&conn, student_id, today).map_err(String::from)?;
        if detail.preferred_whatsapp.trim().is_empty() {
            return Err(AppError::Validation("phone_required".into()).into());
        }
        let full_name = format!("{} {}", detail.student.first_name, detail.student.last_name);
        let template = match (kind.as_str(), settings.language.as_str()) {
            ("receipt", "fr") => &settings.wa_receipt_fr,
            ("receipt", _) => &settings.wa_receipt_ar,
            (_, "fr") => &settings.wa_reminder_fr,
            _ => &settings.wa_reminder_ar,
        };
        let from_dmy = detail
            .summary
            .oldest_unpaid_start
            .as_deref()
            .and_then(|s| parse_iso(s).ok())
            .map(format_dmy)
            .unwrap_or_default();
        let to_dmy = detail
            .summary
            .oldest_unpaid_end
            .as_deref()
            .and_then(|s| parse_iso(s).ok())
            .map(format_dmy)
            .unwrap_or_default();
        let cents = amount_cents.unwrap_or(detail.summary.due_cents);
        let msg = render_template(
            template,
            &full_name,
            &from_dmy,
            &to_dmy,
            &format_cents_plain(cents),
        );
        build_wa_url(&detail.preferred_whatsapp, &msg)
            .ok_or_else(|| AppError::Validation("invalid_whatsapp_phone".into()).to_string())?
    };

    if !url.starts_with("https://wa.me/") {
        return Err("invalid_url".into());
    }

    app.opener()
        .open_url(&url, None::<&str>)
        .map_err(|e| e.to_string())?;
    Ok(url)
}
