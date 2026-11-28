//! `.mct-index/` storage cleanup (roadmap item 35) against real files: what a
//! dry run leaves alone, what compaction shrinks, which entries each flag
//! deletes, and that a running process always stops the cleanup.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::{fs, path::Path};

use mct_index::{
    clean::{clean, Action, Report, Request},
    coordination::DatabaseAccess,
    IndexError,
};

/// A real SQLite database with free pages, so compaction has something to return.
fn write_database(store: &Path) {
    let conn = rusqlite::Connection::open(store.join("index.sqlite3")).unwrap();
    conn.pragma_update(None, "journal_mode", "WAL").unwrap();
    conn.execute_batch(
        "CREATE TABLE padding(value TEXT);
         WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 4000)
         INSERT INTO padding SELECT hex(randomblob(256)) FROM n;
         DELETE FROM padding;",
    )
    .unwrap();
}

/// `.mct-index/` with a database and one file for each kind of entry.
fn project() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    let store = root.path().join(".mct-index");
    fs::create_dir(&store).unwrap();
    write_database(&store);
    fs::create_dir(store.join("obsidian")).unwrap();
    fs::write(store.join("obsidian").join("note.md"), "# note").unwrap();
    fs::write(store.join("review-decisions.toon"), "version: 3\n").unwrap();
    fs::write(store.join("finding-numbers.tsv"), "1\tkey\n").unwrap();
    fs::write(store.join("web-settings.json"), "{}").unwrap();
    fs::write(store.join("dead-code-report.csv"), "name\nf\n").unwrap();
    // Let the coordination code create the lock files: it makes them 0600.
    let access = DatabaseAccess::shared(
        &store.join("index.sqlite3"),
        std::time::Duration::from_secs(5),
    )
    .unwrap();
    drop(access.try_maintainer().unwrap());
    drop(access);
    root
}

fn action(report: &Report, name: &str) -> Action {
    report
        .entries
        .iter()
        .find(|entry| entry.name == name)
        .unwrap_or_else(|| panic!("no entry named {name}"))
        .action
}

fn exists(root: &Path, name: &str) -> bool {
    root.join(".mct-index").join(name).exists()
}

#[test]
fn a_dry_run_reports_and_changes_nothing() {
    let root = project();
    let before = fs::metadata(root.path().join(".mct-index/index.sqlite3"))
        .unwrap()
        .len();

    let report = clean(root.path(), Request::default(), false).unwrap();

    assert!(!report.applied);
    assert_eq!(action(&report, "index.sqlite3"), Action::Compact);
    assert!(matches!(
        action(&report, "web-settings.json"),
        Action::Keep(_)
    ));
    assert_eq!(report.bytes_before, report.bytes_after);
    let after = fs::metadata(root.path().join(".mct-index/index.sqlite3"))
        .unwrap()
        .len();
    assert_eq!(before, after);
    assert!(exists(root.path(), "obsidian/note.md"));
}

#[test]
fn a_missing_folder_is_an_empty_report_and_is_not_created() {
    let root = tempfile::tempdir().unwrap();

    let report = clean(root.path(), Request::default(), true).unwrap();

    assert!(report.entries.is_empty());
    assert!(!report.applied);
    assert!(!root.path().join(".mct-index").exists());
}

#[test]
fn applying_compacts_the_database_and_keeps_every_other_entry() {
    let root = project();
    let before = fs::metadata(root.path().join(".mct-index/index.sqlite3"))
        .unwrap()
        .len();

    let report = clean(root.path(), Request::default(), true).unwrap();

    assert!(report.applied);
    assert!(
        report.bytes_after < report.bytes_before,
        "vacuum should return the free pages: {} -> {}",
        report.bytes_before,
        report.bytes_after
    );
    let after = fs::metadata(root.path().join(".mct-index/index.sqlite3"))
        .unwrap()
        .len();
    assert!(after < before);
    // The compacted database still opens and holds its tables.
    let conn = rusqlite::Connection::open(root.path().join(".mct-index/index.sqlite3")).unwrap();
    let tables: i64 = conn
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE name = 'padding'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(tables, 1);
    drop(conn);
    for kept in [
        "obsidian/note.md",
        "review-decisions.toon",
        "finding-numbers.tsv",
        "web-settings.json",
        "dead-code-report.csv",
        "index.sqlite3.maintainer.lock",
    ] {
        assert!(exists(root.path(), kept), "{kept} must survive a compact");
    }
}

#[test]
fn the_vault_flag_deletes_only_the_obsidian_folder() {
    let root = project();
    let request = Request {
        vault: true,
        ..Request::default()
    };

    let report = clean(root.path(), request, true).unwrap();

    assert_eq!(action(&report, "obsidian"), Action::Remove);
    assert!(!exists(root.path(), "obsidian"));
    assert!(exists(root.path(), "web-settings.json"));
    assert!(exists(root.path(), "review-decisions.toon"));
}

#[test]
fn everything_keeps_review_decisions_and_lock_files() {
    let root = project();
    let request = Request {
        everything: true,
        ..Request::default()
    };

    let report = clean(root.path(), request, true).unwrap();

    assert_eq!(action(&report, "index.sqlite3"), Action::Remove);
    assert!(!exists(root.path(), "index.sqlite3"));
    assert!(!exists(root.path(), "obsidian"));
    assert!(!exists(root.path(), "web-settings.json"));
    assert!(!exists(root.path(), "dead-code-report.csv"));
    assert!(exists(root.path(), "review-decisions.toon"));
    assert!(exists(root.path(), "finding-numbers.tsv"));
    assert!(exists(root.path(), "index.sqlite3.maintainer.lock"));
}

#[test]
fn include_reviews_deletes_review_files_but_never_lock_files() {
    let root = project();
    let request = Request {
        everything: true,
        include_reviews: true,
        ..Request::default()
    };

    let report = clean(root.path(), request, true).unwrap();

    assert_eq!(action(&report, "review-decisions.toon"), Action::Remove);
    assert_eq!(action(&report, "finding-numbers.tsv"), Action::Remove);
    assert!(!exists(root.path(), "review-decisions.toon"));
    assert!(!exists(root.path(), "finding-numbers.tsv"));
    assert!(exists(root.path(), "index.sqlite3.maintainer.lock"));
}

#[test]
fn a_running_maintainer_stops_the_cleanup_and_changes_nothing() {
    let root = project();
    let database = root.path().join(".mct-index/index.sqlite3");
    let before = fs::metadata(&database).unwrap().len();
    let access = DatabaseAccess::shared(&database, std::time::Duration::from_secs(5)).unwrap();
    let lease = access.try_maintainer().unwrap().expect("first lease");

    let error = clean(root.path(), Request::default(), true).unwrap_err();

    assert!(
        matches!(&error, IndexError::Coordination(message) if message.contains("keeps this index up to date")),
        "unexpected error: {error}"
    );
    assert_eq!(fs::metadata(&database).unwrap().len(), before);
    drop(lease);
    drop(access);
    assert!(
        clean(root.path(), Request::default(), true)
            .unwrap()
            .applied
    );
}

#[test]
fn an_open_reader_makes_the_cleanup_time_out_and_changes_nothing() {
    let root = project();
    let database = root.path().join(".mct-index/index.sqlite3");
    let before = fs::metadata(&database).unwrap().len();
    let reader = DatabaseAccess::shared(&database, std::time::Duration::from_secs(5)).unwrap();

    let error = clean(
        root.path(),
        Request {
            everything: true,
            ..Request::default()
        },
        true,
    )
    .unwrap_err();

    assert!(matches!(error, IndexError::Coordination(_)), "{error}");
    assert_eq!(fs::metadata(&database).unwrap().len(), before);
    assert!(exists(root.path(), "obsidian/note.md"));
    drop(reader);
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_is_removed_as_a_link_and_never_followed() {
    let root = project();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("precious.txt"), "keep me").unwrap();
    std::os::unix::fs::symlink(outside.path(), root.path().join(".mct-index/escape")).unwrap();
    let request = Request {
        everything: true,
        ..Request::default()
    };

    clean(root.path(), request, true).unwrap();

    assert!(!exists(root.path(), "escape"));
    assert!(outside.path().join("precious.txt").exists());
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_in_place_of_the_index_folder_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(elsewhere.path(), root.path().join(".mct-index")).unwrap();

    let error = clean(root.path(), Request::default(), false).unwrap_err();

    assert!(matches!(error, IndexError::NotADirectory(_)), "{error}");
}

#[test]
fn a_dry_run_leaves_the_maintainer_lease_free() {
    // A dry run only reads sizes, so a reindex that starts right after must
    // still be able to take the lease.
    let root = project();
    let database = root.path().join(".mct-index/index.sqlite3");
    let _report = clean(root.path(), Request::default(), false).unwrap();

    let access = DatabaseAccess::shared(&database, std::time::Duration::from_secs(5)).unwrap();
    assert!(access.try_maintainer().unwrap().is_some());
}
