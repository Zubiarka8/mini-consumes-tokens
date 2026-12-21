use crate::db::{StoreError, many, one, random_hex};
use crate::models::{Money, Plan, User};
use crate::rules;
use rusqlite::{Connection, Row, params};

const USER_SELECT: &str = "SELECT u.id, u.email, u.name, u.role, p.code, p.name, p.monthly_fee_cents, p.discount_percent, p.free_shipping
    FROM users u LEFT JOIN plans p ON p.id = u.plan_id";

fn to_user(row: &Row) -> rusqlite::Result<User> {
    let plan = match row.get::<_, Option<String>>(4)? {
        Some(code) => Some(Plan {
            code,
            name: row.get(5)?,
            fee: Money::format(row.get(6)?),
            discount_percent: row.get(7)?,
            free_shipping: row.get::<_, i64>(8)? == 1,
        }),
        None => None,
    };
    Ok(User {
        id: row.get(0)?,
        email: row.get(1)?,
        name: row.get(2)?,
        role: row.get(3)?,
        plan,
    })
}

pub fn find_by_id(conn: &Connection, id: i64) -> Result<Option<User>, StoreError> {
    one(
        conn,
        &format!("{USER_SELECT} WHERE u.id = ?"),
        [id],
        to_user,
    )
}

pub fn find_by_email(conn: &Connection, email: &str) -> Result<Option<User>, StoreError> {
    one(
        conn,
        &format!("{USER_SELECT} WHERE u.email = ?"),
        [email],
        to_user,
    )
}

pub fn register(
    conn: &Connection,
    name: &str,
    email: &str,
    password: &str,
    role: &str,
) -> Result<User, StoreError> {
    if find_by_email(conn, email)?.is_some() {
        return Err(StoreError::field(
            "An account with that email already exists.",
            "email",
        ));
    }
    let hash = rules::hash_password(conn, password)?;
    conn.execute(
        "INSERT INTO users (email, name, password_hash, role) VALUES (?, ?, ?, ?)",
        params![email, name, hash, role],
    )?;
    Ok(find_by_id(conn, conn.last_insert_rowid())?.expect("user just inserted"))
}

/// Unknown account and wrong password give the same message, so the answer never reveals which one failed.
pub fn authenticate(conn: &Connection, email: &str, password: &str) -> Result<User, StoreError> {
    let stored: Option<(i64, String)> = one(
        conn,
        "SELECT id, password_hash FROM users WHERE email = ?",
        [email],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    match stored {
        Some((id, hash)) if rules::verify_password(password, &hash) => {
            Ok(find_by_id(conn, id)?.expect("user exists"))
        }
        _ => Err(StoreError::new(rules::LOGIN_FAILED)),
    }
}

/// Resets a demo account: role, password and plan.
pub fn reset(
    conn: &Connection,
    id: i64,
    role: &str,
    password: &str,
    plan_code: Option<&str>,
) -> Result<(), StoreError> {
    let hash = rules::hash_password(conn, password)?;
    conn.execute(
        "UPDATE users SET role = ?, password_hash = ?, plan_id = (SELECT id FROM plans WHERE code = ?) WHERE id = ?",
        params![role, hash, plan_code, id],
    )?;
    Ok(())
}

pub fn plans(conn: &Connection) -> Result<Vec<Plan>, StoreError> {
    many(
        conn,
        "SELECT code, name, monthly_fee_cents, discount_percent, free_shipping FROM plans ORDER BY monthly_fee_cents",
        [],
        |r| {
            Ok(Plan {
                code: r.get(0)?,
                name: r.get(1)?,
                fee: Money::format(r.get(2)?),
                discount_percent: r.get(3)?,
                free_shipping: r.get::<_, i64>(4)? == 1,
            })
        },
    )
}

/// Simulated payment: any card that is not the decline test card joins the plan.
pub fn join_plan(
    conn: &Connection,
    user_id: i64,
    code: &str,
    card: &str,
) -> Result<(), StoreError> {
    crate::checkout::charge(card)?;
    let changed = conn.execute("UPDATE users SET plan_id = (SELECT id FROM plans WHERE code = ?) WHERE id = ? AND EXISTS (SELECT 1 FROM plans WHERE code = ?)", params![code, user_id, code])?;
    if changed == 0 {
        return Err(StoreError::new("That plan does not exist."));
    }
    Ok(())
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Address {
    pub id: i64,
    pub line1: String,
    pub city: String,
    pub postal_code: String,
    pub is_default: bool,
}

pub fn addresses(conn: &Connection, user_id: i64) -> Result<Vec<Address>, StoreError> {
    many(
        conn,
        "SELECT id, line1, city, postal_code, is_default FROM addresses WHERE user_id = ? ORDER BY id",
        [user_id],
        |r| {
            Ok(Address {
                id: r.get(0)?,
                line1: r.get(1)?,
                city: r.get(2)?,
                postal_code: r.get(3)?,
                is_default: r.get::<_, i64>(4)? == 1,
            })
        },
    )
}

/// The first address of an account becomes its default.
pub fn add_address(
    conn: &Connection,
    user_id: i64,
    line1: &str,
    city: &str,
    postal_code: &str,
) -> Result<(), StoreError> {
    let first = addresses(conn, user_id)?.is_empty();
    conn.execute("INSERT INTO addresses (user_id, line1, city, postal_code, is_default) VALUES (?, ?, ?, ?, ?)", params![user_id, line1, city, postal_code, first])?;
    Ok(())
}

pub fn set_default_address(
    conn: &Connection,
    user_id: i64,
    address_id: i64,
) -> Result<(), StoreError> {
    if one(
        conn,
        "SELECT 1 FROM addresses WHERE id = ? AND user_id = ?",
        [address_id, user_id],
        |_| Ok(()),
    )?
    .is_none()
    {
        return Err(StoreError::new("That address does not exist."));
    }
    conn.execute(
        "UPDATE addresses SET is_default = 0 WHERE user_id = ?",
        [user_id],
    )?;
    conn.execute(
        "UPDATE addresses SET is_default = 1 WHERE id = ?",
        [address_id],
    )?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct Session {
    pub token: String,
    pub user_id: Option<i64>,
    pub csrf: String,
}

pub fn create_session(conn: &Connection, user_id: Option<i64>) -> Result<Session, StoreError> {
    let (token, csrf) = (random_hex(conn, 24)?, random_hex(conn, 16)?);
    conn.execute(
        "INSERT INTO sessions (token, user_id, csrf) VALUES (?, ?, ?)",
        params![token, user_id, csrf],
    )?;
    Ok(Session {
        token,
        user_id,
        csrf,
    })
}

pub fn find_session(conn: &Connection, token: &str) -> Result<Option<Session>, StoreError> {
    one(
        conn,
        "SELECT token, user_id, csrf FROM sessions WHERE token = ?",
        [token],
        |r| {
            Ok(Session {
                token: r.get(0)?,
                user_id: r.get(1)?,
                csrf: r.get(2)?,
            })
        },
    )
}

pub fn delete_session(conn: &Connection, token: &str) -> Result<(), StoreError> {
    conn.execute("DELETE FROM sessions WHERE token = ?", [token])?;
    Ok(())
}

pub fn set_flash(conn: &Connection, token: &str, message: &str) -> Result<(), StoreError> {
    conn.execute(
        "UPDATE sessions SET flash = ? WHERE token = ?",
        params![message, token],
    )?;
    Ok(())
}

pub fn take_flash(conn: &Connection, token: &str) -> Result<Option<String>, StoreError> {
    let flash: Option<String> = one(
        conn,
        "SELECT flash FROM sessions WHERE token = ?",
        [token],
        |r| r.get(0),
    )?
    .flatten();
    if flash.is_some() {
        conn.execute("UPDATE sessions SET flash = NULL WHERE token = ?", [token])?;
    }
    Ok(flash)
}

/// Changes the password after checking the current one; the user's other sessions end.
pub fn change_password(
    conn: &Connection,
    user_id: i64,
    keep_session: &str,
    current: &str,
    new: &str,
) -> Result<(), StoreError> {
    let stored: String = conn.query_row(
        "SELECT password_hash FROM users WHERE id = ?",
        [user_id],
        |r| r.get(0),
    )?;
    if !rules::verify_password(current, &stored) {
        return Err(StoreError::field(
            "Your current password is incorrect.",
            "current",
        ));
    }
    let hash = rules::hash_password(conn, new)?;
    conn.execute(
        "UPDATE users SET password_hash = ? WHERE id = ?",
        params![hash, user_id],
    )?;
    conn.execute(
        "DELETE FROM sessions WHERE user_id = ? AND token != ?",
        params![user_id, keep_session],
    )?;
    Ok(())
}
