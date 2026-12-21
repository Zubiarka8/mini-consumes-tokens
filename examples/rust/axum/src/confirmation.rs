//! Local confirmation mail, delivered after the purchase commits.
//!
//! The retry record (`pending_confirmations`) is written in the purchase transaction itself, so a crash right after the commit still leaves
//! a durable record. The file is published atomically (temporary file in the same directory, `fsync`, `rename`, directory `fsync`) and a
//! file only counts as delivered when its content is exactly the expected message, so a torn or foreign file is repaired, never trusted.
//! Delivery is idempotent: it can run again on a checkout retry, on startup (`recover`) or concurrently, and it never touches orders,
//! payments or stock.
use crate::db::{Db, StoreError};
use rusqlite::{Connection, params};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub const QUEUED: &str = "awaiting delivery";

static COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn body(order_id: i64, to: &str) -> String {
    format!("To: {to}\nSubject: Order {order_id} confirmed\n\nThank you for your order.\n")
}

/// Queues the confirmation inside the caller's transaction.
pub fn enqueue(conn: &Connection, order_id: i64, to: &str) -> Result<(), StoreError> {
    conn.execute(
        "INSERT OR IGNORE INTO pending_confirmations (order_id, email, error) VALUES (?, ?, ?)",
        params![order_id, to, QUEUED],
    )?;
    Ok(())
}

pub fn clear(conn: &Connection, order_id: i64) -> Result<(), StoreError> {
    conn.execute(
        "DELETE FROM pending_confirmations WHERE order_id = ?",
        [order_id],
    )?;
    Ok(())
}

#[cfg(unix)]
fn sync_dir(dir: &Path) -> io::Result<()> {
    File::open(dir)?.sync_all()
}

#[cfg(not(unix))]
fn sync_dir(_dir: &Path) -> io::Result<()> {
    Ok(())
}

/// Makes `order-<id>.txt` hold exactly `expected`: a missing, torn or foreign file is replaced atomically.
/// A file that already matches is not trusted as durable: an earlier attempt may have renamed it and then failed to sync the directory,
/// so its data and its directory entry are synced again, and only a successful sync reports success.
pub fn publish(dir: &Path, order_id: i64, expected: &str) -> io::Result<()> {
    publish_with(dir, order_id, expected, &sync_dir)
}

/// `publish` with the directory sync injected, so tests can fail it.
pub fn publish_with(
    dir: &Path,
    order_id: i64,
    expected: &str,
    sync: &dyn Fn(&Path) -> io::Result<()>,
) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let path = dir.join(format!("order-{order_id}.txt"));
    if fs::read_to_string(&path).is_ok_and(|content| content == expected) {
        File::open(&path)?.sync_all()?;
        return sync(dir);
    }
    let unique = (
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed),
    );
    let temporary = dir.join(format!(
        ".order-{order_id}.{}-{}-{}.tmp",
        unique.0, unique.1, unique.2
    ));
    let result = (|| {
        let mut file = File::create_new(&temporary)?;
        file.write_all(expected.as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, &path)?;
        sync(dir)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// Delivers one confirmation and reconciles its pending row. `Err` carries the file problem; the order is never affected.
/// If the file is complete but the row cannot be cleared, the row stays and the next retry or restart clears it.
pub fn deliver(db: &Db, dir: &Path, order_id: i64, to: &str) -> Result<(), String> {
    deliver_with(db, dir, order_id, to, &sync_dir)
}

/// `deliver` with the directory sync injected. The pending row is deleted only after a publication that includes a successful sync.
pub fn deliver_with(
    db: &Db,
    dir: &Path,
    order_id: i64,
    to: &str,
    sync: &dyn Fn(&Path) -> io::Result<()>,
) -> Result<(), String> {
    match publish_with(dir, order_id, &body(order_id, to), sync) {
        Ok(()) => {
            if let Err(error) = db.with(|c| clear(c, order_id)) {
                eprintln!(
                    "confirmation of order {order_id} is saved but its pending record could not be cleared ({error}); the next retry or restart reconciles it"
                );
            }
            Ok(())
        }
        Err(error) => {
            let message = error.to_string();
            let recorded = db.with(|c| {
                c.execute(
                    "INSERT INTO pending_confirmations (order_id, email, error) VALUES (?1, ?2, ?3) ON CONFLICT (order_id) DO UPDATE SET error = excluded.error",
                    params![order_id, to, message],
                )?;
                Ok(())
            });
            eprintln!(
                "order {order_id} committed, but its confirmation could not be published in {}: {message} (retry record kept: {})",
                dir.display(),
                recorded.is_ok()
            );
            Err(message)
        }
    }
}

/// Retries every pending confirmation, for example at startup. Returns (delivered, still failing).
pub fn recover(db: &Db, dir: &Path) -> (usize, usize) {
    let pending = db.with(|c| {
        crate::db::many(
            c,
            "SELECT order_id, email FROM pending_confirmations ORDER BY order_id",
            [],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)),
        )
    });
    let Ok(pending) = pending else {
        eprintln!("pending confirmations could not be read");
        return (0, 0);
    };
    let mut counts = (0, 0);
    for (order_id, email) in pending {
        match deliver(db, dir, order_id, &email) {
            Ok(()) => counts.0 += 1,
            Err(_) => counts.1 += 1,
        }
    }
    counts
}
