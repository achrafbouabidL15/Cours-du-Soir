use chrono::NaiveDate;
use rusqlite::{params, Connection, Transaction};
use serde::{Deserialize, Serialize};

use crate::domain::charges::generate_missing_charges_for_student_tx;
use crate::domain::dates::{format_iso, parse_iso};
use crate::domain::money::{allocate_fifo, ChargeRecord, ChargeState, PaymentRecord};
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PauseUnpaidChoice {
    KeepAsDebt,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PausePaidChoice {
    KeepCounted,
    ConvertToCredit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeaveDebtChoice {
    WaitForIt,
    WriteOff,
    Cancel,
}

pub fn load_student_charges(conn: &Connection, student_id: i64) -> AppResult<Vec<ChargeRecord>> {
    let mut stmt = conn.prepare(
        "SELECT id, student_id, period_start, period_end, amount_cents, state,
                state_changed_on, written_off_cents, cancelled_cents, state_note
         FROM charges
         WHERE student_id = ?1
         ORDER BY period_start ASC, id ASC",
    )?;
    let rows = stmt.query_map(params![student_id], |row| {
        let state_str: String = row.get(5)?;
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, i64>(4)?,
            state_str,
            row.get::<_, Option<String>>(6)?,
            row.get::<_, i64>(7)?,
            row.get::<_, i64>(8)?,
            row.get::<_, String>(9)?,
        ))
    })?;

    let mut out = Vec::new();
    for item in rows {
        let (
            id,
            sid,
            period_start,
            period_end,
            amount_cents,
            state_str,
            state_changed_on,
            written_off_cents,
            cancelled_cents,
            state_note,
        ) = item?;
        out.push(ChargeRecord {
            id,
            student_id: sid,
            period_start,
            period_end,
            amount_cents,
            state: ChargeState::from_db(&state_str)?,
            state_changed_on,
            written_off_cents,
            cancelled_cents,
            state_note,
        });
    }
    Ok(out)
}

pub fn load_student_payments(conn: &Connection, student_id: i64) -> AppResult<Vec<PaymentRecord>> {
    let mut stmt = conn.prepare(
        "SELECT id, student_id, amount_cents, paid_on, note, voided_on, void_reason, created_at
         FROM payments
         WHERE student_id = ?1
         ORDER BY paid_on ASC, id ASC",
    )?;
    let rows = stmt.query_map(params![student_id], |row| {
        Ok(PaymentRecord {
            id: row.get(0)?,
            student_id: row.get(1)?,
            amount_cents: row.get(2)?,
            paid_on: row.get(3)?,
            note: row.get(4)?,
            voided_on: row.get(5)?,
            void_reason: row.get(6)?,
            created_at: row.get(7)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn pause_student_tx(
    tx: &Transaction<'_>,
    student_id: i64,
    pause_date: NaiveDate,
    unpaid_choice: PauseUnpaidChoice,
    paid_choice: PausePaidChoice,
    note: &str,
) -> AppResult<()> {
    let (status, anchor_str, fee_cents): (String, String, i64) = tx
        .query_row(
            "SELECT status, billing_anchor, monthly_fee_cents FROM students WHERE id = ?1",
            params![student_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .map_err(|_| AppError::NotFound("student_not_found".into()))?;

    if status != "active" {
        return Err(AppError::InvalidState("student_not_active".into()));
    }

    let pause_iso = format_iso(pause_date);
    let charges = load_student_charges(tx, student_id)?;
    let payments = load_student_payments(tx, student_id)?;
    let anchor = parse_iso(&anchor_str)?;
    let alloc = allocate_fifo(&charges, &payments, anchor, fee_cents, false)?;

    for ch in &alloc.charges {
        if ch.state != ChargeState::Open {
            continue;
        }
        let start = parse_iso(&ch.period_start)?;
        let end = parse_iso(&ch.period_end)?;
        if pause_date >= start && pause_date <= end {
            if ch.paid_cents == 0 {
                if unpaid_choice == PauseUnpaidChoice::Cancel {
                    tx.execute(
                        "UPDATE charges
                         SET state = 'cancelled', state_changed_on = ?1, cancelled_cents = 0, state_note = ?2
                         WHERE id = ?3",
                        params![pause_iso, note.trim(), ch.id],
                    )?;
                }
            } else if ch.remaining_cents == 0 {
                if paid_choice == PausePaidChoice::ConvertToCredit {
                    tx.execute(
                        "UPDATE charges
                         SET state = 'cancelled', state_changed_on = ?1, cancelled_cents = 0, state_note = ?2
                         WHERE id = ?3",
                        params![pause_iso, note.trim(), ch.id],
                    )?;
                }
            } else if paid_choice == PausePaidChoice::ConvertToCredit {
                // Full cancel releases the already-paid portion as credit for return.
                tx.execute(
                    "UPDATE charges
                     SET state = 'cancelled', state_changed_on = ?1, cancelled_cents = 0, state_note = ?2
                     WHERE id = ?3",
                    params![pause_iso, note.trim(), ch.id],
                )?;
            } else if unpaid_choice == PauseUnpaidChoice::Cancel {
                // Keep paid portion counted, cancel only the remaining unpaid balance.
                tx.execute(
                    "UPDATE charges
                     SET state = 'cancelled', state_changed_on = ?1, cancelled_cents = ?2, state_note = ?3
                     WHERE id = ?4",
                    params![pause_iso, ch.remaining_cents, note.trim(), ch.id],
                )?;
            }
        }
    }

    tx.execute(
        "UPDATE students SET status = 'paused' WHERE id = ?1",
        params![student_id],
    )?;
    tx.execute(
        "INSERT INTO status_events (student_id, type, date, note) VALUES (?1, 'paused', ?2, ?3)",
        params![student_id, pause_iso, note.trim()],
    )?;
    Ok(())
}

pub fn resume_student_tx(
    tx: &Transaction<'_>,
    student_id: i64,
    resume_date: NaiveDate,
    today: NaiveDate,
    note: &str,
) -> AppResult<()> {
    let status: String = tx
        .query_row(
            "SELECT status FROM students WHERE id = ?1",
            params![student_id],
            |row| row.get(0),
        )
        .map_err(|_| AppError::NotFound("student_not_found".into()))?;

    if status != "paused" {
        return Err(AppError::InvalidState("student_not_paused".into()));
    }

    let resume_iso = format_iso(resume_date);
    tx.execute(
        "UPDATE students SET status = 'active', billing_anchor = ?1 WHERE id = ?2",
        params![resume_iso, student_id],
    )?;
    tx.execute(
        "INSERT INTO status_events (student_id, type, date, note) VALUES (?1, 'resumed', ?2, ?3)",
        params![student_id, resume_iso, note.trim()],
    )?;

    generate_missing_charges_for_student_tx(tx, student_id, today)?;
    Ok(())
}

pub fn leave_student_tx(
    tx: &Transaction<'_>,
    student_id: i64,
    left_date: NaiveDate,
    reason: &str,
    debt_choice: LeaveDebtChoice,
) -> AppResult<()> {
    let (status, anchor_str, fee_cents): (String, String, i64) = tx
        .query_row(
            "SELECT status, billing_anchor, monthly_fee_cents FROM students WHERE id = ?1",
            params![student_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .map_err(|_| AppError::NotFound("student_not_found".into()))?;

    if status == "left" {
        return Err(AppError::InvalidState("student_already_left".into()));
    }

    let left_iso = format_iso(left_date);
    let trimmed_reason = reason.trim();

    if debt_choice != LeaveDebtChoice::WaitForIt {
        let charges = load_student_charges(tx, student_id)?;
        let payments = load_student_payments(tx, student_id)?;
        let anchor = parse_iso(&anchor_str)?;
        let alloc = allocate_fifo(&charges, &payments, anchor, fee_cents, false)?;

        for ch in &alloc.charges {
            if ch.state != ChargeState::Open || ch.remaining_cents == 0 {
                continue;
            }
            match debt_choice {
                LeaveDebtChoice::WriteOff => {
                    tx.execute(
                        "UPDATE charges
                         SET state = 'written_off', state_changed_on = ?1, written_off_cents = ?2, state_note = ?3
                         WHERE id = ?4",
                        params![left_iso, ch.remaining_cents, trimmed_reason, ch.id],
                    )?;
                }
                LeaveDebtChoice::Cancel => {
                    let cancelled_part = if ch.paid_cents > 0 {
                        ch.remaining_cents
                    } else {
                        0
                    };
                    tx.execute(
                        "UPDATE charges
                         SET state = 'cancelled', state_changed_on = ?1, cancelled_cents = ?2, state_note = ?3
                         WHERE id = ?4",
                        params![left_iso, cancelled_part, trimmed_reason, ch.id],
                    )?;
                }
                LeaveDebtChoice::WaitForIt => {}
            }
        }
    }

    tx.execute(
        "UPDATE students SET status = 'left', left_on = ?1, leave_reason = ?2 WHERE id = ?3",
        params![left_iso, trimmed_reason, student_id],
    )?;
    tx.execute(
        "INSERT INTO status_events (student_id, type, date, note) VALUES (?1, 'left', ?2, ?3)",
        params![student_id, left_iso, trimmed_reason],
    )?;
    Ok(())
}

pub fn restore_student_tx(
    tx: &Transaction<'_>,
    student_id: i64,
    restore_date: NaiveDate,
    today: NaiveDate,
    note: &str,
) -> AppResult<()> {
    let status: String = tx
        .query_row(
            "SELECT status FROM students WHERE id = ?1",
            params![student_id],
            |row| row.get(0),
        )
        .map_err(|_| AppError::NotFound("student_not_found".into()))?;

    if status != "left" {
        return Err(AppError::InvalidState("student_not_left".into()));
    }

    let restore_iso = format_iso(restore_date);
    tx.execute(
        "UPDATE students
         SET status = 'active', left_on = NULL, leave_reason = NULL, billing_anchor = ?1
         WHERE id = ?2",
        params![restore_iso, student_id],
    )?;
    tx.execute(
        "INSERT INTO status_events (student_id, type, date, note) VALUES (?1, 'restored', ?2, ?3)",
        params![student_id, restore_iso, note.trim()],
    )?;

    generate_missing_charges_for_student_tx(tx, student_id, today)?;
    Ok(())
}

/// Pauses selected (or all active) students for a holiday and records `active_holiday_started_on`.
pub fn holiday_pause_tx(
    tx: &Transaction<'_>,
    pause_date: NaiveDate,
    unpaid_choice: PauseUnpaidChoice,
    paid_choice: PausePaidChoice,
    note: &str,
    student_ids: Option<&[i64]>,
) -> AppResult<usize> {
    let active_ids: Vec<i64> = {
        let mut stmt = tx.prepare("SELECT id FROM students WHERE status = 'active'")?;
        let rows = stmt.query_map([], |r| r.get::<_, i64>(0))?;
        rows.collect::<Result<Vec<_>, _>>()?
    };

    let mut count = 0usize;
    let label = if note.trim().is_empty() {
        "holiday"
    } else {
        note.trim()
    };
    for sid in active_ids {
        if let Some(selected) = student_ids {
            if !selected.contains(&sid) {
                continue;
            }
        }
        pause_student_tx(tx, sid, pause_date, unpaid_choice, paid_choice, label)?;
        count += 1;
    }

    if count > 0 {
        tx.execute(
            "INSERT INTO settings (key, value) VALUES ('active_holiday_started_on', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![format_iso(pause_date)],
        )?;
    }

    Ok(count)
}

/// Resumes only the chosen students after a holiday and clears `active_holiday_started_on`.
pub fn holiday_resume_tx(
    tx: &Transaction<'_>,
    resume_date: NaiveDate,
    today: NaiveDate,
    student_ids: &[i64],
    note: &str,
) -> AppResult<usize> {
    let mut count = 0usize;
    let label = if note.trim().is_empty() {
        "holiday_end"
    } else {
        note.trim()
    };
    for &sid in student_ids {
        resume_student_tx(tx, sid, resume_date, today, label)?;
        count += 1;
    }
    tx.execute(
        "INSERT INTO settings (key, value) VALUES ('active_holiday_started_on', '')
         ON CONFLICT(key) DO UPDATE SET value = ''",
        [],
    )?;
    Ok(count)
}
