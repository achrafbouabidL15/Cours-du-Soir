use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::domain::dates::parse_iso;
use crate::domain::money::{AllocationResult, ChargeState};
use crate::error::AppResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StudentLifecycle {
    Active,
    Paused,
    Left,
}

impl StudentLifecycle {
    pub fn as_str(self) -> &'static str {
        match self {
            StudentLifecycle::Active => "active",
            StudentLifecycle::Paused => "paused",
            StudentLifecycle::Left => "left",
        }
    }

    pub fn from_db(s: &str) -> crate::error::AppResult<Self> {
        match s {
            "active" => Ok(StudentLifecycle::Active),
            "paused" => Ok(StudentLifecycle::Paused),
            "left" => Ok(StudentLifecycle::Left),
            _ => Err(crate::error::AppError::InvalidState(format!(
                "unknown_student_status:{s}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaymentStatus {
    Overdue,
    ExpiringSoon,
    Paid,
    Paused,
    Exempt,
    Left,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusSummary {
    pub payment_status: PaymentStatus,
    pub due_cents: i64,
    pub credit_cents: i64,
    pub total_paid_cents: i64,
    pub overdue_months: usize,
    pub overdue_days: i64,
    pub oldest_unpaid_start: Option<String>,
    pub oldest_unpaid_end: Option<String>,
    pub paid_until: Option<String>,
    pub days_until_expiry: Option<i64>,
}

pub fn compute_status(
    lifecycle: StudentLifecycle,
    is_exempt: bool,
    monthly_fee_cents: i64,
    alloc: &AllocationResult,
    today: NaiveDate,
    grace_days: i64,
    warn_days: i64,
) -> AppResult<StatusSummary> {
    let mut due_unpaid: Vec<(NaiveDate, NaiveDate, i64)> = Vec::new();
    for ch in &alloc.charges {
        if ch.state == ChargeState::Open && ch.remaining_cents > 0 {
            let start = parse_iso(&ch.period_start)?;
            let end = parse_iso(&ch.period_end)?;
            if start <= today {
                due_unpaid.push((start, end, ch.remaining_cents));
            }
        }
    }

    let oldest = due_unpaid.first().cloned();
    let overdue_months = due_unpaid.len();
    let overdue_days = oldest
        .map(|(start, _, _)| today.signed_duration_since(start).num_days().max(0))
        .unwrap_or(0);

    let paid_until_str = alloc.paid_until.map(|d| d.format("%Y-%m-%d").to_string());
    let days_until_expiry = alloc
        .paid_until
        .map(|d| d.signed_duration_since(today).num_days());

    if lifecycle == StudentLifecycle::Left {
        return Ok(StatusSummary {
            payment_status: PaymentStatus::Left,
            due_cents: alloc.due_cents,
            credit_cents: alloc.credit_cents,
            total_paid_cents: alloc.total_paid_cents,
            overdue_months,
            overdue_days,
            oldest_unpaid_start: oldest.map(|(s, _, _)| s.format("%Y-%m-%d").to_string()),
            oldest_unpaid_end: oldest.map(|(_, e, _)| e.format("%Y-%m-%d").to_string()),
            paid_until: paid_until_str,
            days_until_expiry,
        });
    }

    if lifecycle == StudentLifecycle::Paused {
        return Ok(StatusSummary {
            payment_status: PaymentStatus::Paused,
            due_cents: alloc.due_cents,
            credit_cents: alloc.credit_cents,
            total_paid_cents: alloc.total_paid_cents,
            overdue_months,
            overdue_days,
            oldest_unpaid_start: oldest.map(|(s, _, _)| s.format("%Y-%m-%d").to_string()),
            oldest_unpaid_end: oldest.map(|(_, e, _)| e.format("%Y-%m-%d").to_string()),
            paid_until: paid_until_str,
            days_until_expiry,
        });
    }

    // Exempt students never appear red.
    if is_exempt {
        return Ok(StatusSummary {
            payment_status: PaymentStatus::Exempt,
            due_cents: 0,
            credit_cents: alloc.credit_cents,
            total_paid_cents: alloc.total_paid_cents,
            overdue_months: 0,
            overdue_days: 0,
            oldest_unpaid_start: None,
            oldest_unpaid_end: None,
            paid_until: None,
            days_until_expiry: None,
        });
    }

    let safe_grace = grace_days.max(0);
    let safe_warn = warn_days.max(0);

    let payment_status = if !due_unpaid.is_empty() {
        // With grace_days = 0, unpaid due period is immediately overdue on period_start.
        // With grace_days = N > 0, days 0..N-1 show expiring_soon, day >= N shows overdue.
        if overdue_days >= safe_grace {
            PaymentStatus::Overdue
        } else {
            PaymentStatus::ExpiringSoon
        }
    } else if let Some(days_left) = days_until_expiry {
        let credit_covers_next = monthly_fee_cents > 0 && alloc.credit_cents >= monthly_fee_cents;
        if days_left >= 0 && days_left <= safe_warn && !credit_covers_next {
            PaymentStatus::ExpiringSoon
        } else {
            PaymentStatus::Paid
        }
    } else {
        PaymentStatus::Paid
    };

    Ok(StatusSummary {
        payment_status,
        due_cents: alloc.due_cents,
        credit_cents: alloc.credit_cents,
        total_paid_cents: alloc.total_paid_cents,
        overdue_months,
        overdue_days,
        oldest_unpaid_start: oldest.map(|(s, _, _)| s.format("%Y-%m-%d").to_string()),
        oldest_unpaid_end: oldest.map(|(_, e, _)| e.format("%Y-%m-%d").to_string()),
        paid_until: paid_until_str,
        days_until_expiry,
    })
}
