use crate::db::{StoreError, many, one};
use crate::models::{Money, ReturnLine, ReturnRequest, status};
use crate::{inventory, orders};
use rusqlite::{Connection, params};
use std::collections::HashMap;

pub fn pending(conn: &Connection) -> Result<Vec<ReturnRequest>, StoreError> {
    load(conn, "WHERE status = ?", params![status::REQUESTED])
}

pub fn for_order(conn: &Connection, order_id: i64) -> Result<Vec<ReturnRequest>, StoreError> {
    load(conn, "WHERE order_id = ?", params![order_id])
}

/// Partial return per line, after delivery and inside the window of the policy version stored on the order.
pub fn request(
    conn: &Connection,
    order_id: i64,
    quantities: &HashMap<i64, i64>,
) -> Result<ReturnRequest, StoreError> {
    let order = orders::find(conn, order_id)?
        .ok_or_else(|| StoreError::new("That order does not exist."))?;
    if order.status != status::DELIVERED {
        return Err(StoreError::new("Only delivered orders can be returned."));
    }
    let (days, fee_percent): (i64, i64) = conn.query_row(
        "SELECT window_days, restocking_fee_percent FROM return_policies WHERE version = ?",
        [order.policy_version],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let closed: bool = conn.query_row(
        "SELECT ?1 < strftime('%Y-%m-%dT%H:%M:%SZ','now', '-' || ?2 || ' days')",
        params![order.delivered_at, days],
        |r| r.get(0),
    )?;
    if closed {
        return Err(StoreError::new(format!(
            "The {days}-day return window has closed."
        )));
    }
    let (mut goods, mut chosen) = (0, Vec::new());
    for line in &order.lines {
        let quantity = quantities.get(&line.id).copied().unwrap_or(0);
        if quantity > line.returnable {
            return Err(StoreError::field(
                format!(
                    "You can return at most {} of {}.",
                    line.returnable, line.product_name
                ),
                format!("qty-{}", line.id),
            ));
        }
        if quantity > 0 {
            chosen.push((line.id, quantity));
            goods += line.unit_price_cents * quantity;
        }
    }
    if chosen.is_empty() {
        let first = order
            .lines
            .iter()
            .find(|l| l.returnable > 0)
            .map(|l| format!("qty-{}", l.id));
        return Err(StoreError {
            message: "Choose at least one item to return.".into(),
            field: first,
            internal: false,
        });
    }
    // Pro rata to discounts: the share of what was actually paid for those goods, minus the restocking fee.
    let paid_share = goods * (order.subtotal_cents - order.discount_cents) / order.subtotal_cents;
    let refund = paid_share - paid_share * fee_percent / 100;
    conn.execute(
        "INSERT INTO return_requests (order_id, status, refund_cents) VALUES (?, ?, ?)",
        params![order_id, status::REQUESTED, refund],
    )?;
    let id = conn.last_insert_rowid();
    for (line_id, quantity) in chosen {
        conn.execute("INSERT INTO return_lines (return_request_id, order_line_id, quantity) VALUES (?, ?, ?)", params![id, line_id, quantity])?;
        conn.execute(
            "UPDATE order_lines SET returned_quantity = returned_quantity + ? WHERE id = ?",
            params![quantity, line_id],
        )?;
    }
    find(conn, id)
}

/// Never refunds more than was paid; approval restocks.
pub fn approve(conn: &Connection, request_id: i64) -> Result<ReturnRequest, StoreError> {
    let request = pending_request(conn, request_id)?;
    let order = orders::find(conn, request.order_id)?.expect("order of a return exists");
    let refund = request
        .refund_cents
        .min(order.total_cents - order.refunded_cents);
    conn.execute(
        "UPDATE orders SET refunded_cents = refunded_cents + ? WHERE id = ?",
        params![refund, order.id],
    )?;
    conn.execute(
        "UPDATE return_requests SET status = ?, refund_cents = ? WHERE id = ?",
        params![status::APPROVED, refund, request_id],
    )?;
    let mut lines = request.lines.clone();
    lines.sort_by_key(|l| l.product_id);
    for line in lines {
        inventory::adjust(
            conn,
            line.product_id,
            line.quantity,
            "return",
            &format!("return {request_id}"),
        )?;
    }
    find(conn, request_id)
}

pub fn reject(conn: &Connection, request_id: i64) -> Result<ReturnRequest, StoreError> {
    let request = pending_request(conn, request_id)?;
    for line in &request.lines {
        conn.execute(
            "UPDATE order_lines SET returned_quantity = returned_quantity - ? WHERE id = ?",
            params![line.quantity, line.order_line_id],
        )?;
    }
    conn.execute(
        "UPDATE return_requests SET status = ? WHERE id = ?",
        params![status::REJECTED, request_id],
    )?;
    find(conn, request_id)
}

fn find(conn: &Connection, id: i64) -> Result<ReturnRequest, StoreError> {
    Ok(load(conn, "WHERE id = ?", params![id])?.remove(0))
}

fn pending_request(conn: &Connection, id: i64) -> Result<ReturnRequest, StoreError> {
    let request = load(conn, "WHERE id = ?", params![id])?
        .into_iter()
        .next()
        .ok_or_else(|| StoreError::new("That return request does not exist."))?;
    if request.status != status::REQUESTED {
        return Err(StoreError::new("That return has already been decided."));
    }
    Ok(request)
}

fn load(
    conn: &Connection,
    filter: &str,
    args: impl rusqlite::Params,
) -> Result<Vec<ReturnRequest>, StoreError> {
    let mut requests = many(
        conn,
        &format!(
            "SELECT id, order_id, status, refund_cents FROM return_requests {filter} ORDER BY id"
        ),
        args,
        |r| {
            let refund: i64 = r.get(3)?;
            Ok(ReturnRequest {
                id: r.get(0)?,
                order_id: r.get(1)?,
                status: r.get(2)?,
                refund_cents: refund,
                refund: Money::format(refund),
                lines: Vec::new(),
            })
        },
    )?;
    for request in &mut requests {
        request.lines = many(
            conn,
            "SELECT l.order_line_id, o.product_id, o.product_name, l.quantity FROM return_lines l JOIN order_lines o ON o.id = l.order_line_id WHERE l.return_request_id = ? ORDER BY l.id",
            [request.id],
            |r| {
                Ok(ReturnLine {
                    order_line_id: r.get(0)?,
                    product_id: r.get(1)?,
                    product_name: r.get(2)?,
                    quantity: r.get(3)?,
                })
            },
        )?;
    }
    Ok(requests)
}

pub fn exists(conn: &Connection, id: i64) -> Result<bool, StoreError> {
    Ok(one(
        conn,
        "SELECT 1 FROM return_requests WHERE id = ?",
        [id],
        |_| Ok(()),
    )?
    .is_some())
}
