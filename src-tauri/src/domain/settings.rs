use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::domain::backup::external_backup_reminder_days;
use crate::domain::dates::today_local;
use crate::domain::pin::is_pin_enabled;
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub language: String,
    pub fee_primary_cents: i64,
    pub fee_middle_cents: i64,
    pub fee_high_cents: i64,
    pub grace_days: i64,
    pub warn_days: i64,
    pub wa_reminder_ar: String,
    pub wa_reminder_fr: String,
    pub wa_receipt_ar: String,
    pub wa_receipt_fr: String,
    pub onboarding_completed: bool,
    pub last_seen_date: Option<String>,
    pub pin_enabled: bool,
    pub last_external_backup_on: Option<String>,
    pub backup_reminder_days: Option<i64>,
    pub active_holiday_started_on: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateSettingsInput {
    pub language: String,
    pub fee_primary_cents: i64,
    pub fee_middle_cents: i64,
    pub fee_high_cents: i64,
    pub grace_days: i64,
    pub warn_days: i64,
    pub wa_reminder_ar: String,
    pub wa_reminder_fr: String,
    pub wa_receipt_ar: String,
    pub wa_receipt_fr: String,
}

pub fn get_raw(conn: &Connection, key: &str) -> AppResult<Option<String>> {
    let mut stmt = conn.prepare("SELECT value FROM settings WHERE key = ?1")?;
    let mut rows = stmt.query_map(params![key], |row| row.get::<_, String>(0))?;
    match rows.next() {
        Some(v) => Ok(Some(v?)),
        None => Ok(None),
    }
}

pub fn set_raw(conn: &Connection, key: &str, value: &str) -> AppResult<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

pub fn load_settings(conn: &Connection) -> AppResult<AppSettings> {
    let get_i64 = |key: &str, default: i64| -> AppResult<i64> {
        Ok(get_raw(conn, key)?
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(default))
    };
    let get_str = |key: &str, default: &str| -> AppResult<String> {
        Ok(get_raw(conn, key)?.unwrap_or_else(|| default.to_string()))
    };

    let last_ext = get_raw(conn, "last_external_backup_on")?.filter(|v| !v.is_empty());
    let holiday = get_raw(conn, "active_holiday_started_on")?.filter(|v| !v.is_empty());
    let pin_enabled = is_pin_enabled(conn)?;
    let backup_reminder_days = external_backup_reminder_days(conn, today_local())?;

    Ok(AppSettings {
        language: get_str("language", "ar")?,
        fee_primary_cents: get_i64("fee_primary_cents", 15000)?,
        fee_middle_cents: get_i64("fee_middle_cents", 20000)?,
        fee_high_cents: get_i64("fee_high_cents", 25000)?,
        grace_days: get_i64("grace_days", 0)?,
        warn_days: get_i64("warn_days", 3)?,
        wa_reminder_ar: get_str(
            "wa_reminder_ar",
            "السلام عليكم، نذكركم بأن واجب {الاسم} عن الفترة من {من} إلى {إلى} هو {المبلغ} درهم. شكراً.",
        )?,
        wa_reminder_fr: get_str(
            "wa_reminder_fr",
            "Bonjour, rappel : la mensualité de {nom} pour la période du {du} au {au} est de {montant} DH. Merci.",
        )?,
        wa_receipt_ar: get_str(
            "wa_receipt_ar",
            "السلام عليكم، توصلنا بمبلغ {المبلغ} درهم عن واجب {الاسم}. شكراً لثقتكم.",
        )?,
        wa_receipt_fr: get_str(
            "wa_receipt_fr",
            "Bonjour, nous avons bien reçu {montant} DH pour {nom}. Merci.",
        )?,
        onboarding_completed: get_str("onboarding_completed", "0")? == "1",
        last_seen_date: get_raw(conn, "last_seen_date")?,
        pin_enabled,
        last_external_backup_on: last_ext,
        backup_reminder_days,
        active_holiday_started_on: holiday,
    })
}

pub fn set_language(conn: &Connection, language: &str) -> AppResult<()> {
    if language != "ar" && language != "fr" {
        return Err(AppError::Validation("invalid_language".into()));
    }
    set_raw(conn, "language", language)
}

pub fn set_default_fees(
    conn: &mut Connection,
    primary_cents: i64,
    middle_cents: i64,
    high_cents: i64,
) -> AppResult<()> {
    if primary_cents < 0 || middle_cents < 0 || high_cents < 0 {
        return Err(AppError::Validation("negative_amount".into()));
    }
    let tx = conn.transaction()?;
    set_raw(&tx, "fee_primary_cents", &primary_cents.to_string())?;
    set_raw(&tx, "fee_middle_cents", &middle_cents.to_string())?;
    set_raw(&tx, "fee_high_cents", &high_cents.to_string())?;
    tx.commit()?;
    Ok(())
}

pub fn update_settings(conn: &mut Connection, input: &UpdateSettingsInput) -> AppResult<()> {
    if input.language != "ar" && input.language != "fr" {
        return Err(AppError::Validation("invalid_language".into()));
    }
    if input.fee_primary_cents < 0
        || input.fee_middle_cents < 0
        || input.fee_high_cents < 0
        || input.grace_days < 0
        || input.warn_days < 0
    {
        return Err(AppError::Validation("negative_amount".into()));
    }
    let tx = conn.transaction()?;
    set_raw(&tx, "language", &input.language)?;
    set_raw(&tx, "fee_primary_cents", &input.fee_primary_cents.to_string())?;
    set_raw(&tx, "fee_middle_cents", &input.fee_middle_cents.to_string())?;
    set_raw(&tx, "fee_high_cents", &input.fee_high_cents.to_string())?;
    set_raw(&tx, "grace_days", &input.grace_days.to_string())?;
    set_raw(&tx, "warn_days", &input.warn_days.to_string())?;
    set_raw(&tx, "wa_reminder_ar", input.wa_reminder_ar.trim())?;
    set_raw(&tx, "wa_reminder_fr", input.wa_reminder_fr.trim())?;
    set_raw(&tx, "wa_receipt_ar", input.wa_receipt_ar.trim())?;
    set_raw(&tx, "wa_receipt_fr", input.wa_receipt_fr.trim())?;
    tx.commit()?;
    Ok(())
}

pub fn complete_onboarding(conn: &Connection) -> AppResult<()> {
    set_raw(conn, "onboarding_completed", "1")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupDto {
    pub id: i64,
    pub name: String,
    pub days: String,
    pub time: String,
    pub is_active: bool,
}

pub fn list_groups(conn: &Connection) -> AppResult<Vec<GroupDto>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, days, time, is_active FROM groups WHERE is_active = 1 ORDER BY name ASC",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(GroupDto {
            id: row.get(0)?,
            name: row.get(1)?,
            days: row.get(2)?,
            time: row.get(3)?,
            is_active: row.get::<_, i64>(4)? != 0,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn create_group(conn: &Connection, name: &str, days: &str, time: &str) -> AppResult<i64> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("group_name_required".into()));
    }
    conn.execute(
        "INSERT INTO groups (name, days, time, is_active) VALUES (?1, ?2, ?3, 1)",
        params![trimmed, days.trim(), time.trim()],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn update_group(
    conn: &Connection,
    id: i64,
    name: &str,
    days: &str,
    time: &str,
) -> AppResult<()> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("group_name_required".into()));
    }
    conn.execute(
        "UPDATE groups SET name = ?1, days = ?2, time = ?3 WHERE id = ?4",
        params![trimmed, days.trim(), time.trim(), id],
    )?;
    Ok(())
}

/// Archives a group without deleting referenced rows.
pub fn archive_group(conn: &Connection, id: i64) -> AppResult<()> {
    conn.execute("UPDATE groups SET is_active = 0 WHERE id = ?1", params![id])?;
    Ok(())
}
