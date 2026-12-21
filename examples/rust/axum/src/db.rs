use rusqlite::{Connection, OptionalExtension, Params, Row};
use std::fmt;
use std::sync::{Mutex, MutexGuard};

/// A rejected request: a message for the user and, when one field is at fault, that field's name.
#[derive(Debug, Clone, PartialEq)]
pub struct StoreError {
    pub message: String,
    pub field: Option<String>,
}

impl StoreError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            field: None,
        }
    }

    pub fn field(message: impl Into<String>, field: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            field: Some(field.into()),
        }
    }
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for StoreError {}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        eprintln!("database error: {error}");
        Self::new("Something went wrong on our side. Please try again.")
    }
}

const MIGRATIONS: &[&str] = &[include_str!("../migrations/001_storefront.sql")];

/// One SQLite connection behind a mutex. Several `Db` handles may open the same file.
pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    pub fn open(path: &str) -> Result<Db, StoreError> {
        let conn = Connection::open(path)?;
        conn.busy_timeout(std::time::Duration::from_secs(10))?;
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;
        let db = Db {
            conn: Mutex::new(conn),
        };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> Result<(), StoreError> {
        let conn = self.lock();
        let applied: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        for (index, script) in MIGRATIONS.iter().enumerate().skip(applied as usize) {
            conn.execute_batch(&format!(
                "BEGIN IMMEDIATE; {script}; PRAGMA user_version = {}; COMMIT;",
                index + 1
            ))?;
        }
        Ok(())
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        self.conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn with<T>(
        &self,
        f: impl FnOnce(&Connection) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        f(&self.lock())
    }

    /// Runs `f` in one write transaction; an `Err` rolls every change back.
    pub fn tx<T>(
        &self,
        f: impl FnOnce(&Connection) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let conn = self.lock();
        conn.execute_batch("BEGIN IMMEDIATE")?;
        match f(&conn) {
            Ok(value) => {
                conn.execute_batch("COMMIT")?;
                Ok(value)
            }
            Err(error) => {
                let _ = conn.execute_batch("ROLLBACK");
                Err(error)
            }
        }
    }
}

pub fn one<T>(
    conn: &Connection,
    sql: &str,
    params: impl Params,
    f: impl FnOnce(&Row) -> rusqlite::Result<T>,
) -> Result<Option<T>, StoreError> {
    Ok(conn.query_row(sql, params, f).optional()?)
}

pub fn many<T>(
    conn: &Connection,
    sql: &str,
    params: impl Params,
    f: impl FnMut(&Row) -> rusqlite::Result<T>,
) -> Result<Vec<T>, StoreError> {
    let mut statement = conn.prepare(sql)?;
    let rows = statement.query_map(params, f)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn random_hex(conn: &Connection, bytes: i64) -> Result<String, StoreError> {
    Ok(conn.query_row("SELECT lower(hex(randomblob(?)))", [bytes], |r| r.get(0))?)
}
