use rusqlite::{params, Connection};

use crate::error::AppResult;

struct Migration {
    version: i32,
    sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    sql: r#"
CREATE TABLE IF NOT EXISTS groups (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE,
    days TEXT NOT NULL DEFAULT '',
    time TEXT NOT NULL DEFAULT '',
    is_active INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1))
);

CREATE TABLE IF NOT EXISTS students (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    first_name TEXT NOT NULL,
    last_name TEXT NOT NULL,
    cycle TEXT NOT NULL CHECK (cycle IN ('primary', 'middle', 'high')),
    grade TEXT NOT NULL CHECK (grade IN ('1', '2', '3', '4', '5', '6', 'm1', 'm2', 'm3', 'tc', '1bac', '2bac')),
    group_id INTEGER REFERENCES groups(id),
    student_phone TEXT NOT NULL DEFAULT '',
    guardian_name TEXT NOT NULL DEFAULT '',
    guardian_phone TEXT NOT NULL DEFAULT '',
    whatsapp TEXT NOT NULL DEFAULT '',
    monthly_fee_cents INTEGER NOT NULL DEFAULT 0 CHECK (monthly_fee_cents >= 0),
    is_exempt INTEGER NOT NULL DEFAULT 0 CHECK (is_exempt IN (0, 1)),
    joined_on TEXT NOT NULL,
    billing_anchor TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'paused', 'left')),
    left_on TEXT,
    leave_reason TEXT,
    notes TEXT NOT NULL DEFAULT ''
);

CREATE TABLE IF NOT EXISTS charges (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    student_id INTEGER NOT NULL REFERENCES students(id),
    period_start TEXT NOT NULL,
    period_end TEXT NOT NULL,
    amount_cents INTEGER NOT NULL CHECK (amount_cents >= 0),
    state TEXT NOT NULL DEFAULT 'open' CHECK (state IN ('open', 'cancelled', 'written_off')),
    state_changed_on TEXT,
    written_off_cents INTEGER NOT NULL DEFAULT 0 CHECK (written_off_cents >= 0),
    cancelled_cents INTEGER NOT NULL DEFAULT 0 CHECK (cancelled_cents >= 0),
    state_note TEXT NOT NULL DEFAULT '',
    UNIQUE(student_id, period_start)
);

CREATE TABLE IF NOT EXISTS payments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    student_id INTEGER NOT NULL REFERENCES students(id),
    amount_cents INTEGER NOT NULL CHECK (amount_cents > 0),
    paid_on TEXT NOT NULL,
    note TEXT NOT NULL DEFAULT '',
    voided_on TEXT,
    void_reason TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS attendance (
    student_id INTEGER NOT NULL REFERENCES students(id),
    date TEXT NOT NULL,
    present INTEGER NOT NULL CHECK (present IN (0, 1)),
    UNIQUE(student_id, date)
);

CREATE TABLE IF NOT EXISTS status_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    student_id INTEGER NOT NULL REFERENCES students(id),
    type TEXT NOT NULL CHECK (type IN ('joined', 'paused', 'resumed', 'left', 'restored')),
    date TEXT NOT NULL,
    note TEXT NOT NULL DEFAULT ''
);

CREATE TABLE IF NOT EXISTS expenses (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    date TEXT NOT NULL,
    amount_cents INTEGER NOT NULL CHECK (amount_cents > 0),
    label TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_students_status ON students(status);
CREATE INDEX IF NOT EXISTS idx_students_group ON students(group_id);
CREATE INDEX IF NOT EXISTS idx_charges_student_start ON charges(student_id, period_start);
CREATE INDEX IF NOT EXISTS idx_charges_state_changed ON charges(state, state_changed_on);
CREATE INDEX IF NOT EXISTS idx_payments_student_date ON payments(student_id, paid_on);
CREATE INDEX IF NOT EXISTS idx_payments_paid_on ON payments(paid_on);
CREATE INDEX IF NOT EXISTS idx_status_events_student ON status_events(student_id, date);
CREATE INDEX IF NOT EXISTS idx_attendance_date ON attendance(date);

INSERT OR IGNORE INTO settings (key, value) VALUES
    ('language', 'ar'),
    ('fee_primary_cents', '15000'),
    ('fee_middle_cents', '20000'),
    ('fee_high_cents', '25000'),
    ('grace_days', '0'),
    ('warn_days', '3'),
    ('wa_reminder_ar', 'السلام عليكم، نذكركم بأن واجب {الاسم} عن الفترة من {من} إلى {إلى} هو {المبلغ} درهم. شكراً.'),
    ('wa_reminder_fr', 'Bonjour, rappel : la mensualité de {الاسم} pour la période du {من} au {إلى} est de {المبلغ} DH. Merci.'),
    ('wa_receipt_ar', 'السلام عليكم، توصلنا بمبلغ {المبلغ} درهم عن واجب {الاسم}. شكراً لثقتكم.'),
    ('wa_receipt_fr', 'Bonjour, nous avons bien reçu {المبلغ} DH pour {الاسم}. Merci.'),
    ('onboarding_completed', '0');
"#,
},
Migration {
    version: 2,
    sql: r#"
UPDATE settings
SET value = 'Bonjour, rappel : la mensualité de {nom} pour la période du {du} au {au} est de {montant} DH. Merci.'
WHERE key = 'wa_reminder_fr'
  AND value = 'Bonjour, rappel : la mensualité de {الاسم} pour la période du {من} au {إلى} est de {المبلغ} DH. Merci.';

UPDATE settings
SET value = 'Bonjour, nous avons bien reçu {montant} DH pour {nom}. Merci.'
WHERE key = 'wa_receipt_fr'
  AND value = 'Bonjour, nous avons bien reçu {المبلغ} DH pour {الاسم}. Merci.';
"#,
}];

pub fn run(conn: &mut Connection) -> AppResult<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL
        );",
    )?;

    let current_version: i32 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;

    for migration in MIGRATIONS {
        if migration.version > current_version {
            let tx = conn.transaction()?;
            tx.execute_batch(migration.sql)?;
            let now = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
            tx.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
                params![migration.version, now],
            )?;
            tx.commit()?;
        }
    }

    Ok(())
}
