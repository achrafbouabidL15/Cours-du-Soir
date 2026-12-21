use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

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
            "Bonjour, rappel : la mensualité de {الاسم} pour la période du {من} au {إلى} est de {المبلغ} DH. Merci.",
        )?,
        wa_receipt_ar: get_str(
            "wa_receipt_ar",
            "السلام عليكم، توصلنا بمبلغ {المبلغ} درهم عن واجب {الاسم}. شكراً لثقتكم.",
        )?,
        wa_receipt_fr: get_str(
            "wa_receipt_fr",
            "Bonjour, nous avons bien reçu {المبلغ} DH pour {الاسم}. Merci.",
        )?,
        onboarding_completed: get_str("onboarding_completed", "0")? == "1",
        last_seen_date: get_raw(conn, "last_seen_date")?,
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
