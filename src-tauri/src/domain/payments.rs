use chrono::NaiveDate;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::domain::dates::{format_iso, parse_iso};
use crate::domain::students::{get_student_detail, StudentDetail};
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordPaymentInput {
    pub student_id: i64,
    pub amount_cents: i64,
    pub paid_on: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordPaymentResult {
    pub payment_id: i64,
    pub detail: StudentDetail,
}

pub fn record_payment(
    conn: &mut Connection,
    input: &RecordPaymentInput,
    today: NaiveDate,
) -> AppResult<RecordPaymentResult> {
    if input.amount_cents <= 0 {
        return Err(AppError::Validation("invalid_amount".into()));
    }
    let paid_iso = format_iso(parse_iso(&input.paid_on)?);
    let created_at = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();

    let tx = conn.transaction()?;
    let exists: i64 = tx.query_row(
        "SELECT COUNT(*) FROM students WHERE id = ?1",
        params![input.student_id],
        |row| row.get(0),
    )?;
    if exists == 0 {
        return Err(AppError::NotFound("student_not_found".into()));
    }

    tx.execute(
        "INSERT INTO payments (student_id, amount_cents, paid_on, note, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            input.student_id,
            input.amount_cents,
            paid_iso,
            input.note.trim(),
            created_at
        ],
    )?;
    let payment_id = tx.last_insert_rowid();
    tx.commit()?;

    let detail = get_student_detail(conn, input.student_id, today)?;
    Ok(RecordPaymentResult { payment_id, detail })
}

/// Never deletes a payment: marks it voided with date and reason.
pub fn void_payment(
    conn: &mut Connection,
    payment_id: i64,
    voided_on: NaiveDate,
    reason: &str,
    today: NaiveDate,
) -> AppResult<StudentDetail> {
    let trimmed = reason.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("void_reason_required".into()));
    }
    let void_iso = format_iso(voided_on);

    let tx = conn.transaction()?;
    let (student_id, already_voided): (i64, Option<String>) = tx
        .query_row(
            "SELECT student_id, voided_on FROM payments WHERE id = ?1",
            params![payment_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|_| AppError::NotFound("payment_not_found".into()))?;

    if already_voided.is_some() {
        return Err(AppError::InvalidState("payment_already_voided".into()));
    }

    tx.execute(
        "UPDATE payments SET voided_on = ?1, void_reason = ?2 WHERE id = ?3",
        params![void_iso, trimmed, payment_id],
    )?;
    tx.commit()?;

    get_student_detail(conn, student_id, today)
}

/// Restores a voided payment (used by the immediate Undo toast action).
pub fn unvoid_payment(
    conn: &mut Connection,
    payment_id: i64,
    today: NaiveDate,
) -> AppResult<StudentDetail> {
    let tx = conn.transaction()?;
    let student_id: i64 = tx
        .query_row(
            "SELECT student_id FROM payments WHERE id = ?1",
            params![payment_id],
            |row| row.get(0),
        )
        .map_err(|_| AppError::NotFound("payment_not_found".into()))?;

    tx.execute(
        "UPDATE payments SET voided_on = NULL, void_reason = NULL WHERE id = ?1",
        params![payment_id],
    )?;
    tx.commit()?;

    get_student_detail(conn, student_id, today)
}
