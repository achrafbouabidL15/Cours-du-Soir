use chrono::NaiveDate;
use rusqlite::{params, Connection, Transaction};

use crate::domain::dates::{format_iso, parse_iso, period_bounds};
use crate::error::AppResult;

const MAX_PERIODS_PER_STUDENT: i32 = 240;

/// Generates all missing monthly charges up to `today` for every active non-exempt student.
/// Uses `UNIQUE(student_id, period_start)` with `INSERT OR IGNORE` so it is strictly idempotent.
/// Never alters amounts of existing past charges.
pub fn generate_missing_charges_tx(tx: &Transaction<'_>, today: NaiveDate) -> AppResult<usize> {
    let students: Vec<(i64, String, i64)> = {
        let mut stmt = tx.prepare(
            "SELECT id, billing_anchor, monthly_fee_cents
             FROM students
             WHERE status = 'active' AND is_exempt = 0",
        )?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
        rows.collect::<Result<Vec<_>, _>>()?
    };

    let mut total_inserted = 0usize;
    for (student_id, anchor_str, fee_cents) in students {
        let anchor = parse_iso(&anchor_str)?;
        total_inserted += generate_for_student_conn(tx, student_id, anchor, fee_cents, today)?;
    }

    Ok(total_inserted)
}

pub fn generate_missing_charges_for_student_tx(
    tx: &Transaction<'_>,
    student_id: i64,
    today: NaiveDate,
) -> AppResult<usize> {
    let row: Option<(String, i64, String, i64)> = {
        let mut stmt = tx.prepare(
            "SELECT billing_anchor, monthly_fee_cents, status, is_exempt
             FROM students WHERE id = ?1",
        )?;
        let mut rows = stmt.query_map(params![student_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?;
        match rows.next() {
            Some(item) => Some(item?),
            None => None,
        }
    };

    let Some((anchor_str, fee_cents, status, is_exempt)) = row else {
        return Ok(0);
    };
    if status != "active" || is_exempt != 0 {
        return Ok(0);
    }

    let anchor = parse_iso(&anchor_str)?;
    generate_for_student_conn(tx, student_id, anchor, fee_cents, today)
}

fn generate_for_student_conn(
    conn: &Connection,
    student_id: i64,
    anchor: NaiveDate,
    fee_cents: i64,
    today: NaiveDate,
) -> AppResult<usize> {
    if anchor > today || fee_cents < 0 {
        return Ok(0);
    }

    let mut inserted = 0usize;
    let mut k: i32 = 0;

    while k < MAX_PERIODS_PER_STUDENT {
        let (start, end) = period_bounds(anchor, k);
        if start > today {
            break;
        }
        let changed = conn.execute(
            "INSERT OR IGNORE INTO charges (student_id, period_start, period_end, amount_cents, state)
             VALUES (?1, ?2, ?3, ?4, 'open')",
            params![student_id, format_iso(start), format_iso(end), fee_cents],
        )?;
        inserted += changed;
        k += 1;
    }

    Ok(inserted)
}
