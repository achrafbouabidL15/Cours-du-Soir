use chrono::{Datelike, Local, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

pub const CLOCK_JUMP_THRESHOLD_DAYS: i64 = 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ClockCheck {
    Ok,
    Rollback {
        last_seen: String,
        today: String,
    },
    LargeJump {
        last_seen: String,
        today: String,
        days_jumped: i64,
    },
}

pub fn today_local() -> NaiveDate {
    Local::now().date_naive()
}

pub fn parse_iso(s: &str) -> AppResult<NaiveDate> {
    let trimmed = s.trim();
    NaiveDate::parse_from_str(trimmed, "%Y-%m-%d")
        .map_err(|_| AppError::Validation(format!("invalid_date:{trimmed}")))
}

pub fn format_iso(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

pub fn format_dmy(d: NaiveDate) -> String {
    d.format("%d/%m/%Y").to_string()
}

pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Computes `anchor + months`, clamping the day to the last day of the target month.
/// Always compute from the original billing anchor (never iteratively from the previous period).
pub fn add_months_clamped(anchor: NaiveDate, months: i32) -> NaiveDate {
    let total_months = anchor.year() * 12 + (anchor.month() as i32 - 1) + months;
    let target_year = total_months.div_euclid(12);
    let target_month = (total_months.rem_euclid(12) + 1) as u32;
    let target_day = anchor.day().min(days_in_month(target_year, target_month));
    NaiveDate::from_ymd_opt(target_year, target_month, target_day)
        .expect("clamped calendar date is always valid")
}

/// Returns `(period_start, period_end)` for period index `k` (0-based) from `anchor`.
pub fn period_bounds(anchor: NaiveDate, k: i32) -> (NaiveDate, NaiveDate) {
    let start = add_months_clamped(anchor, k);
    let next_start = add_months_clamped(anchor, k + 1);
    let end = next_start.pred_opt().unwrap_or(start);
    (start, end)
}

pub fn check_system_clock(last_seen: Option<NaiveDate>, today: NaiveDate) -> ClockCheck {
    let Some(prev) = last_seen else {
        return ClockCheck::Ok;
    };
    let diff = today.signed_duration_since(prev).num_days();
    if diff < 0 {
        ClockCheck::Rollback {
            last_seen: format_iso(prev),
            today: format_iso(today),
        }
    } else if diff > CLOCK_JUMP_THRESHOLD_DAYS {
        ClockCheck::LargeJump {
            last_seen: format_iso(prev),
            today: format_iso(today),
            days_jumped: diff,
        }
    } else {
        ClockCheck::Ok
    }
}

pub fn month_bounds(year: i32, month: u32) -> AppResult<(NaiveDate, NaiveDate)> {
    if !(1..=12).contains(&month) {
        return Err(AppError::Validation(format!("invalid_month:{month}")));
    }
    let start = NaiveDate::from_ymd_opt(year, month, 1)
        .ok_or_else(|| AppError::Validation("invalid_month_start".into()))?;
    let end = NaiveDate::from_ymd_opt(year, month, days_in_month(year, month))
        .ok_or_else(|| AppError::Validation("invalid_month_end".into()))?;
    Ok((start, end))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_jan_31_non_leap_year() {
        let anchor = NaiveDate::from_ymd_opt(2026, 1, 31).unwrap();
        assert_eq!(period_bounds(anchor, 0), (d(2026, 1, 31), d(2026, 2, 27)));
        assert_eq!(period_bounds(anchor, 1), (d(2026, 2, 28), d(2026, 3, 30)));
        assert_eq!(period_bounds(anchor, 2), (d(2026, 3, 31), d(2026, 4, 29)));
        assert_eq!(period_bounds(anchor, 3), (d(2026, 4, 30), d(2026, 5, 30)));
    }

    #[test]
    fn anchor_jan_31_leap_year() {
        let anchor = NaiveDate::from_ymd_opt(2024, 1, 31).unwrap();
        assert_eq!(period_bounds(anchor, 0), (d(2024, 1, 31), d(2024, 2, 28)));
        assert_eq!(period_bounds(anchor, 1), (d(2024, 2, 29), d(2024, 3, 30)));
        assert_eq!(period_bounds(anchor, 2), (d(2024, 3, 31), d(2024, 4, 29)));
    }

    #[test]
    fn mid_month_period_bounds() {
        let anchor = d(2026, 10, 15);
        assert_eq!(period_bounds(anchor, 0), (d(2026, 10, 15), d(2026, 11, 14)));
        assert_eq!(period_bounds(anchor, 1), (d(2026, 11, 15), d(2026, 12, 14)));
        assert_eq!(period_bounds(anchor, 2), (d(2026, 12, 15), d(2027, 1, 14)));
    }

    #[test]
    fn clock_check_detects_rollback_and_large_jump() {
        assert_eq!(check_system_clock(None, d(2026, 12, 21)), ClockCheck::Ok);
        assert_eq!(
            check_system_clock(Some(d(2026, 12, 20)), d(2026, 12, 21)),
            ClockCheck::Ok
        );
        assert_eq!(
            check_system_clock(Some(d(2026, 10, 22)), d(2026, 12, 21)),
            ClockCheck::Ok
        );
        assert!(matches!(
            check_system_clock(Some(d(2026, 12, 25)), d(2026, 12, 21)),
            ClockCheck::Rollback { .. }
        ));
        assert_eq!(
            check_system_clock(Some(d(2026, 10, 1)), d(2026, 12, 21)),
            ClockCheck::LargeJump {
                last_seen: "2026-10-01".into(),
                today: "2026-12-21".into(),
                days_jumped: 81,
            }
        );
    }

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }
}
