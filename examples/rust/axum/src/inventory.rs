use crate::db::{StoreError, many, one};
use rusqlite::{Connection, params};

/// Every stock change goes through here: it never lets stock go negative and records a movement.
pub fn adjust(
    conn: &Connection,
    product_id: i64,
    delta: i64,
    reason: &str,
    reference: &str,
) -> Result<(), StoreError> {
    let changed = conn.execute(
        "UPDATE products SET stock = stock + ?1 WHERE id = ?2 AND stock + ?1 >= 0",
        params![delta, product_id],
    )?;
    if changed == 0 {
        let name: Option<String> = one(
            conn,
            "SELECT name FROM products WHERE id = ?",
            [product_id],
            |r| r.get(0),
        )?;
        return Err(match name {
            Some(name) => StoreError::new(format!("Not enough stock for {name}.")),
            None => StoreError::new("That product does not exist."),
        });
    }
    conn.execute(
        "INSERT INTO stock_movements (product_id, delta, reason, reference) VALUES (?, ?, ?, ?)",
        params![product_id, delta, reason, reference],
    )?;
    Ok(())
}

pub fn restock(conn: &Connection, product_id: i64, quantity: i64) -> Result<(), StoreError> {
    adjust(conn, product_id, quantity, "restock", "admin")
}

pub fn movements(conn: &Connection, product_id: i64) -> Result<Vec<(i64, String)>, StoreError> {
    many(
        conn,
        "SELECT delta, reason FROM stock_movements WHERE product_id = ? ORDER BY id",
        [product_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
}
