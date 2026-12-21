use std::path::{Path, PathBuf};

use chrono::{Local, NaiveDate};
use rusqlite::{params, Connection, OpenFlags};

use crate::db::open_db;
use crate::domain::dates::{format_iso, parse_iso};
use crate::domain::settings::{get_raw, set_raw};
use crate::error::{AppError, AppResult};

const MAX_AUTO_BACKUPS: usize = 30;
pub const EXTERNAL_BACKUP_REMINDER_DAYS: i64 = 14;

/// Safely snapshots the SQLite database to `dest` using `VACUUM INTO`.
pub fn vacuum_into(conn: &Connection, dest: &Path) -> AppResult<()> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut tmp_name = dest.as_os_str().to_os_string();
    tmp_name.push(".tmp");
    let tmp = PathBuf::from(tmp_name);
    if tmp.exists() {
        let _ = std::fs::remove_file(&tmp);
    }
    let tmp_str = tmp
        .to_str()
        .ok_or_else(|| AppError::Validation("invalid_path".into()))?;
    conn.execute("VACUUM INTO ?1", params![tmp_str])?;
    if dest.exists() {
        std::fs::remove_file(dest)?;
    }
    std::fs::rename(&tmp, dest)?;
    Ok(())
}

/// Runs at most once per day on startup, keeping the newest 30 automatic backups.
pub fn run_daily_auto_backup(
    conn: &Connection,
    backups_dir: &Path,
    today: NaiveDate,
) -> AppResult<Option<PathBuf>> {
    std::fs::create_dir_all(backups_dir)?;
    let filename = format!("auto-{}.db", format_iso(today));
    let target = backups_dir.join(filename);
    let created = if !target.exists() {
        vacuum_into(conn, &target)?;
        Some(target)
    } else {
        None
    };

    prune_auto_backups(backups_dir, MAX_AUTO_BACKUPS)?;
    Ok(created)
}

fn prune_auto_backups(backups_dir: &Path, keep: usize) -> AppResult<()> {
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    for entry in std::fs::read_dir(backups_dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with("auto-") && name.ends_with(".db") {
            files.push((name, entry.path()));
        }
    }
    files.sort_by(|a, b| b.0.cmp(&a.0)); // newest first
    for (_, path) in files.into_iter().skip(keep) {
        let _ = std::fs::remove_file(path);
    }
    Ok(())
}

pub fn export_external_backup(
    conn: &Connection,
    dest: &Path,
    today: NaiveDate,
) -> AppResult<()> {
    vacuum_into(conn, dest)?;
    set_raw(conn, "last_external_backup_on", &format_iso(today))?;
    Ok(())
}

pub fn validate_backup_file(path: &Path) -> AppResult<()> {
    if !path.exists() {
        return Err(AppError::Validation("backup_file_missing".into()));
    }
    let test_conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let integrity: String = test_conn.query_row("PRAGMA integrity_check;", [], |r| r.get(0))?;
    if integrity.to_lowercase() != "ok" {
        return Err(AppError::Validation("backup_corrupted".into()));
    }
    let table_count: i64 = test_conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master
         WHERE type = 'table' AND name IN ('students', 'charges', 'payments', 'settings')",
        [],
        |r| r.get(0),
    )?;
    if table_count < 4 {
        return Err(AppError::Validation("backup_invalid_schema".into()));
    }
    Ok(())
}

/// Validates the incoming backup, saves a safety snapshot of current data first,
/// closes the live handle before replacing the file (required on Windows),
/// and re-opens it running any pending migrations.
pub fn restore_backup_owned(
    current_conn: Connection,
    live_db_path: &Path,
    backups_dir: &Path,
    source_path: &Path,
) -> Result<(Connection, PathBuf), (Connection, crate::error::AppError)> {
    if let Err(err) = validate_backup_file(source_path) {
        return Err((current_conn, err));
    }

    let stamp = Local::now().format("%Y%m%d-%H%M%S");
    let safety_path = backups_dir.join(format!("pre-restore-{stamp}.db"));
    if let Err(err) = vacuum_into(&current_conn, &safety_path) {
        return Err((current_conn, err));
    }

    let _ = current_conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
    drop(current_conn);

    let replace_res = (|| -> AppResult<Connection> {
        let mut tmp_name = live_db_path.as_os_str().to_os_string();
        tmp_name.push(".restore");
        let tmp_restore = PathBuf::from(tmp_name);
        std::fs::copy(source_path, &tmp_restore)?;

        let wal = live_db_path.with_extension("db-wal");
        let shm = live_db_path.with_extension("db-shm");
        if live_db_path.exists() {
            std::fs::remove_file(live_db_path)?;
        }
        if wal.exists() {
            let _ = std::fs::remove_file(wal);
        }
        if shm.exists() {
            let _ = std::fs::remove_file(shm);
        }
        std::fs::rename(&tmp_restore, live_db_path)?;
        open_db(live_db_path)
    })();

    match replace_res {
        Ok(reopened) => Ok((reopened, safety_path)),
        Err(err) => {
            // Best-effort reopen of the previous DB if swap failed.
            let fallback = open_db(live_db_path)
                .unwrap_or_else(|_| Connection::open_in_memory().expect("in-memory fallback"));
            Err((fallback, err))
        }
    }
}

/// Returns `Some(days_since)` when 14+ days have passed without an external USB backup.
pub fn external_backup_reminder_days(conn: &Connection, today: NaiveDate) -> AppResult<Option<i64>> {
    let last = get_raw(conn, "last_external_backup_on")?
        .as_deref()
        .and_then(|s| parse_iso(s).ok());
    let baseline = match last {
        Some(d) => d,
        None => {
            // Initialize `first_seen_backup_date` silently so we remind after 14 days (not day 1).
            match get_raw(conn, "first_seen_backup_date")?
                .as_deref()
                .and_then(|s| parse_iso(s).ok())
            {
                Some(d) => d,
                None => {
                    set_raw(conn, "first_seen_backup_date", &format_iso(today))?;
                    today
                }
            }
        }
    };
    let diff = today.signed_duration_since(baseline).num_days();
    if diff >= EXTERNAL_BACKUP_REMINDER_DAYS {
        Ok(Some(diff))
    } else {
        Ok(None)
    }
}
