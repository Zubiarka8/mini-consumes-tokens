use crate::db::{Db, StoreError, one};
use crate::models::{User, status};
use crate::{accounts, cart, inventory, orders, pricing};
use rusqlite::{Connection, params};

pub const DECLINED_CARD: &str = "4000000000000002";

/// Simulated payment gateway: one test card is always declined.
pub fn charge(card: &str) -> Result<(), StoreError> {
    if card.replace(' ', "") == DECLINED_CARD {
        return Err(StoreError::field("Your card was declined.", "card"));
    }
    Ok(())
}

/// One transaction: stock rows are locked in product order, stock is reserved and the card is charged last, so a decline rolls everything back.
/// A retry with the same key by the same customer returns the first order without a second charge.
pub fn place_order(
    db: &Db,
    user: &User,
    address_id: i64,
    card: &str,
    key: &str,
    coupon: &str,
) -> Result<i64, StoreError> {
    db.tx(|conn| place_in(conn, user, address_id, card, key, coupon))
}

pub fn place_in(
    conn: &Connection,
    user: &User,
    address_id: i64,
    card: &str,
    key: &str,
    coupon: &str,
) -> Result<i64, StoreError> {
    if let Some(id) = one(
        conn,
        "SELECT id FROM orders WHERE user_id = ? AND idempotency_key = ?",
        params![user.id, key],
        |r| r.get(0),
    )? {
        return Ok(id);
    }
    if !accounts::addresses(conn, user.id)?
        .iter()
        .any(|a| a.id == address_id)
    {
        return Err(StoreError::field(
            "Choose one of your own addresses.",
            "address",
        ));
    }
    let owner = cart::user_owner(user.id);
    let lines = cart::lines(conn, &owner)?;
    if lines.is_empty() {
        return Err(StoreError::new("Your cart is empty."));
    }
    let quote = pricing::quote(conn, Some(user), &lines, coupon)?;
    for line in &lines {
        if line.members_only && !user.is_member() {
            return Err(StoreError::new(format!(
                "{} is for members only.",
                line.name
            )));
        }
    }
    let policy: i64 = conn.query_row(
        "SELECT version FROM return_policies WHERE active = 1",
        [],
        |r| r.get(0),
    )?;
    conn.execute(
        "INSERT INTO orders (user_id, idempotency_key, status, subtotal_cents, discount_cents, shipping_cents, total_cents, policy_version) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        params![user.id, key, status::PENDING, quote.subtotal_cents, quote.discount_cents(), quote.shipping_cents, quote.total_cents(), policy],
    )?;
    let order_id = conn.last_insert_rowid();
    for line in &lines {
        inventory::adjust(
            conn,
            line.product_id,
            -line.quantity,
            "sale",
            &format!("order {order_id}"),
        )?;
        conn.execute(
            "INSERT INTO order_lines (order_id, product_id, product_name, unit_price_cents, quantity) VALUES (?, ?, ?, ?, ?)",
            params![order_id, line.product_id, line.name, line.unit_price_cents, line.quantity],
        )?;
    }
    if let Some(coupon_id) = quote.coupon_id {
        let used = conn.execute("UPDATE coupons SET redemptions = redemptions + 1 WHERE id = ? AND (max_redemptions IS NULL OR redemptions < max_redemptions)", [coupon_id])?;
        if used == 0 {
            return Err(StoreError::field(
                "That coupon has reached its usage limit.",
                "coupon",
            ));
        }
        conn.execute(
            "INSERT INTO coupon_uses (coupon_id, user_id) VALUES (?, ?)",
            [coupon_id, user.id],
        )?;
    }
    orders::record_event(conn, order_id, status::PENDING, "Order placed")?;
    // Same transaction as the purchase: a crash after the commit still leaves the retry record.
    crate::confirmation::enqueue(conn, order_id, &user.email)?;
    cart::clear(conn, &owner)?;
    charge(card)?;
    Ok(order_id)
}
