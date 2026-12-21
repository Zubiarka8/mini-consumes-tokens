//! Manager administration of coupons and return policies.
use crate::db::{StoreError, many, one};
use crate::models::Money;
use crate::rules;
use rusqlite::{Connection, params};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, Serialize)]
pub struct CouponRow {
    pub code: String,
    pub discount: String,
    pub min_subtotal: String,
    pub members_only: bool,
    pub valid_until: String,
    pub limit: String,
    pub redemptions: i64,
}

#[derive(Debug, Serialize)]
pub struct PolicyRow {
    pub version: i64,
    pub window_days: i64,
    pub restocking_fee_percent: i64,
    pub active: bool,
    pub summary: String,
}

pub fn coupons(conn: &Connection) -> Result<Vec<CouponRow>, StoreError> {
    many(
        conn,
        "SELECT code, kind, value, min_subtotal_cents, members_only, substr(valid_until, 1, 10), max_redemptions, redemptions FROM coupons ORDER BY id",
        [],
        |r| {
            let (kind, value): (String, i64) = (r.get(1)?, r.get(2)?);
            Ok(CouponRow {
                code: r.get(0)?,
                discount: if kind == "percent" {
                    format!("{value}%")
                } else {
                    Money::format(value * 100)
                },
                min_subtotal: Money::format(r.get(3)?),
                members_only: r.get::<_, i64>(4)? == 1,
                valid_until: r.get(5)?,
                limit: r
                    .get::<_, Option<i64>>(6)?
                    .map_or("No limit".into(), |n| n.to_string()),
                redemptions: r.get(7)?,
            })
        },
    )
}

pub fn policies(conn: &Connection) -> Result<Vec<PolicyRow>, StoreError> {
    many(
        conn,
        "SELECT version, window_days, restocking_fee_percent, active, summary FROM return_policies ORDER BY version DESC",
        [],
        |r| {
            Ok(PolicyRow {
                version: r.get(0)?,
                window_days: r.get(1)?,
                restocking_fee_percent: r.get(2)?,
                active: r.get::<_, i64>(3)? == 1,
                summary: r.get(4)?,
            })
        },
    )
}

fn get<'a>(form: &'a HashMap<String, String>, key: &str) -> &'a str {
    form.get(key).map_or("", |v| v.trim())
}

/// Validates the coupon form and creates the coupon. Every field problem is reported at once, keyed by field name.
pub fn create_coupon(
    conn: &Connection,
    form: &HashMap<String, String>,
) -> Result<(), BTreeMap<String, String>> {
    let mut errors = BTreeMap::new();
    let code = get(form, "code");
    if !rules::code(code) {
        errors.insert("code".to_string(), rules::CODE_MESSAGE.to_string());
    }
    let kind = if get(form, "kind") == "fixed" {
        "fixed"
    } else {
        "percent"
    };
    let (low, high, message) = if kind == "percent" {
        (1, 100, "Enter a percentage from 1 to 100.")
    } else {
        (1, 100_000, "Enter whole currency units from 1 to 100000.")
    };
    let value = rules::whole(get(form, "value"), low, high);
    if value.is_none() {
        errors.insert("value".to_string(), message.to_string());
    }
    let minimum = match get(form, "min_subtotal") {
        "" => Some(0),
        text => rules::price(text),
    };
    if minimum.is_none() {
        errors.insert("min_subtotal".to_string(), rules::PRICE_MESSAGE.to_string());
    }
    let limit = match get(form, "max_redemptions") {
        "" => Some(None),
        text => rules::whole(text, 1, 1_000_000).map(Some),
    };
    if limit.is_none() {
        errors.insert(
            "max_redemptions".to_string(),
            rules::WHOLE_MESSAGE.to_string(),
        );
    }
    let until = get(form, "valid_until");
    let real_date = rules::date_shape(until)
        && conn
            .query_row("SELECT date(?1) = ?1", [until], |r| r.get::<_, bool>(0))
            .unwrap_or(false);
    if !real_date {
        errors.insert("valid_until".to_string(), rules::DATE_MESSAGE.to_string());
    }
    if errors.is_empty()
        && one(conn, "SELECT 1 FROM coupons WHERE code = ?", [code], |_| {
            Ok(())
        })
        .map_err(into_errors)?
        .is_some()
    {
        errors.insert(
            "code".to_string(),
            "A coupon with that code already exists.".to_string(),
        );
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    conn.execute(
        "INSERT INTO coupons (code, kind, value, min_subtotal_cents, members_only, valid_from, valid_until, max_redemptions) VALUES (?, ?, ?, ?, ?, strftime('%Y-%m-%dT%H:%M:%SZ','now'), ?, ?)",
        params![code, kind, value, minimum, form.contains_key("members_only"), format!("{until}T23:59:59Z"), limit.flatten()],
    )
    .map_err(|e| into_errors(e.into()))?;
    Ok(())
}

fn into_errors(error: StoreError) -> BTreeMap<String, String> {
    BTreeMap::from([("code".to_string(), error.message)])
}

/// Publishes the next policy version and makes it the only active one. Existing orders keep the version stored on them.
pub fn publish_policy(
    conn: &Connection,
    form: &HashMap<String, String>,
) -> Result<i64, BTreeMap<String, String>> {
    let mut errors = BTreeMap::new();
    let days = rules::whole(get(form, "window_days"), 1, 365);
    if days.is_none() {
        errors.insert(
            "window_days".to_string(),
            "Enter a number of days from 1 to 365.".to_string(),
        );
    }
    let fee = rules::whole(get(form, "fee_percent"), 0, 100);
    if fee.is_none() {
        errors.insert(
            "fee_percent".to_string(),
            "Enter a percentage from 0 to 100.".to_string(),
        );
    }
    let summary = get(form, "summary");
    if summary.is_empty() {
        errors.insert("summary".to_string(), "Enter a summary.".to_string());
    } else if summary.len() > 200 {
        errors.insert(
            "summary".to_string(),
            "Use at most 200 characters.".to_string(),
        );
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let run = || -> Result<i64, StoreError> {
        let version: i64 = conn.query_row(
            "SELECT COALESCE(MAX(version), 0) + 1 FROM return_policies",
            [],
            |r| r.get(0),
        )?;
        conn.execute("UPDATE return_policies SET active = 0", [])?;
        conn.execute(
            "INSERT INTO return_policies (version, window_days, restocking_fee_percent, active, summary) VALUES (?, ?, ?, 1, ?)",
            params![version, days, fee, summary],
        )?;
        Ok(version)
    };
    run().map_err(|e| BTreeMap::from([("summary".to_string(), e.message)]))
}
