use chrono::{Days, NaiveDate};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::domain::dates::{format_iso, parse_iso};
use crate::domain::lifecycle::{load_student_charges, load_student_payments};
use crate::domain::money::allocate_fifo;
use crate::domain::settings::load_settings;
use crate::domain::status::{compute_status, PaymentStatus, StudentLifecycle};
use crate::domain::students::load_all_student_rows;
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttendanceSheetRow {
    pub student_id: i64,
    pub full_name: String,
    pub grade: String,
    pub payment_status: PaymentStatus,
    pub due_cents: i64,
    pub present: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AbsenceAlert {
    pub student_id: i64,
    pub full_name: String,
    pub grade: String,
    pub group_name: Option<String>,
    pub absent_sessions: usize,
    pub last_session_date: String,
}

/// Returns active students matching `group_id` (`None` returns students with no group assigned)
/// paired with their attendance mark for `date` and current payment status.
pub fn get_attendance_sheet(
    conn: &Connection,
    group_id: Option<i64>,
    date: NaiveDate,
    today: NaiveDate,
) -> AppResult<Vec<AttendanceSheetRow>> {
    let settings = load_settings(conn)?;
    let date_iso = format_iso(date);
    let all = load_all_student_rows(conn)?;

    let mut rows = Vec::new();
    for st in all {
        if st.status != StudentLifecycle::Active || st.group_id != group_id {
            continue;
        }
        let present: Option<bool> = {
            let mut stmt = conn.prepare(
                "SELECT present FROM attendance WHERE student_id = ?1 AND date = ?2",
            )?;
            let mut q = stmt.query_map(params![st.id, date_iso], |r| r.get::<_, i64>(0))?;
            match q.next() {
                Some(v) => Some(v? != 0),
                None => None,
            }
        };

        let charges = load_student_charges(conn, st.id)?;
        let payments = load_student_payments(conn, st.id)?;
        let anchor = parse_iso(&st.billing_anchor)?;
        let alloc = allocate_fifo(&charges, &payments, anchor, st.monthly_fee_cents, !st.is_exempt)?;
        let summary = compute_status(
            st.status,
            st.is_exempt,
            st.monthly_fee_cents,
            &alloc,
            today,
            settings.grace_days,
            settings.warn_days,
        )?;

        rows.push(AttendanceSheetRow {
            student_id: st.id,
            full_name: format!("{} {}", st.first_name, st.last_name),
            grade: st.grade,
            payment_status: summary.payment_status,
            due_cents: summary.due_cents,
            present,
        });
    }

    Ok(rows)
}

pub fn set_attendance_mark(
    conn: &Connection,
    student_id: i64,
    date: NaiveDate,
    present: bool,
) -> AppResult<()> {
    let exists: i64 = conn.query_row(
        "SELECT COUNT(*) FROM students WHERE id = ?1",
        params![student_id],
        |r| r.get(0),
    )?;
    if exists == 0 {
        return Err(AppError::NotFound("student_not_found".into()));
    }
    conn.execute(
        "INSERT INTO attendance (student_id, date, present)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(student_id, date) DO UPDATE SET present = excluded.present",
        params![student_id, format_iso(date), if present { 1 } else { 0 }],
    )?;
    Ok(())
}

/// Detects active students who were absent from ALL recorded sessions during the last 14 days.
/// Requires at least 1 recorded session in the window. Never pauses anyone automatically.
pub fn find_14_day_absences(conn: &Connection, today: NaiveDate) -> AppResult<Vec<AbsenceAlert>> {
    let start = today.checked_sub_days(Days::new(13)).unwrap_or(today);
    let start_iso = format_iso(start);
    let end_iso = format_iso(today);

    let all = load_all_student_rows(conn)?;
    let mut alerts = Vec::new();

    for st in all {
        if st.status != StudentLifecycle::Active {
            continue;
        }
        let records: Vec<(String, i64)> = {
            let mut stmt = conn.prepare(
                "SELECT date, present FROM attendance
                 WHERE student_id = ?1 AND date >= ?2 AND date <= ?3
                 ORDER BY date DESC",
            )?;
            let q = stmt.query_map(params![st.id, start_iso, end_iso], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
            })?;
            q.collect::<Result<Vec<_>, _>>()?
        };

        if !records.is_empty() && records.iter().all(|(_, present)| *present == 0) {
            alerts.push(AbsenceAlert {
                student_id: st.id,
                full_name: format!("{} {}", st.first_name, st.last_name),
                grade: st.grade,
                group_name: st.group_name,
                absent_sessions: records.len(),
                last_session_date: records[0].0.clone(),
            });
        }
    }

    Ok(alerts)
}
