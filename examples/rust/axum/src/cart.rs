use crate::db::{StoreError, many, one};
use crate::models::{CartLine, Money, User};
use rusqlite::{Connection, params};

pub fn user_owner(user_id: i64) -> String {
    format!("u:{user_id}")
}

pub fn guest_owner(token: &str) -> String {
    format!("g:{token}")
}

pub fn lines(conn: &Connection, owner: &str) -> Result<Vec<CartLine>, StoreError> {
    many(
        conn,
        "SELECT p.id, p.name, p.slug, p.price_cents, c.quantity, p.stock, p.members_only FROM cart_items c JOIN products p ON p.id = c.product_id WHERE c.owner = ? ORDER BY p.id",
        [owner],
        |r| {
            let (unit, quantity): (i64, i64) = (r.get(3)?, r.get(4)?);
            Ok(CartLine {
                product_id: r.get(0)?,
                name: r.get(1)?,
                slug: r.get(2)?,
                unit_price_cents: unit,
                unit_price: Money::format(unit),
                quantity,
                stock: r.get(5)?,
                members_only: r.get::<_, i64>(6)? == 1,
                total_cents: unit * quantity,
                total: Money::format(unit * quantity),
            })
        },
    )
}

pub fn count(conn: &Connection, owner: &str) -> Result<i64, StoreError> {
    Ok(conn.query_row(
        "SELECT COALESCE(SUM(quantity), 0) FROM cart_items WHERE owner = ?",
        [owner],
        |r| r.get(0),
    )?)
}

fn stock_and_members_only(
    conn: &Connection,
    product_id: i64,
) -> Result<(String, i64, bool), StoreError> {
    one(
        conn,
        "SELECT name, stock, members_only FROM products WHERE id = ?",
        [product_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)? == 1)),
    )?
    .ok_or_else(|| StoreError::new("That product does not exist."))
}

fn field(product_id: i64) -> String {
    format!("qty-{product_id}")
}

/// Adds to the cart with the stock and members-only checks; the error names the quantity field.
pub fn add(
    conn: &Connection,
    owner: &str,
    user: Option<&User>,
    product_id: i64,
    quantity: i64,
) -> Result<(), StoreError> {
    let (name, stock, members_only) = stock_and_members_only(conn, product_id)?;
    if members_only && !user.is_some_and(User::is_member) {
        return Err(StoreError::field(
            format!("{name} is for members only."),
            field(product_id),
        ));
    }
    let held: i64 = one(
        conn,
        "SELECT quantity FROM cart_items WHERE owner = ? AND product_id = ?",
        params![owner, product_id],
        |r| r.get(0),
    )?
    .unwrap_or(0);
    if held + quantity > stock {
        let message = if stock == 0 {
            format!("{name} is out of stock.")
        } else {
            format!("Only {stock} of {name} in stock ({held} already in your cart).")
        };
        return Err(StoreError::field(message, field(product_id)));
    }
    conn.execute(
        "INSERT INTO cart_items (owner, product_id, quantity) VALUES (?1, ?2, ?3) ON CONFLICT (owner, product_id) DO UPDATE SET quantity = quantity + ?3",
        params![owner, product_id, quantity],
    )?;
    Ok(())
}

/// Sets a quantity; zero removes the line.
pub fn set_quantity(
    conn: &Connection,
    owner: &str,
    product_id: i64,
    quantity: i64,
) -> Result<(), StoreError> {
    if quantity == 0 {
        return remove(conn, owner, product_id);
    }
    let (name, stock, _) = stock_and_members_only(conn, product_id)?;
    if quantity > stock {
        return Err(StoreError::field(
            format!("Only {stock} of {name} in stock."),
            field(product_id),
        ));
    }
    conn.execute(
        "UPDATE cart_items SET quantity = ? WHERE owner = ? AND product_id = ?",
        params![quantity, owner, product_id],
    )?;
    Ok(())
}

pub fn remove(conn: &Connection, owner: &str, product_id: i64) -> Result<(), StoreError> {
    conn.execute(
        "DELETE FROM cart_items WHERE owner = ? AND product_id = ?",
        params![owner, product_id],
    )?;
    Ok(())
}

pub fn clear(conn: &Connection, owner: &str) -> Result<(), StoreError> {
    conn.execute("DELETE FROM cart_items WHERE owner = ?", [owner])?;
    Ok(())
}

/// Moves a guest cart into an account cart, capped at stock, in the caller's transaction.
pub fn merge(conn: &Connection, guest: &str, account: &str) -> Result<(), StoreError> {
    for line in lines(conn, guest)? {
        let held: i64 = one(
            conn,
            "SELECT quantity FROM cart_items WHERE owner = ? AND product_id = ?",
            params![account, line.product_id],
            |r| r.get(0),
        )?
        .unwrap_or(0);
        let merged = (held + line.quantity).min(line.stock).min(99);
        if merged > 0 {
            conn.execute(
                "INSERT INTO cart_items (owner, product_id, quantity) VALUES (?1, ?2, ?3) ON CONFLICT (owner, product_id) DO UPDATE SET quantity = ?3",
                params![account, line.product_id, merged],
            )?;
        }
    }
    // Reconcile the whole account cart with current stock, including lines the guest cart did not touch.
    conn.execute(
        "DELETE FROM cart_items WHERE owner = ?1 AND product_id IN (SELECT id FROM products WHERE stock <= 0)",
        [account],
    )?;
    conn.execute(
        "UPDATE cart_items SET quantity = (SELECT stock FROM products p WHERE p.id = product_id)
         WHERE owner = ?1 AND quantity > (SELECT stock FROM products p WHERE p.id = product_id)",
        [account],
    )?;
    clear(conn, guest)
}
