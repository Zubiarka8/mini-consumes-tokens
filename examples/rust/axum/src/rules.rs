//! Field rules. `static/js/store.js` applies the same rules, with the same messages, in the browser.
use crate::db::{StoreError, random_hex};
use rusqlite::Connection;
use sha2::{Digest, Sha256};

pub const QUANTITY_MESSAGE: &str = "Enter a number from 1 to 99.";
pub const PASSWORD_RULE: &str = "Use 8 to 64 digits (0-9) only: no letters, spaces or symbols.";
pub const LOGIN_FAILED: &str = "Email or password is incorrect.";

pub fn required(value: &str, noun: &str) -> Option<String> {
    value.trim().is_empty().then(|| format!("Enter {noun}."))
}

pub fn email(value: &str) -> Option<String> {
    if value.is_empty() {
        return Some("Enter your email address.".into());
    }
    let valid = value.len() <= 254
        && value.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty()
                && !domain.contains('@')
                && !value.chars().any(char::is_whitespace)
                && domain.rsplit_once('.').is_some_and(|(host, tld)| {
                    !host.is_empty()
                        && tld.len() >= 2
                        && tld.chars().all(|c| c.is_ascii_alphabetic())
                })
        });
    (!valid).then(|| "Enter a valid email address, like name@example.com.".into())
}

pub fn password(value: &str) -> Option<String> {
    if value.is_empty() {
        Some("Enter a password.".into())
    } else if !is_valid_password(value) {
        Some(PASSWORD_RULE.into())
    } else {
        None
    }
}

pub fn is_valid_password(value: &str) -> bool {
    (8..=64).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_digit())
}

/// Parses a quantity of 1 to 99 (or 0 to 99 when `allow_zero`).
pub fn quantity(value: &str, allow_zero: bool) -> Option<i64> {
    let text = value.trim();
    if text.is_empty() || text.len() > 3 || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse::<i64>()
        .ok()
        .filter(|n| (if allow_zero { 0 } else { 1 }..=99).contains(n))
}

pub fn card(value: &str) -> Option<String> {
    let digits: String = value.chars().filter(|c| *c != ' ').collect();
    (digits.len() != 16 || !digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| "Enter a 16-digit card number.".into())
}

const ROUNDS: usize = 20_000;

fn derive(password: &str, salt: &str) -> String {
    let mut digest = Sha256::digest(format!("{salt}{password}"));
    for _ in 0..ROUNDS {
        digest = Sha256::digest([digest.as_slice(), salt.as_bytes()].concat());
    }
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Salted iterated SHA-256: a demo stand-in for a real password hash such as Argon2.
pub fn hash_password(conn: &Connection, password: &str) -> Result<String, StoreError> {
    let salt = random_hex(conn, 16)?;
    Ok(format!("{salt}:{}", derive(password, &salt)))
}

pub fn verify_password(password: &str, stored: &str) -> bool {
    stored
        .split_once(':')
        .is_some_and(|(salt, hash)| derive(password, salt) == hash)
}

pub const PRICE_MESSAGE: &str = "Enter a price like 12.50.";
pub const CODE_MESSAGE: &str = "Use 3 to 20 letters or digits.";
pub const WHOLE_MESSAGE: &str = "Enter a whole number.";
pub const DATE_MESSAGE: &str = "Enter a date like 2030-01-31.";

/// Parses a price such as `12`, `12.5` or `12.50` into cents; it must be above zero.
pub fn price(value: &str) -> Option<i64> {
    let text = value.trim();
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty()
        || whole.len() > 6
        || fraction.len() > 2
        || !digits(whole)
        || !digits(fraction)
        || text.ends_with('.')
    {
        return None;
    }
    let cents = whole.parse::<i64>().ok()? * 100 + format!("{fraction:0<2}").parse::<i64>().ok()?;
    (cents > 0).then_some(cents)
}

/// Parses digits only, up to six, inside `min..=max`.
pub fn whole(value: &str, min: i64, max: i64) -> Option<i64> {
    let text = value.trim();
    if text.is_empty() || text.len() > 6 || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse::<i64>().ok().filter(|n| (min..=max).contains(n))
}

pub fn code(value: &str) -> bool {
    (3..=20).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// `YYYY-MM-DD` shape only; the calendar check is made by SQLite.
pub fn date_shape(value: &str) -> bool {
    let b = value.as_bytes();
    b.len() == 10
        && b.iter().enumerate().all(|(i, c)| {
            if i == 4 || i == 7 {
                *c == b'-'
            } else {
                c.is_ascii_digit()
            }
        })
}
