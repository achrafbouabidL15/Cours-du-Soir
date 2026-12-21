use chrono::{Datelike, NaiveDate};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::domain::attendance::{find_14_day_absences, AbsenceAlert};
use crate::domain::charges::generate_missing_charges_tx;
use crate::domain::dates::{check_system_clock, format_iso, month_bounds, parse_iso, ClockCheck};
use crate::domain::settings::{get_raw, set_raw};
use crate::domain::status::{PaymentStatus, StudentLifecycle};
use crate::domain::students::{list_students, StudentFilter, StudentListItem};
use crate::error::AppResult;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardData {
    pub today: String,
    pub clock_check: ClockCheck,
    pub active_count: usize,
    pub overdue_count: usize,
    pub collected_this_month_cents: i64,
    pub total_debt_cents: i64,
    pub overdue_list: Vec<StudentListItem>,
    pub expiring_soon_list: Vec<StudentListItem>,
    pub absence_alerts: Vec<AbsenceAlert>,
}

pub fn collected_in_month_cents(conn: &Connection, year: i32, month: u32) -> AppResult<i64> {
    let (start, end) = month_bounds(year, month)?;
    let sum: i64 = conn.query_row(
        "SELECT COALESCE(SUM(amount_cents), 0)
         FROM payments
         WHERE voided_on IS NULL AND paid_on >= ?1 AND paid_on <= ?2",
        params![format_iso(start), format_iso(end)],
        |row| row.get(0),
    )?;
    Ok(sum)
}

/// Checks system date against `last_seen_date` before auto-generating missing charges.
pub fn sync_charges_if_clock_safe(conn: &mut Connection, today: NaiveDate) -> AppResult<ClockCheck> {
    let last_seen = get_raw(conn, "last_seen_date")?
        .as_deref()
        .and_then(|s| parse_iso(s).ok());
    let check = check_system_clock(last_seen, today);
    if check == ClockCheck::Ok {
        let tx = conn.transaction()?;
        generate_missing_charges_tx(&tx, today)?;
        set_raw(&tx, "last_seen_date", &format_iso(today))?;
        tx.commit()?;
    }
    Ok(check)
}

/// Called after the user explicitly confirms the computer's current date.
pub fn confirm_clock_and_sync(conn: &mut Connection, today: NaiveDate) -> AppResult<()> {
    let tx = conn.transaction()?;
    generate_missing_charges_tx(&tx, today)?;
    set_raw(&tx, "last_seen_date", &format_iso(today))?;
    tx.commit()?;
    Ok(())
}

pub fn get_dashboard(
    conn: &Connection,
    today: NaiveDate,
    clock_check: ClockCheck,
) -> AppResult<DashboardData> {
    let all = list_students(
        conn,
        &StudentFilter {
            include_left: Some(false),
            ..Default::default()
        },
        today,
    )?;

    let mut active_count = 0usize;
    let mut total_debt_cents = 0i64;
    let mut overdue_list = Vec::new();
    let mut expiring_soon_list = Vec::new();

    for item in all {
        if item.student.status == StudentLifecycle::Active {
            active_count += 1;
        }
        // Include open debt for active + paused students (exempt students already have due_cents == 0).
        total_debt_cents += item.summary.due_cents;

        match item.summary.payment_status {
            PaymentStatus::Overdue => overdue_list.push(item),
            PaymentStatus::ExpiringSoon => expiring_soon_list.push(item),
            _ => {}
        }
    }

    // Most overdue first, then highest remaining debt.
    overdue_list.sort_by(|a, b| {
        b.summary
            .overdue_days
            .cmp(&a.summary.overdue_days)
            .then(b.summary.due_cents.cmp(&a.summary.due_cents))
    });

    expiring_soon_list.sort_by(|a, b| {
        a.summary
            .days_until_expiry
            .unwrap_or(999)
            .cmp(&b.summary.days_until_expiry.unwrap_or(999))
    });

    let overdue_count = overdue_list.len();
    let collected_this_month_cents = collected_in_month_cents(conn, today.year(), today.month())?;
    let absence_alerts = find_14_day_absences(conn, today)?;

    Ok(DashboardData {
        today: format_iso(today),
        clock_check,
        active_count,
        overdue_count,
        collected_this_month_cents,
        total_debt_cents,
        overdue_list,
        expiring_soon_list,
        absence_alerts,
    })
}
