use crate::db::{StoreError, one};
use crate::models::{CartLine, Money, User};
use rusqlite::{Connection, Row};

pub const SHIPPING_CENTS: i64 = 500;

#[derive(Debug, Clone, serde::Serialize)]
pub struct Quote {
    pub subtotal_cents: i64,
    pub member_discount_cents: i64,
    pub coupon_discount_cents: i64,
    pub shipping_cents: i64,
    pub coupon_id: Option<i64>,
}

impl Quote {
    pub fn discount_cents(&self) -> i64 {
        self.member_discount_cents + self.coupon_discount_cents
    }

    pub fn total_cents(&self) -> i64 {
        self.subtotal_cents - self.discount_cents() + self.shipping_cents
    }

    pub fn summary(&self) -> serde_json::Value {
        serde_json::json!({
            "subtotal": Money::format(self.subtotal_cents),
            "member_discount": Money::format(self.member_discount_cents),
            "coupon_discount": Money::format(self.coupon_discount_cents),
            "shipping": Money::format(self.shipping_cents),
            "total": Money::format(self.total_cents()),
        })
    }
}

struct Coupon {
    id: i64,
    percent: bool,
    value: i64,
    min_subtotal_cents: i64,
    members_only: bool,
    valid_from: String,
    valid_until: String,
    max_redemptions: Option<i64>,
    redemptions: i64,
}

fn to_coupon(r: &Row) -> rusqlite::Result<Coupon> {
    Ok(Coupon {
        id: r.get(0)?,
        percent: r.get::<_, String>(1)? == "percent",
        value: r.get(2)?,
        min_subtotal_cents: r.get(3)?,
        members_only: r.get::<_, i64>(4)? == 1,
        valid_from: r.get(5)?,
        valid_until: r.get(6)?,
        max_redemptions: r.get(7)?,
        redemptions: r.get(8)?,
    })
}

pub fn quote(
    conn: &Connection,
    user: Option<&User>,
    lines: &[CartLine],
    coupon_code: &str,
) -> Result<Quote, StoreError> {
    let subtotal: i64 = lines.iter().map(|l| l.total_cents).sum();
    let member_discount = user
        .and_then(|u| u.plan.as_ref())
        .map_or(0, |plan| subtotal * plan.discount_percent / 100);
    let (mut coupon_id, mut coupon_discount) = (None, 0);
    if !coupon_code.trim().is_empty() {
        let coupon = validate_coupon(conn, user, coupon_code.trim(), subtotal)?;
        let basis = subtotal - member_discount;
        coupon_discount = if coupon.percent {
            basis * coupon.value / 100
        } else {
            basis.min(coupon.value * 100)
        };
        coupon_id = Some(coupon.id);
    }
    let free = user
        .and_then(|u| u.plan.as_ref())
        .is_some_and(|p| p.free_shipping);
    let shipping = if lines.is_empty() || free {
        0
    } else {
        SHIPPING_CENTS
    };
    Ok(Quote {
        subtotal_cents: subtotal,
        member_discount_cents: member_discount,
        coupon_discount_cents: coupon_discount,
        shipping_cents: shipping,
        coupon_id,
    })
}

/// Each rejection has its own message, reported against the coupon field.
fn validate_coupon(
    conn: &Connection,
    user: Option<&User>,
    code: &str,
    subtotal: i64,
) -> Result<Coupon, StoreError> {
    let reject = |message: String| StoreError::field(message, "coupon");
    let user = user.ok_or_else(|| reject("Log in to use a coupon.".into()))?;
    let coupon = one(
        conn,
        "SELECT id, kind, value, min_subtotal_cents, members_only, valid_from, valid_until, max_redemptions, redemptions FROM coupons WHERE code = ?",
        [code],
        to_coupon,
    )?
    .ok_or_else(|| reject("That coupon code does not exist.".into()))?;
    let now: String = conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ','now')", [], |r| {
        r.get(0)
    })?;
    if now < coupon.valid_from {
        return Err(reject("That coupon is not active yet.".into()));
    }
    if now > coupon.valid_until {
        return Err(reject("That coupon has expired.".into()));
    }
    if coupon.members_only && !user.is_member() {
        return Err(reject("That coupon is for members only.".into()));
    }
    if subtotal < coupon.min_subtotal_cents {
        return Err(reject(format!(
            "Spend at least {} to use that coupon.",
            Money::format(coupon.min_subtotal_cents)
        )));
    }
    if coupon
        .max_redemptions
        .is_some_and(|max| coupon.redemptions >= max)
    {
        return Err(reject("That coupon has reached its usage limit.".into()));
    }
    if one(
        conn,
        "SELECT 1 FROM coupon_uses WHERE coupon_id = ? AND user_id = ?",
        [coupon.id, user.id],
        |_| Ok(()),
    )?
    .is_some()
    {
        return Err(reject("You have already used that coupon.".into()));
    }
    Ok(coupon)
}
