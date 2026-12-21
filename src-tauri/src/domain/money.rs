use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::domain::dates::{parse_iso, period_bounds};
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChargeState {
    Open,
    Cancelled,
    WrittenOff,
}

impl ChargeState {
    pub fn as_str(self) -> &'static str {
        match self {
            ChargeState::Open => "open",
            ChargeState::Cancelled => "cancelled",
            ChargeState::WrittenOff => "written_off",
        }
    }

    pub fn from_db(s: &str) -> AppResult<Self> {
        match s {
            "open" => Ok(ChargeState::Open),
            "cancelled" => Ok(ChargeState::Cancelled),
            "written_off" => Ok(ChargeState::WrittenOff),
            _ => Err(AppError::InvalidState(format!("unknown_charge_state:{s}"))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChargeRecord {
    pub id: i64,
    pub student_id: i64,
    pub period_start: String,
    pub period_end: String,
    pub amount_cents: i64,
    pub state: ChargeState,
    pub state_changed_on: Option<String>,
    pub written_off_cents: i64,
    pub cancelled_cents: i64,
    pub state_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentRecord {
    pub id: i64,
    pub student_id: i64,
    pub amount_cents: i64,
    pub paid_on: String,
    pub note: String,
    pub voided_on: Option<String>,
    pub void_reason: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllocatedCharge {
    pub id: i64,
    pub period_start: String,
    pub period_end: String,
    pub amount_cents: i64,
    pub paid_cents: i64,
    pub remaining_cents: i64,
    pub written_off_cents: i64,
    pub cancelled_cents: i64,
    pub last_paid_on: Option<String>,
    pub state: ChargeState,
    pub state_changed_on: Option<String>,
    pub state_note: String,
}

#[derive(Debug, Clone)]
pub struct AllocationResult {
    pub charges: Vec<AllocatedCharge>,
    pub credit_cents: i64,
    pub total_paid_cents: i64,
    pub due_cents: i64,
    pub paid_until: Option<NaiveDate>,
}

/// Parses a dirham string (e.g. "200", "150.5", "150,50") into integer centimes without floats.
pub fn parse_mad_to_cents(input: &str) -> AppResult<i64> {
    let cleaned = input.trim().replace(' ', "").replace(',', ".");
    if cleaned.is_empty() {
        return Err(AppError::Validation("empty_amount".into()));
    }
    if cleaned.starts_with('-') {
        return Err(AppError::Validation("negative_amount".into()));
    }
    let mut parts = cleaned.split('.');
    let int_part = parts.next().unwrap_or("");
    let frac_part = parts.next();
    if parts.next().is_some() {
        return Err(AppError::Validation("invalid_amount".into()));
    }
    if int_part.is_empty() && frac_part.unwrap_or("").is_empty() {
        return Err(AppError::Validation("invalid_amount".into()));
    }
    if !int_part.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError::Validation("invalid_amount".into()));
    }
    let dirhams: i64 = if int_part.is_empty() {
        0
    } else {
        int_part
            .parse::<i64>()
            .map_err(|_| AppError::Validation("amount_overflow".into()))?
    };
    let centimes: i64 = match frac_part {
        None | Some("") => 0,
        Some(f) => {
            if f.len() > 2 || !f.chars().all(|c| c.is_ascii_digit()) {
                return Err(AppError::Validation("invalid_amount_decimals".into()));
            }
            if f.len() == 1 {
                f.parse::<i64>().unwrap_or(0) * 10
            } else {
                f.parse::<i64>().unwrap_or(0)
            }
        }
    };
    dirhams
        .checked_mul(100)
        .and_then(|v| v.checked_add(centimes))
        .ok_or_else(|| AppError::Validation("amount_overflow".into()))
}

/// Formats centimes into plain numeric string (e.g. 20000 -> "200", 15050 -> "150.50").
pub fn format_cents_plain(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let abs = cents.unsigned_abs();
    let dirhams = abs / 100;
    let rem = abs % 100;
    if rem == 0 {
        format!("{sign}{dirhams}")
    } else {
        format!("{sign}{dirhams}.{rem:02}")
    }
}

/// Allocates non-voided payments to charges strictly FIFO (oldest period first).
///
/// Rules:
/// - Voided payments are ignored.
/// - `cancelled` charges with `cancelled_cents == 0` owe 0 (full cancel releases paid funds as credit).
/// - `cancelled` charges with `cancelled_cents > 0` keep the already-paid portion locked (unpaid waived on leave).
/// - `written_off` charges owe `amount_cents - written_off_cents` so previously paid funds stay anchored.
/// - Leftover funds stay as `credit_cents` and project `paid_until` forward for active non-exempt students.
pub fn allocate_fifo(
    charges: &[ChargeRecord],
    payments: &[PaymentRecord],
    billing_anchor: NaiveDate,
    monthly_fee_cents: i64,
    project_future: bool,
) -> AppResult<AllocationResult> {
    let mut sorted_charges: Vec<&ChargeRecord> = charges.iter().collect();
    sorted_charges.sort_by(|a, b| a.period_start.cmp(&b.period_start).then(a.id.cmp(&b.id)));

    let mut active_payments: Vec<&PaymentRecord> = payments
        .iter()
        .filter(|p| p.voided_on.is_none() && p.amount_cents > 0)
        .collect();
    active_payments.sort_by(|a, b| a.paid_on.cmp(&b.paid_on).then(a.id.cmp(&b.id)));

    let total_paid_cents: i64 = active_payments.iter().map(|p| p.amount_cents).sum();
    let mut pay_idx: usize = 0;
    let mut pay_rem: i64 = active_payments.first().map(|p| p.amount_cents).unwrap_or(0);

    let mut allocated: Vec<AllocatedCharge> = Vec::with_capacity(sorted_charges.len());
    let mut due_cents: i64 = 0;

    for ch in &sorted_charges {
        let effective_owed = match ch.state {
            ChargeState::Open => ch.amount_cents.max(0),
            ChargeState::WrittenOff => (ch.amount_cents - ch.written_off_cents.max(0)).max(0),
            ChargeState::Cancelled => {
                if ch.cancelled_cents > 0 {
                    (ch.amount_cents - ch.cancelled_cents).max(0)
                } else {
                    0
                }
            }
        };

        let mut needed = effective_owed;
        let mut paid_for_charge: i64 = 0;
        let mut last_paid_on: Option<String> = None;

        while needed > 0 && pay_idx < active_payments.len() {
            let take = needed.min(pay_rem);
            if take > 0 {
                paid_for_charge += take;
                needed -= take;
                pay_rem -= take;
                last_paid_on = Some(active_payments[pay_idx].paid_on.clone());
            }
            if pay_rem == 0 {
                pay_idx += 1;
                pay_rem = active_payments
                    .get(pay_idx)
                    .map(|p| p.amount_cents)
                    .unwrap_or(0);
            }
        }

        let remaining_cents = (effective_owed - paid_for_charge).max(0);
        if ch.state == ChargeState::Open {
            due_cents += remaining_cents;
        }

        allocated.push(AllocatedCharge {
            id: ch.id,
            period_start: ch.period_start.clone(),
            period_end: ch.period_end.clone(),
            amount_cents: ch.amount_cents,
            paid_cents: paid_for_charge,
            remaining_cents,
            written_off_cents: ch.written_off_cents,
            cancelled_cents: ch.cancelled_cents,
            last_paid_on,
            state: ch.state,
            state_changed_on: ch.state_changed_on.clone(),
            state_note: ch.state_note.clone(),
        });
    }

    let mut credit_cents: i64 = 0;
    if pay_idx < active_payments.len() {
        credit_cents += pay_rem;
        for p in active_payments.iter().skip(pay_idx + 1) {
            credit_cents += p.amount_cents;
        }
    }

    let paid_until = compute_paid_until(
        &allocated,
        credit_cents,
        billing_anchor,
        monthly_fee_cents,
        project_future,
    )?;

    Ok(AllocationResult {
        charges: allocated,
        credit_cents,
        total_paid_cents,
        due_cents,
        paid_until,
    })
}

fn compute_paid_until(
    allocated: &[AllocatedCharge],
    credit_cents: i64,
    billing_anchor: NaiveDate,
    monthly_fee_cents: i64,
    project_future: bool,
) -> AppResult<Option<NaiveDate>> {
    let mut last_paid_end: Option<NaiveDate> = None;
    let mut has_unpaid_open = false;

    for ch in allocated {
        if ch.state == ChargeState::Cancelled && ch.cancelled_cents == 0 {
            continue;
        }
        if ch.state == ChargeState::Open && ch.remaining_cents > 0 {
            has_unpaid_open = true;
            break;
        }
        let end = parse_iso(&ch.period_end)?;
        if last_paid_end.map(|prev| end > prev).unwrap_or(true) {
            last_paid_end = Some(end);
        }
    }

    if has_unpaid_open || !project_future || monthly_fee_cents <= 0 || credit_cents < monthly_fee_cents {
        return Ok(last_paid_end);
    }

    let mut proj_credit = credit_cents;
    let mut projected_end = last_paid_end;
    let mut k: i32 = 0;

    if let Some(base_end) = last_paid_end {
        while k < 1200 && period_bounds(billing_anchor, k).0 <= base_end {
            k += 1;
        }
    }

    while proj_credit >= monthly_fee_cents && k < 1200 {
        let (_p_start, p_end) = period_bounds(billing_anchor, k);
        proj_credit -= monthly_fee_cents;
        projected_end = Some(p_end);
        k += 1;
    }

    Ok(projected_end)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ch(id: i64, start: &str, end: &str, amount: i64, state: ChargeState) -> ChargeRecord {
        ChargeRecord {
            id,
            student_id: 1,
            period_start: start.into(),
            period_end: end.into(),
            amount_cents: amount,
            state,
            state_changed_on: None,
            written_off_cents: 0,
            cancelled_cents: 0,
            state_note: String::new(),
        }
    }

    fn pay(id: i64, paid_on: &str, amount: i64) -> PaymentRecord {
        PaymentRecord {
            id,
            student_id: 1,
            amount_cents: amount,
            paid_on: paid_on.into(),
            note: String::new(),
            voided_on: None,
            void_reason: None,
            created_at: paid_on.into(),
        }
    }

    #[test]
    fn parse_mad_handles_decimals_and_rejects_bad_input() {
        assert_eq!(parse_mad_to_cents("200").unwrap(), 20000);
        assert_eq!(parse_mad_to_cents("150.5").unwrap(), 15050);
        assert_eq!(parse_mad_to_cents("150,50").unwrap(), 15050);
        assert_eq!(parse_mad_to_cents("0").unwrap(), 0);
        assert!(parse_mad_to_cents("-5").is_err());
        assert!(parse_mad_to_cents("12.345").is_err());
        assert!(parse_mad_to_cents("abc").is_err());
    }

    #[test]
    fn partial_payment_leaves_remaining_debt() {
        let charges = vec![ch(1, "2026-10-01", "2026-10-31", 20000, ChargeState::Open)];
        let payments = vec![pay(1, "2026-10-02", 10000)];
        let res = allocate_fifo(&charges, &payments, parse_iso("2026-10-01").unwrap(), 20000, true).unwrap();
        assert_eq!(res.charges[0].paid_cents, 10000);
        assert_eq!(res.charges[0].remaining_cents, 10000);
        assert_eq!(res.due_cents, 10000);
        assert_eq!(res.credit_cents, 0);
        assert_eq!(res.paid_until, None);
    }

    #[test]
    fn prepay_three_months_projects_paid_until() {
        let charges = vec![ch(1, "2026-10-01", "2026-10-31", 20000, ChargeState::Open)];
        let payments = vec![pay(1, "2026-10-01", 60000)];
        let res = allocate_fifo(&charges, &payments, parse_iso("2026-10-01").unwrap(), 20000, true).unwrap();
        assert_eq!(res.due_cents, 0);
        assert_eq!(res.credit_cents, 40000);
        assert_eq!(res.paid_until, Some(parse_iso("2026-12-31").unwrap()));
    }

    #[test]
    fn cancelled_paid_charge_releases_credit_and_voided_payment_reopens_debt() {
        let charges = vec![ch(1, "2026-10-01", "2026-10-31", 20000, ChargeState::Cancelled)];
        let mut p = pay(1, "2026-10-01", 20000);
        let res = allocate_fifo(&charges, &[p.clone()], parse_iso("2026-10-01").unwrap(), 20000, false).unwrap();
        assert_eq!(res.credit_cents, 20000);
        assert_eq!(res.due_cents, 0);

        p.voided_on = Some("2026-10-03".into());
        p.void_reason = Some("mistake".into());
        let open_ch = vec![ch(1, "2026-10-01", "2026-10-31", 20000, ChargeState::Open)];
        let res2 = allocate_fifo(&open_ch, &[p], parse_iso("2026-10-01").unwrap(), 20000, true).unwrap();
        assert_eq!(res2.due_cents, 20000);
        assert_eq!(res2.credit_cents, 0);
    }

    #[test]
    fn partial_write_off_keeps_paid_portion_anchored() {
        let mut c = ch(1, "2026-10-01", "2026-10-31", 20000, ChargeState::WrittenOff);
        c.written_off_cents = 10000;
        let payments = vec![pay(1, "2026-10-02", 10000)];
        let res = allocate_fifo(&[c], &payments, parse_iso("2026-10-01").unwrap(), 20000, true).unwrap();
        assert_eq!(res.charges[0].paid_cents, 10000);
        assert_eq!(res.charges[0].remaining_cents, 0);
        assert_eq!(res.credit_cents, 0);
        assert_eq!(res.due_cents, 0);
    }
}
