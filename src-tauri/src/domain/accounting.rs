use chrono::{Datelike, NaiveDate};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::domain::dates::{format_dmy, format_iso, month_bounds, parse_iso};
use crate::domain::lifecycle::{load_student_charges, load_student_payments};
use crate::domain::money::{allocate_fifo, format_cents_plain, ChargeState};
use crate::domain::students::load_all_student_rows;
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpenseDto {
    pub id: i64,
    pub date: String,
    pub amount_cents: i64,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonthlyBarPoint {
    pub year: i32,
    pub month: u32,
    pub collected_cents: i64,
    pub expenses_cents: i64,
    pub net_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonthlyAccounting {
    pub year: i32,
    pub month: u32,
    pub is_current_month: bool,
    pub due_cents: i64,
    pub due_paid_cents: i64,
    pub due_remaining_cents: i64,
    pub collected_cents: i64,
    pub losses_cents: i64,
    pub expenses_cents: i64,
    pub net_cents: i64,
    pub prev_collected_cents: i64,
    pub prev_net_cents: i64,
    pub collected_diff_cents: i64,
    pub net_diff_cents: i64,
    pub expenses: Vec<ExpenseDto>,
    pub last_12_months: Vec<MonthlyBarPoint>,
}

fn shift_month(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let total = year * 12 + (month as i32 - 1) + delta;
    (total.div_euclid(12), (total.rem_euclid(12) + 1) as u32)
}

fn month_collected_and_expenses(
    conn: &Connection,
    year: i32,
    month: u32,
) -> AppResult<(i64, i64)> {
    let (start, end) = month_bounds(year, month)?;
    let start_iso = format_iso(start);
    let end_iso = format_iso(end);

    let collected: i64 = conn.query_row(
        "SELECT COALESCE(SUM(amount_cents), 0)
         FROM payments
         WHERE voided_on IS NULL AND paid_on >= ?1 AND paid_on <= ?2",
        params![start_iso, end_iso],
        |r| r.get(0),
    )?;
    let expenses: i64 = conn.query_row(
        "SELECT COALESCE(SUM(amount_cents), 0)
         FROM expenses
         WHERE date >= ?1 AND date <= ?2",
        params![start_iso, end_iso],
        |r| r.get(0),
    )?;
    Ok((collected, expenses))
}

pub fn get_monthly_accounting(
    conn: &Connection,
    year: i32,
    month: u32,
    today: NaiveDate,
) -> AppResult<MonthlyAccounting> {
    let (start, end) = month_bounds(year, month)?;
    let start_iso = format_iso(start);
    let end_iso = format_iso(end);

    // Compute due, paid-of-due, and remaining-of-due accurately via FIFO per student.
    let students = load_all_student_rows(conn)?;
    let mut due_cents = 0i64;
    let mut due_paid_cents = 0i64;
    let mut due_remaining_cents = 0i64;

    for st in students {
        let charges = load_student_charges(conn, st.id)?;
        let payments = load_student_payments(conn, st.id)?;
        let anchor = parse_iso(&st.billing_anchor)?;
        let alloc = allocate_fifo(&charges, &payments, anchor, st.monthly_fee_cents, false)?;

        for ch in alloc.charges {
            if ch.period_start >= start_iso && ch.period_start <= end_iso {
                if ch.state == ChargeState::Cancelled && ch.cancelled_cents == 0 {
                    continue;
                }
                due_cents += ch.amount_cents;
                due_paid_cents += ch.paid_cents;
                if ch.state == ChargeState::Open {
                    due_remaining_cents += ch.remaining_cents;
                }
            }
        }
    }

    let (collected_cents, expenses_cents) = month_collected_and_expenses(conn, year, month)?;
    let losses_cents: i64 = conn.query_row(
        "SELECT COALESCE(SUM(written_off_cents), 0)
         FROM charges
         WHERE state = 'written_off' AND state_changed_on >= ?1 AND state_changed_on <= ?2",
        params![start_iso, end_iso],
        |r| r.get(0),
    )?;

    let net_cents = collected_cents - expenses_cents;

    let (prev_y, prev_m) = shift_month(year, month, -1);
    let (prev_collected_cents, prev_expenses_cents) =
        month_collected_and_expenses(conn, prev_y, prev_m)?;
    let prev_net_cents = prev_collected_cents - prev_expenses_cents;

    let expenses: Vec<ExpenseDto> = {
        let mut stmt = conn.prepare(
            "SELECT id, date, amount_cents, label
             FROM expenses
             WHERE date >= ?1 AND date <= ?2
             ORDER BY date DESC, id DESC",
        )?;
        let rows = stmt.query_map(params![start_iso, end_iso], |r| {
            Ok(ExpenseDto {
                id: r.get(0)?,
                date: r.get(1)?,
                amount_cents: r.get(2)?,
                label: r.get(3)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()?
    };

    let mut last_12_months = Vec::with_capacity(12);
    for offset in -11..=0 {
        let (by, bm) = shift_month(year, month, offset);
        let (c, e) = month_collected_and_expenses(conn, by, bm)?;
        last_12_months.push(MonthlyBarPoint {
            year: by,
            month: bm,
            collected_cents: c,
            expenses_cents: e,
            net_cents: c - e,
        });
    }

    Ok(MonthlyAccounting {
        year,
        month,
        is_current_month: year == today.year() && month == today.month(),
        due_cents,
        due_paid_cents,
        due_remaining_cents,
        collected_cents,
        losses_cents,
        expenses_cents,
        net_cents,
        prev_collected_cents,
        prev_net_cents,
        collected_diff_cents: collected_cents - prev_collected_cents,
        net_diff_cents: net_cents - prev_net_cents,
        expenses,
        last_12_months,
    })
}

pub fn add_expense(
    conn: &Connection,
    date: NaiveDate,
    amount_cents: i64,
    label: &str,
) -> AppResult<i64> {
    let trimmed = label.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("expense_label_required".into()));
    }
    if amount_cents <= 0 {
        return Err(AppError::Validation("invalid_amount".into()));
    }
    conn.execute(
        "INSERT INTO expenses (date, amount_cents, label) VALUES (?1, ?2, ?3)",
        params![format_iso(date), amount_cents, trimmed],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn delete_expense(conn: &Connection, expense_id: i64) -> AppResult<()> {
    conn.execute("DELETE FROM expenses WHERE id = ?1", params![expense_id])?;
    Ok(())
}

fn csv_escape(field: &str) -> String {
    if field.contains(',') || field.contains('"') || field.contains('\n') || field.contains('\r') {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

/// Builds a UTF-8 with BOM CSV report for the given month so Arabic renders properly in Excel.
pub fn build_month_csv(
    conn: &Connection,
    year: i32,
    month: u32,
    today: NaiveDate,
    lang: &str,
) -> AppResult<String> {
    let summary = get_monthly_accounting(conn, year, month, today)?;
    let (start, end) = month_bounds(year, month)?;
    let start_iso = format_iso(start);
    let end_iso = format_iso(end);

    let mut out = String::from("\u{FEFF}");
    let is_fr = lang == "fr";

    if is_fr {
        out.push_str(&format!("Mois,{month:02}/{year}\n"));
        out.push_str("Rubrique,Montant (DH)\n");
        out.push_str(&format!("Dû,{}\n", format_cents_plain(summary.due_cents)));
        out.push_str(&format!("Payé sur le dû,{}\n", format_cents_plain(summary.due_paid_cents)));
        out.push_str(&format!("Reste sur le dû,{}\n", format_cents_plain(summary.due_remaining_cents)));
        out.push_str(&format!("Encaissé,{}\n", format_cents_plain(summary.collected_cents)));
        out.push_str(&format!("Pertes,{}\n", format_cents_plain(summary.losses_cents)));
        out.push_str(&format!("Dépenses,{}\n", format_cents_plain(summary.expenses_cents)));
        out.push_str(&format!("Net,{}\n\n", format_cents_plain(summary.net_cents)));
        out.push_str("Paiements\nDate,Élève,Montant (DH),Note\n");
    } else {
        out.push_str(&format!("الشهر,{month:02}/{year}\n"));
        out.push_str("البند,المبلغ (درهم)\n");
        out.push_str(&format!("المستحق,{}\n", format_cents_plain(summary.due_cents)));
        out.push_str(&format!("المؤدى منه,{}\n", format_cents_plain(summary.due_paid_cents)));
        out.push_str(&format!("الباقي,{}\n", format_cents_plain(summary.due_remaining_cents)));
        out.push_str(&format!("المقبوض,{}\n", format_cents_plain(summary.collected_cents)));
        out.push_str(&format!("الخسائر,{}\n", format_cents_plain(summary.losses_cents)));
        out.push_str(&format!("المصاريف,{}\n", format_cents_plain(summary.expenses_cents)));
        out.push_str(&format!("الصافي,{}\n\n", format_cents_plain(summary.net_cents)));
        out.push_str("الأداءات\nالتاريخ,التلميذ,المبلغ (درهم),ملاحظة\n");
    }

    let payments: Vec<(String, String, i64, String)> = {
        let mut stmt = conn.prepare(
            "SELECT p.paid_on, s.first_name || ' ' || s.last_name, p.amount_cents, p.note
             FROM payments p
             JOIN students s ON s.id = p.student_id
             WHERE p.voided_on IS NULL AND p.paid_on >= ?1 AND p.paid_on <= ?2
             ORDER BY p.paid_on ASC, p.id ASC",
        )?;
        let rows = stmt.query_map(params![start_iso, end_iso], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?;
        rows.collect::<Result<Vec<_>, _>>()?
    };

    for (paid_on, name, amount_cents, note) in payments {
        let dmy = parse_iso(&paid_on).map(format_dmy).unwrap_or(paid_on);
        out.push_str(&format!(
            "{},{},{},{}\n",
            csv_escape(&dmy),
            csv_escape(&name),
            format_cents_plain(amount_cents),
            csv_escape(&note)
        ));
    }

    out.push('\n');
    if is_fr {
        out.push_str("Dépenses\nDate,Libellé,Montant (DH)\n");
    } else {
        out.push_str("المصاريف\nالتاريخ,البيان,المبلغ (درهم)\n");
    }
    for exp in summary.expenses {
        let dmy = parse_iso(&exp.date).map(format_dmy).unwrap_or(exp.date);
        out.push_str(&format!(
            "{},{},{}\n",
            csv_escape(&dmy),
            csv_escape(&exp.label),
            format_cents_plain(exp.amount_cents)
        ));
    }

    Ok(out)
}
