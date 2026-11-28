//! Storage cleanup for a project's `.mct-index/` folder (roadmap item 35).
//!
//! [`clean`] only reports unless `apply` is set. Applying takes the index's
//! maintainer lease and then exclusive database access, so a running MCP
//! server, dashboard or other maintainer makes the cleanup stop rather than
//! race it. Lock files are never removed: they belong to the cross-process
//! protocol in [`crate::coordination`]. Nothing outside `.mct-index/` is
//! touched, and symbolic links are removed as links, never followed.

use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::{
    coordination::{DatabaseAccess, Guard, DEFAULT_TIMEOUT},
    IndexError, Result,
};

const INDEX_DIR: &str = ".mct-index";
const DATABASE: &str = "index.sqlite3";
const WAL: &str = "index.sqlite3-wal";
const VAULT: &str = "obsidian";
const REVIEW_PREFIX: &str = "review-decisions";
const FINDING_NUMBERS: &str = "finding-numbers.tsv";

/// Which parts of `.mct-index/` a cleanup may touch. The default changes only
/// the SQLite database, by compacting it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Request {
    /// Also delete the Obsidian vault. `init` and `reindex` write it again.
    pub vault: bool,
    /// Delete the whole folder except lock files and review decisions, which
    /// are kept unless `include_reviews` is set. The index is rebuilt on next
    /// use; web dashboard settings and the remembered web port are deleted too.
    pub everything: bool,
    /// With `everything`, also delete review decisions and finding numbers.
    /// Neither can be rebuilt from the source files.
    pub include_reviews: bool,
}

/// What a cleanup does to one top-level entry of `.mct-index/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Left as it is. The reason says why.
    Keep(&'static str),
    /// The SQLite database: its WAL is checkpointed and the file is vacuumed.
    Compact,
    /// Deleted.
    Remove,
}

/// One top-level entry of `.mct-index/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    /// Recursive size in bytes. A symbolic link counts as the link's own size.
    pub bytes: u64,
    pub action: Action,
}

/// The result of one [`clean`] call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// Top-level entries of `.mct-index/`, sorted by name. Empty when the
    /// folder does not exist.
    pub entries: Vec<Entry>,
    /// Whether the actions were performed. False for a dry run.
    pub applied: bool,
    /// Size of `.mct-index/` before the cleanup.
    pub bytes_before: u64,
    /// Size of `.mct-index/` after the cleanup; equal to `bytes_before` for a dry run.
    pub bytes_after: u64,
}

struct Listed {
    path: PathBuf,
    entry: Entry,
}

/// Reports what a cleanup of `root/.mct-index` would do, or does it when
/// `apply` is set. Never creates the folder.
pub fn clean(root: &Path, request: Request, apply: bool) -> Result<Report> {
    let Some(dir) = index_dir(root)? else {
        return Ok(Report {
            entries: Vec::new(),
            applied: false,
            bytes_before: 0,
            bytes_after: 0,
        });
    };
    let listed = list_entries(&dir, request)?;
    let bytes_before = total(&listed);
    let entries: Vec<Entry> = listed.iter().map(|item| item.entry.clone()).collect();
    if !apply {
        return Ok(Report {
            entries,
            applied: false,
            bytes_before,
            bytes_after: bytes_before,
        });
    }

    let database = dir.join(DATABASE);
    let (_maintainer, _exclusive) = lock_for_cleanup(&database)?;
    if listed
        .iter()
        .any(|item| item.entry.action == Action::Compact)
    {
        compact(&database)?;
    }
    for item in &listed {
        if item.entry.action == Action::Remove {
            remove_entry(&item.path)?;
        }
    }
    let bytes_after = size_of(&dir)?;
    Ok(Report {
        entries,
        applied: true,
        bytes_before,
        bytes_after,
    })
}

/// The index folder, or `None` when it does not exist. A symbolic link or a
/// file in its place is refused: the cleanup only ever works inside a real
/// directory.
fn index_dir(root: &Path) -> Result<Option<PathBuf>> {
    let dir = root.join(INDEX_DIR);
    match fs::symlink_metadata(&dir) {
        Ok(meta) if meta.is_dir() => Ok(Some(dir)),
        Ok(_) => Err(IndexError::NotADirectory(dir.display().to_string())),
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(io_error(&dir, source)),
    }
}

fn list_entries(dir: &Path, request: Request) -> Result<Vec<Listed>> {
    let mut listed = Vec::new();
    let read = fs::read_dir(dir).map_err(|source| io_error(dir, source))?;
    for item in read {
        let item = item.map_err(|source| io_error(dir, source))?;
        let path = item.path();
        let name = item.file_name().to_string_lossy().into_owned();
        let action = action_for(&name, request);
        let bytes = size_of(&path)?;
        listed.push(Listed {
            path,
            entry: Entry {
                name,
                bytes,
                action,
            },
        });
    }
    listed.sort_by(|a, b| a.entry.name.cmp(&b.entry.name));
    Ok(listed)
}

fn action_for(name: &str, request: Request) -> Action {
    if name.ends_with(".lock") {
        return Action::Keep("coordination lock, never removed");
    }
    if is_review_file(name) {
        return if request.everything && request.include_reviews {
            Action::Remove
        } else {
            Action::Keep("review decisions, kept")
        };
    }
    if request.everything {
        return Action::Remove;
    }
    match name {
        DATABASE | WAL => Action::Compact,
        VAULT if request.vault => Action::Remove,
        VAULT => Action::Keep("Obsidian vault, --obsidian deletes it"),
        _ => Action::Keep("not part of a compact-only cleanup"),
    }
}

fn is_review_file(name: &str) -> bool {
    name.starts_with(REVIEW_PREFIX) || name == FINDING_NUMBERS
}

fn total(listed: &[Listed]) -> u64 {
    listed.iter().map(|item| item.entry.bytes).sum()
}

/// Takes the maintainer lease, which fails at once when another process keeps
/// the index up to date, then exclusive database access, which fails after
/// the usual timeout while any process still holds shared access. The lease
/// is taken first so the message names the cause.
fn lock_for_cleanup(database: &Path) -> Result<(Guard, Guard)> {
    let maintainer = {
        let access = DatabaseAccess::shared(database, DEFAULT_TIMEOUT).map_err(coordination)?;
        access
            .try_maintainer()
            .map_err(coordination)?
            .ok_or_else(|| {
                IndexError::Coordination(
                    "another process keeps this index up to date (an MCP server or `mct-cli web`); stop it and run clean again".into(),
                )
            })?
    };
    let exclusive = DatabaseAccess::maintenance(database, DEFAULT_TIMEOUT).map_err(coordination)?;
    Ok((maintainer, exclusive))
}

/// Checkpoints the WAL into the main file and rebuilds it, returning the
/// free pages to the operating system. Does nothing when there is no database.
/// Opens no migration and changes no schema.
fn compact(database: &Path) -> Result<()> {
    if !database.is_file() {
        return Ok(());
    }
    let conn = rusqlite::Connection::open(database)?;
    conn.busy_timeout(DEFAULT_TIMEOUT)?;
    conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE); VACUUM;")?;
    Ok(())
}

fn remove_entry(path: &Path) -> Result<()> {
    let meta = fs::symlink_metadata(path).map_err(|source| io_error(path, source))?;
    let removed = if meta.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
    removed.map_err(|source| io_error(path, source))
}

/// Recursive size. Symbolic links are sized as links and never followed, so a
/// link into another folder neither counts nor gets deleted through.
fn size_of(path: &Path) -> Result<u64> {
    let meta = fs::symlink_metadata(path).map_err(|source| io_error(path, source))?;
    if !meta.is_dir() {
        return Ok(meta.len());
    }
    let mut total = 0;
    for child in fs::read_dir(path).map_err(|source| io_error(path, source))? {
        let child = child.map_err(|source| io_error(path, source))?;
        total += size_of(&child.path())?;
    }
    Ok(total)
}

fn io_error(path: &Path, source: std::io::Error) -> IndexError {
    IndexError::Io {
        path: path.display().to_string(),
        source,
    }
}

fn coordination(error: anyhow::Error) -> IndexError {
    IndexError::Coordination(error.to_string())
}
