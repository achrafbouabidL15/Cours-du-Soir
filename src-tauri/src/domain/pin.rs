use pbkdf2::pbkdf2_hmac;
use rusqlite::Connection;
use sha2::Sha256;

use crate::domain::settings::{get_raw, set_raw};
use crate::error::{AppError, AppResult};

const PBKDF2_ROUNDS: u32 = 100_000;
const RECOVERY_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

fn to_hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn from_hex(hex: &str) -> Option<Vec<u8>> {
    if hex.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(hex.len() / 2);
    let bytes = hex.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let part = std::str::from_utf8(&bytes[i..i + 2]).ok()?;
        out.push(u8::from_str_radix(part, 16).ok()?);
        i += 2;
    }
    Some(out)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn hash_secret(secret: &str) -> AppResult<String> {
    let mut salt = [0u8; 16];
    getrandom::getrandom(&mut salt)
        .map_err(|e| AppError::InvalidState(format!("rng_error:{e}")))?;
    let mut derived = [0u8; 32];
    pbkdf2_hmac::<Sha256>(secret.as_bytes(), &salt, PBKDF2_ROUNDS, &mut derived);
    Ok(format!("{}:{}", to_hex(&salt), to_hex(&derived)))
}

pub fn verify_secret(secret: &str, stored: &str) -> bool {
    let mut parts = stored.split(':');
    let (Some(salt_hex), Some(hash_hex), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    let (Some(salt), Some(expected)) = (from_hex(salt_hex), from_hex(hash_hex)) else {
        return false;
    };
    let mut derived = vec![0u8; expected.len()];
    pbkdf2_hmac::<Sha256>(secret.as_bytes(), &salt, PBKDF2_ROUNDS, &mut derived);
    constant_time_eq(&derived, &expected)
}

fn normalize_recovery(code: &str) -> String {
    code.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

pub fn generate_recovery_code() -> AppResult<String> {
    let mut raw = [0u8; 8];
    getrandom::getrandom(&mut raw)
        .map_err(|e| AppError::InvalidState(format!("rng_error:{e}")))?;
    let mut chars = String::with_capacity(9);
    for (i, b) in raw.iter().enumerate() {
        if i == 4 {
            chars.push('-');
        }
        let idx = (*b as usize) % RECOVERY_ALPHABET.len();
        chars.push(RECOVERY_ALPHABET[idx] as char);
    }
    Ok(chars)
}

pub fn is_pin_enabled(conn: &Connection) -> AppResult<bool> {
    Ok(get_raw(conn, "pin_hash")?
        .map(|v| !v.is_empty())
        .unwrap_or(false))
}

/// Enables (or replaces) the PIN and returns a single-use recovery code shown once.
pub fn enable_pin(conn: &Connection, pin: &str) -> AppResult<String> {
    let trimmed = pin.trim();
    if trimmed.len() < 4 || trimmed.len() > 8 || !trimmed.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError::Validation("invalid_pin".into()));
    }
    let recovery = generate_recovery_code()?;
    let pin_hash = hash_secret(trimmed)?;
    let rec_hash = hash_secret(&normalize_recovery(&recovery))?;
    set_raw(conn, "pin_hash", &pin_hash)?;
    set_raw(conn, "pin_recovery_hash", &rec_hash)?;
    Ok(recovery)
}

pub fn verify_pin(conn: &Connection, pin: &str) -> AppResult<bool> {
    let Some(stored) = get_raw(conn, "pin_hash")?.filter(|v| !v.is_empty()) else {
        return Ok(true);
    };
    Ok(verify_secret(pin.trim(), &stored))
}

pub fn disable_pin(conn: &Connection, current_pin: &str) -> AppResult<()> {
    if !verify_pin(conn, current_pin)? {
        return Err(AppError::Validation("wrong_pin".into()));
    }
    set_raw(conn, "pin_hash", "")?;
    set_raw(conn, "pin_recovery_hash", "")?;
    Ok(())
}

pub fn unlock_and_reset_pin_with_recovery(conn: &Connection, code: &str) -> AppResult<()> {
    let Some(stored) = get_raw(conn, "pin_recovery_hash")?.filter(|v| !v.is_empty()) else {
        return Err(AppError::InvalidState("no_recovery_code".into()));
    };
    if !verify_secret(&normalize_recovery(code), &stored) {
        return Err(AppError::Validation("wrong_recovery_code".into()));
    }
    set_raw(conn, "pin_hash", "")?;
    set_raw(conn, "pin_recovery_hash", "")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;

    #[test]
    fn pin_hash_verify_and_recovery_flow() {
        let conn = open_in_memory().unwrap();
        assert!(!is_pin_enabled(&conn).unwrap());

        let recovery = enable_pin(&conn, "1234").unwrap();
        assert!(is_pin_enabled(&conn).unwrap());
        assert!(verify_pin(&conn, "1234").unwrap());
        assert!(!verify_pin(&conn, "9999").unwrap());

        assert!(unlock_and_reset_pin_with_recovery(&conn, "BAD0-0000").is_err());
        unlock_and_reset_pin_with_recovery(&conn, &recovery.to_lowercase()).unwrap();
        assert!(!is_pin_enabled(&conn).unwrap());
    }
}
