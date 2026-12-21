use chrono::NaiveDate;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::domain::charges::generate_missing_charges_for_student_tx;
use crate::domain::dates::{format_iso, parse_iso};
use crate::domain::lifecycle::{load_student_charges, load_student_payments};
use crate::domain::money::{allocate_fifo, AllocatedCharge, PaymentRecord};
use crate::domain::search::{normalize_phone, normalize_text};
use crate::domain::settings::load_settings;
use crate::domain::status::{compute_status, StatusSummary, StudentLifecycle};
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudentRow {
    pub id: i64,
    pub first_name: String,
    pub last_name: String,
    pub cycle: String,
    pub grade: String,
    pub group_id: Option<i64>,
    pub group_name: Option<String>,
    pub student_phone: String,
    pub guardian_name: String,
    pub guardian_phone: String,
    pub whatsapp: String,
    pub monthly_fee_cents: i64,
    pub is_exempt: bool,
    pub joined_on: String,
    pub billing_anchor: String,
    pub status: StudentLifecycle,
    pub left_on: Option<String>,
    pub leave_reason: Option<String>,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudentListItem {
    pub student: StudentRow,
    pub summary: StatusSummary,
    pub preferred_whatsapp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusEventDto {
    pub id: i64,
    pub event_type: String,
    pub date: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudentDetail {
    pub student: StudentRow,
    pub summary: StatusSummary,
    pub preferred_whatsapp: String,
    pub charges: Vec<AllocatedCharge>,
    pub payments: Vec<PaymentRecord>,
    pub status_events: Vec<StatusEventDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudentInput {
    pub first_name: String,
    pub last_name: String,
    pub grade: String,
    pub group_id: Option<i64>,
    pub student_phone: String,
    pub guardian_name: String,
    pub guardian_phone: String,
    pub whatsapp: String,
    pub monthly_fee_cents: i64,
    pub is_exempt: bool,
    pub joined_on: String,
    pub billing_anchor: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateStudentInput {
    pub data: StudentInput,
    pub initial_payment_amount_cents: Option<i64>,
    pub initial_payment_date: Option<String>,
    pub initial_payment_note: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StudentFilter {
    pub search: Option<String>,
    pub cycle: Option<String>,
    pub grade: Option<String>,
    pub group_id: Option<i64>,
    pub payment_status: Option<String>,
    pub include_left: Option<bool>,
    pub only_left: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateWarning {
    pub id: i64,
    pub full_name: String,
    pub grade: String,
    pub reason: String,
}

pub fn cycle_for_grade(grade: &str) -> AppResult<&'static str> {
    match grade {
        "1" | "2" | "3" | "4" | "5" | "6" => Ok("primary"),
        "m1" | "m2" | "m3" => Ok("middle"),
        "tc" | "1bac" | "2bac" => Ok("high"),
        _ => Err(AppError::Validation("invalid_grade".into())),
    }
}

pub fn preferred_whatsapp(student: &StudentRow) -> String {
    if !student.whatsapp.trim().is_empty() {
        student.whatsapp.trim().to_string()
    } else if !student.guardian_phone.trim().is_empty() {
        student.guardian_phone.trim().to_string()
    } else {
        student.student_phone.trim().to_string()
    }
}

pub fn validate_student_input(input: &StudentInput) -> AppResult<&'static str> {
    if input.first_name.trim().is_empty() {
        return Err(AppError::Validation("first_name_required".into()));
    }
    if input.last_name.trim().is_empty() {
        return Err(AppError::Validation("last_name_required".into()));
    }
    let cycle = cycle_for_grade(&input.grade)?;
    let has_phone = !input.student_phone.trim().is_empty()
        || !input.guardian_phone.trim().is_empty()
        || !input.whatsapp.trim().is_empty();
    if !has_phone {
        return Err(AppError::Validation("phone_required".into()));
    }
    if !input.is_exempt && input.monthly_fee_cents <= 0 {
        return Err(AppError::Validation("monthly_fee_required".into()));
    }
    if input.monthly_fee_cents < 0 {
        return Err(AppError::Validation("negative_amount".into()));
    }
    parse_iso(&input.joined_on)?;
    parse_iso(&input.billing_anchor)?;
    Ok(cycle)
}

pub fn find_duplicates(
    conn: &Connection,
    first_name: &str,
    last_name: &str,
    student_phone: &str,
    guardian_phone: &str,
    whatsapp: &str,
    exclude_id: Option<i64>,
) -> AppResult<Vec<DuplicateWarning>> {
    let target_name = normalize_text(&format!("{first_name} {last_name}"));
    let target_phones: Vec<String> = [student_phone, guardian_phone, whatsapp]
        .iter()
        .map(|p| normalize_phone(p))
        .filter(|p| p.len() >= 8)
        .collect();

    let all = load_all_student_rows(conn)?;
    let mut matches = Vec::new();

    for st in all {
        if exclude_id == Some(st.id) {
            continue;
        }
        let st_name = normalize_text(&format!("{} {}", st.first_name, st.last_name));
        let name_match = !target_name.is_empty() && st_name == target_name;

        let st_phones = [
            normalize_phone(&st.student_phone),
            normalize_phone(&st.guardian_phone),
            normalize_phone(&st.whatsapp),
        ];
        let phone_match = target_phones
            .iter()
            .any(|tp| st_phones.iter().any(|sp| !sp.is_empty() && sp == tp));

        if name_match || phone_match {
            let reason = match (name_match, phone_match) {
                (true, true) => "both",
                (true, false) => "name",
                _ => "phone",
            };
            matches.push(DuplicateWarning {
                id: st.id,
                full_name: format!("{} {}", st.first_name, st.last_name),
                grade: st.grade,
                reason: reason.to_string(),
            });
        }
    }

    Ok(matches)
}

pub fn create_student(
    conn: &mut Connection,
    input: &CreateStudentInput,
    today: NaiveDate,
) -> AppResult<i64> {
    let data = &input.data;
    let cycle = validate_student_input(data)?;
    let joined_iso = format_iso(parse_iso(&data.joined_on)?);
    let anchor_iso = format_iso(parse_iso(&data.billing_anchor)?);
    let fee_cents = if data.is_exempt {
        data.monthly_fee_cents.max(0)
    } else {
        data.monthly_fee_cents
    };

    if let Some(amt) = input.initial_payment_amount_cents {
        if amt <= 0 {
            return Err(AppError::Validation("invalid_amount".into()));
        }
        if let Some(ref d) = input.initial_payment_date {
            parse_iso(d)?;
        }
    }

    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO students (
            first_name, last_name, cycle, grade, group_id,
            student_phone, guardian_name, guardian_phone, whatsapp,
            monthly_fee_cents, is_exempt, joined_on, billing_anchor,
            status, notes
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 'active', ?14)",
        params![
            data.first_name.trim(),
            data.last_name.trim(),
            cycle,
            data.grade,
            data.group_id,
            data.student_phone.trim(),
            data.guardian_name.trim(),
            data.guardian_phone.trim(),
            data.whatsapp.trim(),
            fee_cents,
            if data.is_exempt { 1 } else { 0 },
            joined_iso,
            anchor_iso,
            data.notes.trim(),
        ],
    )?;
    let student_id = tx.last_insert_rowid();

    tx.execute(
        "INSERT INTO status_events (student_id, type, date, note) VALUES (?1, 'joined', ?2, '')",
        params![student_id, joined_iso],
    )?;

    generate_missing_charges_for_student_tx(&tx, student_id, today)?;

    if let Some(amount_cents) = input.initial_payment_amount_cents {
        let paid_on = input
            .initial_payment_date
            .as_deref()
            .map(parse_iso)
            .transpose()?
            .map(format_iso)
            .unwrap_or_else(|| format_iso(today));
        let note = input
            .initial_payment_note
            .as_deref()
            .unwrap_or("")
            .trim()
            .to_string();
        let created_at = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
        tx.execute(
            "INSERT INTO payments (student_id, amount_cents, paid_on, note, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![student_id, amount_cents, paid_on, note, created_at],
        )?;
    }

    tx.commit()?;
    Ok(student_id)
}

pub fn update_student(
    conn: &mut Connection,
    student_id: i64,
    data: &StudentInput,
    today: NaiveDate,
) -> AppResult<()> {
    let cycle = validate_student_input(data)?;
    let joined_iso = format_iso(parse_iso(&data.joined_on)?);
    let anchor_iso = format_iso(parse_iso(&data.billing_anchor)?);
    let fee_cents = if data.is_exempt {
        data.monthly_fee_cents.max(0)
    } else {
        data.monthly_fee_cents
    };

    let tx = conn.transaction()?;
    let updated = tx.execute(
        "UPDATE students SET
            first_name = ?1,
            last_name = ?2,
            cycle = ?3,
            grade = ?4,
            group_id = ?5,
            student_phone = ?6,
            guardian_name = ?7,
            guardian_phone = ?8,
            whatsapp = ?9,
            monthly_fee_cents = ?10,
            is_exempt = ?11,
            joined_on = ?12,
            billing_anchor = ?13,
            notes = ?14
         WHERE id = ?15",
        params![
            data.first_name.trim(),
            data.last_name.trim(),
            cycle,
            data.grade,
            data.group_id,
            data.student_phone.trim(),
            data.guardian_name.trim(),
            data.guardian_phone.trim(),
            data.whatsapp.trim(),
            fee_cents,
            if data.is_exempt { 1 } else { 0 },
            joined_iso,
            anchor_iso,
            data.notes.trim(),
            student_id,
        ],
    )?;

    if updated == 0 {
        return Err(AppError::NotFound("student_not_found".into()));
    }

    // Past charges keep their historical amounts; only missing charges up to today are added.
    generate_missing_charges_for_student_tx(&tx, student_id, today)?;
    tx.commit()?;
    Ok(())
}

pub fn load_all_student_rows(conn: &Connection) -> AppResult<Vec<StudentRow>> {
    let mut stmt = conn.prepare(
        "SELECT s.id, s.first_name, s.last_name, s.cycle, s.grade, s.group_id, g.name,
                s.student_phone, s.guardian_name, s.guardian_phone, s.whatsapp,
                s.monthly_fee_cents, s.is_exempt, s.joined_on, s.billing_anchor,
                s.status, s.left_on, s.leave_reason, s.notes
         FROM students s
         LEFT JOIN groups g ON g.id = s.group_id
         ORDER BY s.first_name ASC, s.last_name ASC, s.id ASC",
    )?;

    let rows = stmt.query_map([], |row| {
        let status_str: String = row.get(15)?;
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, String>(4)?,
            row.get::<_, Option<i64>>(5)?,
            row.get::<_, Option<String>>(6)?,
            row.get::<_, String>(7)?,
            row.get::<_, String>(8)?,
            row.get::<_, String>(9)?,
            row.get::<_, String>(10)?,
            row.get::<_, i64>(11)?,
            row.get::<_, i64>(12)? != 0,
            row.get::<_, String>(13)?,
            row.get::<_, String>(14)?,
            status_str,
            row.get::<_, Option<String>>(16)?,
            row.get::<_, Option<String>>(17)?,
            row.get::<_, String>(18)?,
        ))
    })?;

    let mut out = Vec::new();
    for item in rows {
        let (
            id,
            first_name,
            last_name,
            cycle,
            grade,
            group_id,
            group_name,
            student_phone,
            guardian_name,
            guardian_phone,
            whatsapp,
            monthly_fee_cents,
            is_exempt,
            joined_on,
            billing_anchor,
            status_str,
            left_on,
            leave_reason,
            notes,
        ) = item?;
        out.push(StudentRow {
            id,
            first_name,
            last_name,
            cycle,
            grade,
            group_id,
            group_name,
            student_phone,
            guardian_name,
            guardian_phone,
            whatsapp,
            monthly_fee_cents,
            is_exempt,
            joined_on,
            billing_anchor,
            status: StudentLifecycle::from_db(&status_str)?,
            left_on,
            leave_reason,
            notes,
        });
    }
    Ok(out)
}

pub fn load_student_row(conn: &Connection, student_id: i64) -> AppResult<StudentRow> {
    let mut all = load_all_student_rows(conn)?;
    all.drain(..)
        .find(|s| s.id == student_id)
        .ok_or_else(|| AppError::NotFound("student_not_found".into()))
}

pub fn list_students(
    conn: &Connection,
    filter: &StudentFilter,
    today: NaiveDate,
) -> AppResult<Vec<StudentListItem>> {
    let settings = load_settings(conn)?;
    let rows = load_all_student_rows(conn)?;
    let include_left = filter.include_left.unwrap_or(false);
    let only_left = filter.only_left.unwrap_or(false);

    let search_text = filter
        .search
        .as_deref()
        .map(normalize_text)
        .filter(|s| !s.is_empty());
    let search_phone = filter
        .search
        .as_deref()
        .map(normalize_phone)
        .filter(|s| s.len() >= 3);

    let mut items = Vec::new();
    for student in rows {
        if only_left && student.status != StudentLifecycle::Left {
            continue;
        }
        if !only_left && !include_left && student.status == StudentLifecycle::Left {
            continue;
        }
        if let Some(ref c) = filter.cycle {
            if !c.is_empty() && student.cycle != *c {
                continue;
            }
        }
        if let Some(ref g) = filter.grade {
            if !g.is_empty() && student.grade != *g {
                continue;
            }
        }
        if let Some(gid) = filter.group_id {
            if student.group_id != Some(gid) {
                continue;
            }
        }

        if let Some(ref q) = search_text {
            let full = normalize_text(&format!(
                "{} {} {}",
                student.first_name, student.last_name, student.guardian_name
            ));
            let reversed = normalize_text(&format!("{} {}", student.last_name, student.first_name));
            let text_match = full.contains(q) || reversed.contains(q);
            let phone_match = search_phone.as_ref().map_or(false, |qp| {
                normalize_phone(&student.student_phone).contains(qp)
                    || normalize_phone(&student.guardian_phone).contains(qp)
                    || normalize_phone(&student.whatsapp).contains(qp)
            });
            if !text_match && !phone_match {
                continue;
            }
        }

        let charges = load_student_charges(conn, student.id)?;
        let payments = load_student_payments(conn, student.id)?;
        let anchor = parse_iso(&student.billing_anchor)?;
        let project = student.status == StudentLifecycle::Active && !student.is_exempt;
        let alloc = allocate_fifo(&charges, &payments, anchor, student.monthly_fee_cents, project)?;
        let summary = compute_status(
            student.status,
            student.is_exempt,
            student.monthly_fee_cents,
            &alloc,
            today,
            settings.grace_days,
            settings.warn_days,
        )?;

        if let Some(ref ps) = filter.payment_status {
            if !ps.is_empty() {
                let actual = serde_json::to_value(summary.payment_status)
                    .ok()
                    .and_then(|v| v.as_str().map(String::from))
                    .unwrap_or_default();
                if actual != *ps {
                    continue;
                }
            }
        }

        let wa = preferred_whatsapp(&student);
        items.push(StudentListItem {
            student,
            summary,
            preferred_whatsapp: wa,
        });
    }

    Ok(items)
}

pub fn get_student_detail(
    conn: &Connection,
    student_id: i64,
    today: NaiveDate,
) -> AppResult<StudentDetail> {
    let settings = load_settings(conn)?;
    let student = load_student_row(conn, student_id)?;
    let charges = load_student_charges(conn, student_id)?;
    let payments = load_student_payments(conn, student_id)?;
    let anchor = parse_iso(&student.billing_anchor)?;
    let project = student.status == StudentLifecycle::Active && !student.is_exempt;
    let alloc = allocate_fifo(&charges, &payments, anchor, student.monthly_fee_cents, project)?;
    let summary = compute_status(
        student.status,
        student.is_exempt,
        student.monthly_fee_cents,
        &alloc,
        today,
        settings.grace_days,
        settings.warn_days,
    )?;

    let status_events: Vec<StatusEventDto> = {
        let mut stmt = conn.prepare(
            "SELECT id, type, date, note FROM status_events
             WHERE student_id = ?1 ORDER BY date DESC, id DESC",
        )?;
        let rows = stmt.query_map(params![student_id], |row| {
            Ok(StatusEventDto {
                id: row.get(0)?,
                event_type: row.get(1)?,
                date: row.get(2)?,
                note: row.get(3)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()?
    };

    let mut payments_desc = payments;
    payments_desc.reverse();

    let wa = preferred_whatsapp(&student);
    Ok(StudentDetail {
        student,
        summary,
        preferred_whatsapp: wa,
        charges: alloc.charges,
        payments: payments_desc,
        status_events,
    })
}
