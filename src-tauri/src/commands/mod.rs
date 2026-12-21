use std::sync::Mutex;

use rusqlite::Connection;
use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use crate::domain::dashboard::{
    confirm_clock_and_sync, get_dashboard, sync_charges_if_clock_safe, DashboardData,
};
use crate::domain::dates::{format_dmy, parse_iso, today_local, ClockCheck};
use crate::domain::money::format_cents_plain;
use crate::domain::payments::{
    record_payment, unvoid_payment, void_payment, RecordPaymentInput, RecordPaymentResult,
};
use crate::domain::settings::{
    complete_onboarding, list_groups, load_settings, set_default_fees, set_language, AppSettings,
    GroupDto,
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
}

fn lock_db<'a>(state: &'a State<'_, AppState>) -> Result<std::sync::MutexGuard<'a, Connection>, String> {
    state
        .db
        .lock()
        .map_err(|_| "db_lock_poisoned".to_string())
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
    // Re-check clock & generate missing charges when day rolls over while app stays open.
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

#[tauri::command]
pub fn cmd_open_whatsapp(
    app: AppHandle,
    state: State<'_, AppState>,
    student_id: i64,
    kind: String,
    amount_cents: Option<i64>,
) -> Result<String, String> {
    let today = today_local();
    let (url, _) = {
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
        let msg = render_template(template, &full_name, &from_dmy, &to_dmy, &format_cents_plain(cents));
        let url = build_wa_url(&detail.preferred_whatsapp, &msg)
            .ok_or_else(|| AppError::Validation("invalid_whatsapp_phone".into()).to_string())?;
        (url, msg)
    };

    if !url.starts_with("https://wa.me/") {
        return Err("invalid_url".into());
    }

    app.opener()
        .open_url(&url, None::<&str>)
        .map_err(|e| e.to_string())?;
    Ok(url)
}
