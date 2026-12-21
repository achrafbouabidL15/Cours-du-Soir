use chrono::NaiveDate;
use rusqlite::params;

use dorous_layliya_lib::db::open_in_memory;
use dorous_layliya_lib::domain::charges::generate_missing_charges_tx;
use dorous_layliya_lib::domain::dashboard::{
    collected_in_month_cents, confirm_clock_and_sync, get_dashboard, sync_charges_if_clock_safe,
};
use dorous_layliya_lib::domain::dates::ClockCheck;
use dorous_layliya_lib::domain::lifecycle::{
    leave_student_tx, pause_student_tx, restore_student_tx, resume_student_tx, LeaveDebtChoice,
    PausePaidChoice, PauseUnpaidChoice,
};
use dorous_layliya_lib::domain::payments::{record_payment, void_payment, RecordPaymentInput};
use dorous_layliya_lib::domain::status::PaymentStatus;
use dorous_layliya_lib::domain::students::{
    create_student, get_student_detail, list_students, update_student, CreateStudentInput,
    StudentFilter, StudentInput,
};

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn sample_student(joined: &str, fee_cents: i64) -> StudentInput {
    StudentInput {
        first_name: "أحمد".into(),
        last_name: "بنعلي".into(),
        grade: "m1".into(),
        group_id: None,
        student_phone: "0612345678".into(),
        guardian_name: "حسن بنعلي".into(),
        guardian_phone: "".into(),
        whatsapp: "".into(),
        monthly_fee_cents: fee_cents,
        is_exempt: false,
        joined_on: joined.into(),
        billing_anchor: joined.into(),
        notes: String::new(),
    }
}

#[test]
fn acceptance_1_anchor_jan_31_periods() {
    let mut conn = open_in_memory().unwrap();
    let sid = create_student(
        &mut conn,
        &CreateStudentInput {
            data: sample_student("2026-01-31", 20000),
            initial_payment_amount_cents: None,
            initial_payment_date: None,
            initial_payment_note: None,
        },
        d(2026, 4, 1),
    )
    .unwrap();

    let detail = get_student_detail(&conn, sid, d(2026, 4, 1)).unwrap();
    let starts: Vec<&str> = detail
        .charges
        .iter()
        .map(|c| c.period_start.as_str())
        .collect();
    assert_eq!(starts, vec!["2026-01-31", "2026-02-28", "2026-03-31"]);
}

#[test]
fn acceptance_2_partial_payment_red_with_remaining_100() {
    let mut conn = open_in_memory().unwrap();
    let sid = create_student(
        &mut conn,
        &CreateStudentInput {
            data: sample_student("2026-10-01", 20000),
            initial_payment_amount_cents: None,
            initial_payment_date: None,
            initial_payment_note: None,
        },
        d(2026, 10, 5),
    )
    .unwrap();

    record_payment(
        &mut conn,
        &RecordPaymentInput {
            student_id: sid,
            amount_cents: 10000,
            paid_on: "2026-10-02".into(),
            note: "partial".into(),
        },
        d(2026, 10, 5),
    )
    .unwrap();

    let detail = get_student_detail(&conn, sid, d(2026, 10, 5)).unwrap();
    assert_eq!(detail.summary.payment_status, PaymentStatus::Overdue);
    assert_eq!(detail.summary.due_cents, 10000);
    assert_eq!(detail.charges[0].paid_cents, 10000);
    assert_eq!(detail.charges[0].remaining_cents, 10000);
}

#[test]
fn acceptance_3_prepay_600_green_three_months() {
    let mut conn = open_in_memory().unwrap();
    let sid = create_student(
        &mut conn,
        &CreateStudentInput {
            data: sample_student("2026-10-01", 20000),
            initial_payment_amount_cents: None,
            initial_payment_date: None,
            initial_payment_note: None,
        },
        d(2026, 10, 1),
    )
    .unwrap();

    record_payment(
        &mut conn,
        &RecordPaymentInput {
            student_id: sid,
            amount_cents: 60000,
            paid_on: "2026-10-01".into(),
            note: "3 months".into(),
        },
        d(2026, 10, 1),
    )
    .unwrap();

    let detail = get_student_detail(&conn, sid, d(2026, 10, 1)).unwrap();
    assert_eq!(detail.summary.payment_status, PaymentStatus::Paid);
    assert_eq!(detail.summary.due_cents, 0);
    assert_eq!(detail.summary.credit_cents, 40000);
    assert_eq!(detail.summary.paid_until.as_deref(), Some("2026-12-31"));
}

#[test]
fn acceptance_4_app_unopened_two_months_no_duplicates() {
    let mut conn = open_in_memory().unwrap();
    let sid = create_student(
        &mut conn,
        &CreateStudentInput {
            data: sample_student("2026-10-01", 20000),
            initial_payment_amount_cents: None,
            initial_payment_date: None,
            initial_payment_note: None,
        },
        d(2026, 10, 1),
    )
    .unwrap();

    // Run charge generation twice on 2026-12-15 (after >2 months gap)
    {
        let tx = conn.transaction().unwrap();
        let added = generate_missing_charges_tx(&tx, d(2026, 12, 15)).unwrap();
        tx.commit().unwrap();
        assert_eq!(added, 2);
    }
    {
        let tx = conn.transaction().unwrap();
        let added_again = generate_missing_charges_tx(&tx, d(2026, 12, 15)).unwrap();
        tx.commit().unwrap();
        assert_eq!(added_again, 0);
    }

    let detail = get_student_detail(&conn, sid, d(2026, 12, 15)).unwrap();
    assert_eq!(detail.charges.len(), 3);
    assert_eq!(detail.summary.due_cents, 60000);
    assert_eq!(detail.summary.overdue_months, 3);
}

#[test]
fn acceptance_5_pause_and_resume_no_gap_charges_keeps_old_debt() {
    let mut conn = open_in_memory().unwrap();
    let sid = create_student(
        &mut conn,
        &CreateStudentInput {
            data: sample_student("2026-10-01", 20000),
            initial_payment_amount_cents: None,
            initial_payment_date: None,
            initial_payment_note: None,
        },
        d(2026, 10, 20),
    )
    .unwrap();

    {
        let tx = conn.transaction().unwrap();
        pause_student_tx(
            &tx,
            sid,
            d(2026, 10, 20),
            PauseUnpaidChoice::KeepAsDebt,
            PausePaidChoice::KeepCounted,
            "travel",
        )
        .unwrap();
        tx.commit().unwrap();
    }

    // While paused in November, no charges may be created.
    {
        let tx = conn.transaction().unwrap();
        let added = generate_missing_charges_tx(&tx, d(2026, 11, 20)).unwrap();
        tx.commit().unwrap();
        assert_eq!(added, 0);
    }

    let paused_detail = get_student_detail(&conn, sid, d(2026, 11, 20)).unwrap();
    assert_eq!(paused_detail.summary.payment_status, PaymentStatus::Paused);
    assert_eq!(paused_detail.summary.due_cents, 20000);

    // Resume on 2026-12-05
    {
        let tx = conn.transaction().unwrap();
        resume_student_tx(&tx, sid, d(2026, 12, 5), d(2026, 12, 5), "returned").unwrap();
        tx.commit().unwrap();
    }

    let resumed = get_student_detail(&conn, sid, d(2026, 12, 5)).unwrap();
    let starts: Vec<&str> = resumed
        .charges
        .iter()
        .map(|c| c.period_start.as_str())
        .collect();
    assert_eq!(starts, vec!["2026-10-01", "2026-12-05"]);
    assert_eq!(resumed.summary.due_cents, 40000);
    assert_eq!(resumed.summary.payment_status, PaymentStatus::Overdue);
}

#[test]
fn acceptance_6_pause_after_payment_credit_covers_first_month_back() {
    let mut conn = open_in_memory().unwrap();
    let sid = create_student(
        &mut conn,
        &CreateStudentInput {
            data: sample_student("2026-10-01", 20000),
            initial_payment_amount_cents: None,
            initial_payment_date: None,
            initial_payment_note: None,
        },
        d(2026, 10, 15),
    )
    .unwrap();

    record_payment(
        &mut conn,
        &RecordPaymentInput {
            student_id: sid,
            amount_cents: 20000,
            paid_on: "2026-10-01".into(),
            note: String::new(),
        },
        d(2026, 10, 15),
    )
    .unwrap();

    {
        let tx = conn.transaction().unwrap();
        pause_student_tx(
            &tx,
            sid,
            d(2026, 10, 20),
            PauseUnpaidChoice::Cancel,
            PausePaidChoice::ConvertToCredit,
            "pause with credit",
        )
        .unwrap();
        tx.commit().unwrap();
    }

    {
        let tx = conn.transaction().unwrap();
        resume_student_tx(&tx, sid, d(2026, 12, 5), d(2026, 12, 5), "back").unwrap();
        tx.commit().unwrap();
    }

    let resumed = get_student_detail(&conn, sid, d(2026, 12, 5)).unwrap();
    assert_eq!(resumed.summary.payment_status, PaymentStatus::Paid);
    assert_eq!(resumed.summary.due_cents, 0);
    assert_eq!(resumed.summary.paid_until.as_deref(), Some("2027-01-04"));
}

#[test]
fn acceptance_7_leave_write_off_records_loss_and_preserves_history() {
    let mut conn = open_in_memory().unwrap();
    let sid = create_student(
        &mut conn,
        &CreateStudentInput {
            data: sample_student("2026-10-01", 20000),
            initial_payment_amount_cents: None,
            initial_payment_date: None,
            initial_payment_note: None,
        },
        d(2026, 11, 10),
    )
    .unwrap();

    record_payment(
        &mut conn,
        &RecordPaymentInput {
            student_id: sid,
            amount_cents: 20000,
            paid_on: "2026-10-01".into(),
            note: String::new(),
        },
        d(2026, 11, 10),
    )
    .unwrap();

    // Still owes November (20000)
    {
        let tx = conn.transaction().unwrap();
        leave_student_tx(&tx, sid, d(2026, 11, 10), "moved", LeaveDebtChoice::WriteOff).unwrap();
        tx.commit().unwrap();
    }

    let loss_nov: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(written_off_cents), 0)
             FROM charges
             WHERE state = 'written_off' AND state_changed_on BETWEEN ?1 AND ?2",
            params!["2026-11-01", "2026-11-30"],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(loss_nov, 20000);

    let detail = get_student_detail(&conn, sid, d(2026, 11, 10)).unwrap();
    assert_eq!(detail.summary.payment_status, PaymentStatus::Left);
    assert_eq!(detail.summary.total_paid_cents, 20000);
    assert_eq!(detail.charges.len(), 2);

    // Can restore with history preserved
    {
        let tx = conn.transaction().unwrap();
        restore_student_tx(&tx, sid, d(2027, 1, 5), d(2027, 1, 5), "came back").unwrap();
        tx.commit().unwrap();
    }
    let restored = get_student_detail(&conn, sid, d(2027, 1, 5)).unwrap();
    assert_eq!(restored.charges.len(), 3);
    assert_eq!(restored.summary.due_cents, 20000);
}

#[test]
fn acceptance_8_changing_fee_does_not_change_past_charges() {
    let mut conn = open_in_memory().unwrap();
    let sid = create_student(
        &mut conn,
        &CreateStudentInput {
            data: sample_student("2026-10-01", 20000),
            initial_payment_amount_cents: None,
            initial_payment_date: None,
            initial_payment_note: None,
        },
        d(2026, 10, 15),
    )
    .unwrap();

    let mut updated = sample_student("2026-10-01", 25000);
    updated.monthly_fee_cents = 25000;
    update_student(&mut conn, sid, &updated, d(2026, 11, 5)).unwrap();

    let detail = get_student_detail(&conn, sid, d(2026, 11, 5)).unwrap();
    assert_eq!(detail.charges[0].amount_cents, 20000);
    assert_eq!(detail.charges[1].amount_cents, 25000);
}

#[test]
fn acceptance_9_void_payment_reopens_red_and_updates_collected() {
    let mut conn = open_in_memory().unwrap();
    let sid = create_student(
        &mut conn,
        &CreateStudentInput {
            data: sample_student("2026-10-01", 20000),
            initial_payment_amount_cents: None,
            initial_payment_date: None,
            initial_payment_note: None,
        },
        d(2026, 10, 5),
    )
    .unwrap();

    let res = record_payment(
        &mut conn,
        &RecordPaymentInput {
            student_id: sid,
            amount_cents: 20000,
            paid_on: "2026-10-02".into(),
            note: String::new(),
        },
        d(2026, 10, 5),
    )
    .unwrap();
    assert_eq!(res.detail.summary.payment_status, PaymentStatus::Paid);
    assert_eq!(collected_in_month_cents(&conn, 2026, 10).unwrap(), 20000);

    let after_void = void_payment(
        &mut conn,
        res.payment_id,
        d(2026, 10, 5),
        "wrong student",
        d(2026, 10, 5),
    )
    .unwrap();
    assert_eq!(after_void.summary.payment_status, PaymentStatus::Overdue);
    assert_eq!(after_void.summary.due_cents, 20000);
    assert_eq!(collected_in_month_cents(&conn, 2026, 10).unwrap(), 0);
    assert_eq!(after_void.payments.len(), 1);
    assert_eq!(after_void.payments[0].void_reason.as_deref(), Some("wrong student"));
}

#[test]
fn exempt_student_never_red_and_search_normalizes_arabic() {
    let mut conn = open_in_memory().unwrap();
    let mut st = sample_student("2026-10-01", 0);
    st.is_exempt = true;
    create_student(
        &mut conn,
        &CreateStudentInput {
            data: st,
            initial_payment_amount_cents: None,
            initial_payment_date: None,
            initial_payment_note: None,
        },
        d(2026, 12, 1),
    )
    .unwrap();

    let found = list_students(
        &conn,
        &StudentFilter {
            search: Some("احمد".into()),
            ..Default::default()
        },
        d(2026, 12, 1),
    )
    .unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].summary.payment_status, PaymentStatus::Exempt);
    assert_eq!(found[0].summary.due_cents, 0);

    let dash = get_dashboard(&conn, d(2026, 12, 1), ClockCheck::Ok).unwrap();
    assert_eq!(dash.overdue_count, 0);
    assert_eq!(dash.total_debt_cents, 0);
}

#[test]
fn clock_guard_blocks_charge_generation_until_confirmed() {
    let mut conn = open_in_memory().unwrap();
    create_student(
        &mut conn,
        &CreateStudentInput {
            data: sample_student("2026-10-01", 20000),
            initial_payment_amount_cents: None,
            initial_payment_date: None,
            initial_payment_note: None,
        },
        d(2026, 10, 1),
    )
    .unwrap();

    assert_eq!(
        sync_charges_if_clock_safe(&mut conn, d(2026, 10, 5)).unwrap(),
        ClockCheck::Ok
    );

    // Jump forward > 60 days
    let check = sync_charges_if_clock_safe(&mut conn, d(2026, 12, 20)).unwrap();
    assert!(matches!(check, ClockCheck::LargeJump { .. }));

    // Confirm date -> generates charges
    confirm_clock_and_sync(&mut conn, d(2026, 12, 20)).unwrap();
    assert_eq!(
        sync_charges_if_clock_safe(&mut conn, d(2026, 12, 21)).unwrap(),
        ClockCheck::Ok
    );
}

#[test]
fn acceptance_10_backup_and_restore_preserves_exact_data() {
    use dorous_layliya_lib::db::open_db;
    use dorous_layliya_lib::domain::accounting::{add_expense, get_monthly_accounting};
    use dorous_layliya_lib::domain::backup::{export_external_backup, restore_backup_owned};

    let tmp_dir = std::env::temp_dir().join(format!(
        "dorous_layliya_test_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let backups_dir = tmp_dir.join("backups");
    let live_path = tmp_dir.join("live.db");
    let ext_path = tmp_dir.join("usb_backup.db");
    std::fs::create_dir_all(&backups_dir).unwrap();

    let mut conn = open_db(&live_path).unwrap();
    let sid = create_student(
        &mut conn,
        &CreateStudentInput {
            data: sample_student("2026-10-01", 20000),
            initial_payment_amount_cents: None,
            initial_payment_date: None,
            initial_payment_note: None,
        },
        d(2026, 10, 5),
    )
    .unwrap();
    record_payment(
        &mut conn,
        &RecordPaymentInput {
            student_id: sid,
            amount_cents: 20000,
            paid_on: "2026-10-03".into(),
            note: "oct".into(),
        },
        d(2026, 10, 5),
    )
    .unwrap();
    add_expense(&conn, d(2026, 10, 4), 5000, "electricity").unwrap();

    // Export external backup
    export_external_backup(&conn, &ext_path, d(2026, 10, 5)).unwrap();

    // Mutate live DB after backup
    add_expense(&conn, d(2026, 10, 5), 9900, "extra").unwrap();
    assert_eq!(
        get_monthly_accounting(&conn, 2026, 10, d(2026, 10, 5))
            .unwrap()
            .expenses_cents,
        14900
    );

    // Restore from backup -> exact original snapshot restored
    let (restored_conn, safety_path) =
        restore_backup_owned(conn, &live_path, &backups_dir, &ext_path).unwrap();
    assert!(safety_path.exists());
    let acc = get_monthly_accounting(&restored_conn, 2026, 10, d(2026, 10, 5)).unwrap();
    assert_eq!(acc.collected_cents, 20000);
    assert_eq!(acc.expenses_cents, 5000);
    assert_eq!(acc.net_cents, 15000);

    let detail = get_student_detail(&restored_conn, sid, d(2026, 10, 5)).unwrap();
    assert_eq!(detail.summary.payment_status, PaymentStatus::Paid);
    assert_eq!(detail.summary.total_paid_cents, 20000);

    drop(restored_conn);
    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn attendance_14_day_absence_alert_and_holiday_bulk() {
    use dorous_layliya_lib::domain::attendance::{find_14_day_absences, set_attendance_mark};
    use dorous_layliya_lib::domain::lifecycle::{holiday_pause_tx, holiday_resume_tx};

    let mut conn = open_in_memory().unwrap();
    let sid1 = create_student(
        &mut conn,
        &CreateStudentInput {
            data: sample_student("2026-10-01", 20000),
            initial_payment_amount_cents: None,
            initial_payment_date: None,
            initial_payment_note: None,
        },
        d(2026, 10, 15),
    )
    .unwrap();
    let mut s2 = sample_student("2026-10-01", 20000);
    s2.first_name = "سلمى".into();
    s2.student_phone = "0711223344".into();
    let sid2 = create_student(
        &mut conn,
        &CreateStudentInput {
            data: s2,
            initial_payment_amount_cents: None,
            initial_payment_date: None,
            initial_payment_note: None,
        },
        d(2026, 10, 15),
    )
    .unwrap();

    // sid1 absent for all sessions in last 14 days, sid2 attended one
    set_attendance_mark(&conn, sid1, d(2026, 10, 10), false).unwrap();
    set_attendance_mark(&conn, sid1, d(2026, 10, 14), false).unwrap();
    set_attendance_mark(&conn, sid2, d(2026, 10, 10), false).unwrap();
    set_attendance_mark(&conn, sid2, d(2026, 10, 14), true).unwrap();

    let alerts = find_14_day_absences(&conn, d(2026, 10, 15)).unwrap();
    assert_eq!(alerts.len(), 1);
    assert_eq!(alerts[0].student_id, sid1);

    // Holiday pauses both, resume only sid2
    {
        let tx = conn.transaction().unwrap();
        let paused = holiday_pause_tx(
            &tx,
            d(2026, 10, 20),
            PauseUnpaidChoice::KeepAsDebt,
            PausePaidChoice::KeepCounted,
            "spring",
            None,
        )
        .unwrap();
        assert_eq!(paused, 2);
        tx.commit().unwrap();
    }
    {
        let tx = conn.transaction().unwrap();
        let resumed =
            holiday_resume_tx(&tx, d(2026, 11, 1), d(2026, 11, 1), &[sid2], "back").unwrap();
        assert_eq!(resumed, 1);
        tx.commit().unwrap();
    }
    assert_eq!(
        get_student_detail(&conn, sid1, d(2026, 11, 1))
            .unwrap()
            .summary
            .payment_status,
        PaymentStatus::Paused
    );
    assert_eq!(
        get_student_detail(&conn, sid2, d(2026, 11, 1))
            .unwrap()
            .summary
            .payment_status,
        PaymentStatus::Overdue
    );
}

#[test]
fn accounting_csv_has_utf8_bom_and_monthly_math() {
    use dorous_layliya_lib::domain::accounting::{
        add_expense, build_month_csv, get_monthly_accounting,
    };

    let mut conn = open_in_memory().unwrap();
    let sid = create_student(
        &mut conn,
        &CreateStudentInput {
            data: sample_student("2026-10-01", 20000),
            initial_payment_amount_cents: None,
            initial_payment_date: None,
            initial_payment_note: None,
        },
        d(2026, 11, 1),
    )
    .unwrap();
    record_payment(
        &mut conn,
        &RecordPaymentInput {
            student_id: sid,
            amount_cents: 20000,
            paid_on: "2026-10-05".into(),
            note: "oct".into(),
        },
        d(2026, 11, 1),
    )
    .unwrap();
    add_expense(&conn, d(2026, 10, 10), 4000, "طباعة").unwrap();

    let report = get_monthly_accounting(&conn, 2026, 10, d(2026, 11, 1)).unwrap();
    assert_eq!(report.due_cents, 20000);
    assert_eq!(report.due_paid_cents, 20000);
    assert_eq!(report.due_remaining_cents, 0);
    assert_eq!(report.collected_cents, 20000);
    assert_eq!(report.expenses_cents, 4000);
    assert_eq!(report.net_cents, 16000);
    assert_eq!(report.last_12_months.len(), 12);
    assert_eq!(report.last_12_months[11].year, 2026);
    assert_eq!(report.last_12_months[11].month, 10);

    let csv = build_month_csv(&conn, 2026, 10, d(2026, 11, 1), "ar").unwrap();
    assert!(csv.starts_with('\u{FEFF}'));
    assert!(csv.contains("طباعة"));
}
