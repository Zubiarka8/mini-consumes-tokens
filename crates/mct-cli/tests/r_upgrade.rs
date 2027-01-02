//! Migration 58 (ADR-070) on an index written before it: a plain reindex
//! parses R files again and no other language, saved review decisions
//! still apply, and putting back the copy made before the upgrade keeps
//! every decision, later ones included.

// Test code: an unwrap()/expect() here means a broken test precondition.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};

use mct_index::reviews::{dead_code_findings, Change, Reviews, State};
use mct_index::{ExcludeSet, Index};
use mct_languages::build_registry;

const R: &str = "color <- function(x) x
first <- function() 1
second <- function() 2
run <- function(xs) lapply(xs, color)
";

fn database(root: &Path) -> PathBuf {
    root.join(".mct-index/index.sqlite3")
}

fn open(root: &Path) -> Index {
    Index::open(root, &database(root), ExcludeSet::default()).unwrap()
}

/// Makes the closed index what the previous version left: schema 57, and no
/// reference, which its R parser did not record for `lapply(xs, color)`.
fn age(root: &Path) {
    let conn = rusqlite::Connection::open(database(root)).unwrap();
    conn.execute_batch(
        "DELETE FROM relations WHERE kind = 'references';
         PRAGMA user_version = 57;",
    )
    .unwrap();
}

/// How many references to `color` the index file holds.
fn color_references(root: &Path) -> u32 {
    rusqlite::Connection::open(database(root))
        .unwrap()
        .query_row(
            "SELECT count(*) FROM relations WHERE kind = 'references' AND to_name = 'color'",
            [],
            |row| row.get(0),
        )
        .unwrap()
}

/// The state of the dead-code finding `name`, after saving `state` for it
/// when one is given.
fn review(index: &Index, root: &Path, name: &str, state: Option<State>) -> State {
    let scan = mct_index::scan_dead_code(index, None, None).unwrap();
    let findings = dead_code_findings(
        &scan.symbols,
        &scan.candidates,
        &index.file_hashes().unwrap(),
    );
    let target = scan
        .candidates
        .iter()
        .position(|id| scan.symbols[*id].name == name)
        .unwrap();
    if let Some(state) = state {
        let change = Change {
            state,
            note: "checked".into(),
            expected_revision: "none".into(),
        };
        Reviews::load(root)
            .save(&findings, target, &change, 1_800_000_000_000)
            .unwrap();
    }
    Reviews::load(root).resolve(&findings)[target].state()
}

#[test]
fn an_upgrade_reparses_r_only_and_keeps_decisions_through_a_rollback() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    fs::write(root.join("a.R"), R).unwrap();
    fs::write(root.join("b.r"), "stub <- function() 0\n").unwrap();
    fs::write(root.join("c.sh"), "greet() { echo hi; }\n").unwrap();
    let registry = build_registry();

    let mut index = open(root);
    index.reindex(&registry, false).unwrap();
    assert_eq!(
        review(&index, root, "first", Some(State::Dismissed)),
        State::Dismissed
    );
    drop(index);
    age(root);
    assert_eq!(color_references(root), 0);
    let copies = tempfile::tempdir().unwrap();
    let copy = copies.path().join("index.sqlite3");
    fs::copy(database(root), &copy).unwrap();

    let mut index = open(root);
    let report = index.reindex(&registry, false).unwrap();
    assert_eq!((report.files_parsed, report.files_unchanged), (2, 1));
    assert_eq!(
        review(&index, root, "first", None),
        State::Dismissed,
        "a decision made before the upgrade"
    );
    review(&index, root, "second", Some(State::Dismissed));
    let again = index.reindex(&registry, false).unwrap();
    assert_eq!(again.files_parsed, 0, "the reparse happens once");
    drop(index);
    assert_eq!(color_references(root), 1);

    // ADR-063's rollback: the copy replaces the database and nothing else.
    for suffix in ["-wal", "-shm"] {
        let _ = fs::remove_file(root.join(format!(".mct-index/index.sqlite3{suffix}")));
    }
    fs::copy(&copy, database(root)).unwrap();
    let version: u32 = rusqlite::Connection::open(database(root))
        .unwrap()
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(version, 57, "the previous version can open the copy");
    assert_eq!(color_references(root), 0);

    let mut index = open(root);
    index.reindex(&registry, false).unwrap();
    for name in ["first", "second"] {
        assert_eq!(review(&index, root, name, None), State::Dismissed, "{name}");
    }
}
