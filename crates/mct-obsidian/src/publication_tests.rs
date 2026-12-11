//! What a stamped vault may be reused for: only the exact publication, rules
//! and renderer it was rendered from, read under the writer lock.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use mct_index::{ExcludeSet, Index};

use crate::{manifest, vault_dir, write_vault};

fn open(root: &Path, db: &Path) -> Index {
    Index::open(root, db, ExcludeSet::for_project(root)).unwrap()
}

fn reindex(index: &mut Index) {
    index
        .reindex(&mct_languages::build_registry(), false)
        .unwrap();
}

fn vault_text(out: &Path) -> String {
    let mut text = String::new();
    for path in manifest::Manifest::load(out).unwrap().notes.keys() {
        text.push_str(&fs::read_to_string(out.join(path)).unwrap());
    }
    text
}

fn meta(db: &Path, key: &str) -> String {
    rusqlite::Connection::open(db)
        .unwrap()
        .query_row("SELECT value FROM index_meta WHERE key = ?1", [key], |r| {
            r.get(0)
        })
        .unwrap()
}

fn setup() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    let root = base.join("project");
    let dbs = base.join("dbs");
    fs::create_dir_all(&root).unwrap();
    fs::create_dir_all(&dbs).unwrap();
    (dir, root, dbs)
}

#[test]
fn two_copies_of_one_index_with_the_same_generation_and_second_render_their_own_rows() {
    let (_dir, root, dbs) = setup();
    let (a, b) = (dbs.join("a.sqlite3"), dbs.join("b.sqlite3"));
    fs::write(root.join("lib.rs"), "pub fn shared() {}\n").unwrap();
    reindex(&mut open(&root, &a));
    fs::copy(&a, &b).unwrap();
    let out = vault_dir(&root);

    fs::write(root.join("lib.rs"), "pub fn only_in_a() {}\n").unwrap();
    let mut index = open(&root, &a);
    reindex(&mut index);
    write_vault(&index, &out).unwrap();
    drop(index);

    fs::write(root.join("lib.rs"), "pub fn only_in_b() {}\n").unwrap();
    reindex(&mut open(&root, &b));
    // The copies now differ only in their rows: same generation and second.
    rusqlite::Connection::open(&b)
        .unwrap()
        .execute(
            "UPDATE index_meta SET value = ?1 WHERE key = 'last_indexed_at'",
            [meta(&a, "last_indexed_at")],
        )
        .unwrap();
    assert_eq!(
        meta(&a, "published_generation"),
        meta(&b, "published_generation")
    );

    let index = open(&root, &b);
    assert!(write_vault(&index, &out).unwrap().notes_written > 0);
    let text = vault_text(&out);
    assert!(text.contains("only_in_b") && !text.contains("only_in_a"));
}

#[test]
fn a_publisher_waiting_for_the_lock_renders_the_rules_and_rows_current_when_it_gets_it() {
    let (_dir, root, dbs) = setup();
    let db = dbs.join("index.sqlite3");
    fs::write(root.join("a.rs"), "pub fn a() {}\n").unwrap();
    fs::write(root.join("b.rs"), "pub fn b() {}\n").unwrap();
    reindex(&mut open(&root, &db));
    let out = vault_dir(&root);
    write_vault(&open(&root, &db), &out).unwrap();

    let held = manifest::lock(&out).unwrap();
    let waiting = std::thread::spawn({
        let (root, db, out) = (root.clone(), db.clone(), out.clone());
        move || write_vault(&open(&root, &db), &out).unwrap()
    });
    // Let it open the index and block on the lock, then change both inputs.
    std::thread::sleep(Duration::from_millis(500));
    fs::write(root.join("a.rs"), "pub fn a_changed() {}\n").unwrap();
    reindex(&mut open(&root, &db));
    // An ignore edit not reindexed yet: b.rs keeps its rows, hidden.
    fs::write(root.join(".mctignore"), "b.rs\n").unwrap();
    drop(held);
    waiting.join().unwrap();
    let text = vault_text(&out);
    assert!(text.contains("a_changed") && !text.contains("pub fn b"));
    assert!(!text.contains("b.rs"));

    // Restoring the rules without a reindex must show b.rs again.
    fs::remove_file(root.join(".mctignore")).unwrap();
    write_vault(&open(&root, &db), &out).unwrap();
    assert!(vault_text(&out).contains("b.rs"));
}

#[test]
fn a_generation_published_without_its_id_renders_again() {
    let (_dir, root, dbs) = setup();
    let db = dbs.join("index.sqlite3");
    fs::write(root.join("lib.rs"), "pub fn first() {}\n").unwrap();
    reindex(&mut open(&root, &db));
    let out = vault_dir(&root);
    write_vault(&open(&root, &db), &out).unwrap();
    let stale = meta(&db, "publication_id");
    assert!(stale.starts_with(&format!("{}:", meta(&db, "published_generation"))));

    // An older writer publishes new rows and a new generation, but leaves
    // the id it does not know about.
    fs::write(root.join("lib.rs"), "pub fn second() {}\n").unwrap();
    reindex(&mut open(&root, &db));
    rusqlite::Connection::open(&db)
        .unwrap()
        .execute(
            "UPDATE index_meta SET value = ?1 WHERE key = 'publication_id'",
            [&stale],
        )
        .unwrap();
    assert!(write_vault(&open(&root, &db), &out).unwrap().notes_written > 0);
    assert!(vault_text(&out).contains("second"));

    // Malformed or missing ids render too, and never stamp a reusable vault.
    for id in [Some("garbage"), None] {
        let conn = rusqlite::Connection::open(&db).unwrap();
        match id {
            Some(id) => conn
                .execute(
                    "UPDATE index_meta SET value = ?1 WHERE key = 'publication_id'",
                    [id],
                )
                .unwrap(),
            None => conn
                .execute("DELETE FROM index_meta WHERE key = 'publication_id'", [])
                .unwrap(),
        };
        write_vault(&open(&root, &db), &out).unwrap();
        assert!(!stamp_exists(&out));
    }
}

fn stamp_exists(out: &Path) -> bool {
    let name = format!("{}.generation", out.file_name().unwrap().to_string_lossy());
    out.with_file_name(name).exists()
}

#[test]
fn the_renderer_identity_is_a_digest_of_its_sources() {
    let renderer = crate::RENDERER;
    let sibling = Path::new(env!("CARGO_MANIFEST_DIR")).join("../mct-index/Cargo.toml");
    if sibling.is_file() {
        assert_eq!(renderer.len(), 64);
        assert!(renderer.bytes().all(|b| b.is_ascii_hexdigit()));
    } else {
        // A packaged crate has no trustworthy identity: never stamp.
        assert!(renderer.is_empty());
        assert!(crate::vault_key(Some("1:x"), &[]).is_none());
    }
}
