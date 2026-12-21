use crate::db::{StoreError, many, one};
use crate::inventory;
use crate::models::{Money, Order, OrderLine, TrackingEvent, status};
use rusqlite::{Connection, params};

pub fn record_event(
    conn: &Connection,
    order_id: i64,
    state: &str,
    note: &str,
) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO tracking_events (order_id, status, note) VALUES (?, ?, ?)",
        params![order_id, state, note],
    )?;
    Ok(())
}

pub fn find(conn: &Connection, id: i64) -> Result<Option<Order>, StoreError> {
    Ok(load(conn, "WHERE id = ?", params![id])?.into_iter().next())
}

pub fn for_user(conn: &Connection, user_id: i64) -> Result<Vec<Order>, StoreError> {
    load(conn, "WHERE user_id = ? ORDER BY id DESC", params![user_id])
}

/// Staff search: an order number or a status.
pub fn search(conn: &Connection, q: &str, state: &str) -> Result<Vec<Order>, StoreError> {
    load(
        conn,
        "WHERE (?1 = '' OR CAST(id AS TEXT) = ?1) AND (?2 = '' OR status = ?2) ORDER BY id DESC",
        params![q.trim(), state],
    )
}

fn load(
    conn: &Connection,
    filter: &str,
    args: impl rusqlite::Params,
) -> Result<Vec<Order>, StoreError> {
    let orders = many(
        conn,
        &format!(
            "SELECT id, user_id, status, subtotal_cents, discount_cents, shipping_cents, total_cents, refunded_cents, policy_version, delivered_at, tracking_number, created_at FROM orders {filter}"
        ),
        args,
        |r| {
            let (total, refunded): (i64, i64) = (r.get(6)?, r.get(7)?);
            Ok(Order {
                id: r.get(0)?,
                user_id: r.get(1)?,
                status: r.get(2)?,
                subtotal_cents: r.get(3)?,
                discount_cents: r.get(4)?,
                shipping_cents: r.get(5)?,
                total_cents: total,
                refunded_cents: refunded,
                total: Money::format(total),
                refunded: Money::format(refunded),
                policy_version: r.get(8)?,
                delivered_at: r.get(9)?,
                tracking_number: r.get(10)?,
                created_at: r.get(11)?,
                lines: Vec::new(),
                events: Vec::new(),
            })
        },
    )?;
    let mut full = Vec::new();
    for mut order in orders {
        order.lines = many(
            conn,
            "SELECT id, product_id, product_name, unit_price_cents, quantity, returned_quantity FROM order_lines WHERE order_id = ? ORDER BY id",
            [order.id],
            |r| {
                let (quantity, returned): (i64, i64) = (r.get(4)?, r.get(5)?);
                Ok(OrderLine {
                    id: r.get(0)?,
                    product_id: r.get(1)?,
                    product_name: r.get(2)?,
                    unit_price_cents: r.get(3)?,
                    quantity,
                    returned_quantity: returned,
                    returnable: quantity - returned,
                })
            },
        )?;
        order.events = many(
            conn,
            "SELECT status, note, occurred_at FROM tracking_events WHERE order_id = ? ORDER BY id",
            [order.id],
            |r| {
                Ok(TrackingEvent {
                    status: r.get(0)?,
                    note: r.get(1)?,
                    occurred_at: r.get(2)?,
                })
            },
        )?;
        full.push(order);
    }
    Ok(full)
}

/// Cancellation is allowed only before dispatch; it releases stock and refunds in full.
pub fn cancel(conn: &Connection, order_id: i64) -> Result<(), StoreError> {
    let order =
        find(conn, order_id)?.ok_or_else(|| StoreError::new("That order does not exist."))?;
    if order.status != status::PENDING && order.status != status::PACKED {
        return Err(StoreError::new(
            "Only orders that have not shipped can be cancelled.",
        ));
    }
    let mut lines = order.lines.clone();
    lines.sort_by_key(|l| l.product_id);
    for line in lines {
        inventory::adjust(
            conn,
            line.product_id,
            line.quantity,
            "cancellation",
            &format!("order {order_id}"),
        )?;
    }
    conn.execute(
        "UPDATE orders SET status = ?, refunded_cents = total_cents WHERE id = ?",
        params![status::CANCELLED, order_id],
    )?;
    record_event(
        conn,
        order_id,
        status::CANCELLED,
        "Order cancelled and refunded in full",
    )
}

/// pending -> packed -> in transit -> delivered; any other move is rejected.
pub fn advance(conn: &Connection, order_id: i64) -> Result<String, StoreError> {
    let order =
        find(conn, order_id)?.ok_or_else(|| StoreError::new("That order does not exist."))?;
    let next = match order.status.as_str() {
        status::PENDING => status::PACKED,
        status::PACKED => status::IN_TRANSIT,
        status::IN_TRANSIT => status::DELIVERED,
        other => {
            return Err(StoreError::new(format!(
                "A {} order cannot move on.",
                other.to_lowercase()
            )));
        }
    };
    conn.execute(
        "UPDATE orders SET status = ?1 WHERE id = ?2",
        params![next, order_id],
    )?;
    if next == status::IN_TRANSIT {
        conn.execute(
            "UPDATE orders SET tracking_number = printf('TRK-%06d', id) WHERE id = ?",
            [order_id],
        )?;
    }
    if next == status::DELIVERED {
        conn.execute(
            "UPDATE orders SET delivered_at = strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE id = ?",
            [order_id],
        )?;
    }
    record_event(conn, order_id, next, &format!("Order is now: {next}"))?;
    Ok(next.to_string())
}

/// True while the local confirmation email of an order has not been written.
pub fn confirmation_pending(conn: &Connection, order_id: i64) -> Result<bool, StoreError> {
    Ok(one(
        conn,
        "SELECT 1 FROM pending_confirmations WHERE order_id = ?",
        [order_id],
        |_| Ok(()),
    )?
    .is_some())
}

pub fn owner_of(conn: &Connection, order_id: i64) -> Result<Option<i64>, StoreError> {
    one(
        conn,
        "SELECT user_id FROM orders WHERE id = ?",
        [order_id],
        |r| r.get(0),
    )
}
