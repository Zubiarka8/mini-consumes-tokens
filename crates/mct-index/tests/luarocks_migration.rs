//! An index created before issue #267 added `rockspec_items` upgrades in place.
//!
//! Rockspecs are manifests: `index_file` re-parses them on every reindex and
//! never hash-skips them, so the migration needs no content-hash reset. These
//! tests pin that, and the read-only and old-binary edges around it.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::LanguageRegistry;
use mct_index::{ExcludeSet, Index, IndexError};

const ROCKSPEC: &str = "package = 'demo'\nversion = '1.0-1'\nrockspec_format = '3.0'\n\
dependencies = { 'lua >= 5.1', 'lpeg ~> 1.0' }\n";

fn user_version(database: &std::path::Path) -> i64 {
    rusqlite::Connection::open(database)
        .unwrap()
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap()
}

/// Rewinds a synthetic test database to the state an index had before
/// `rockspec_items` existed (schema version 11). Migrations added after it
/// (the module-shadowing view, `symbol_entry_points`, declaration details,
/// the `not_field` and `top_level` columns and inherited-member view, plus
/// join points) are
/// undone too, so the
/// upgrade replays them; the final assertions check that the latest version is
/// reached rather than trusting this rewind.
fn rewind_before_rockspec_items(database: &std::path::Path, latest: i64) {
    assert!(
        latest > 12,
        "the rewind expects rockspec_items to be applied"
    );
    let connection = rusqlite::Connection::open(database).unwrap();
    connection
        .execute_batch(
            "DROP TABLE rockspec_items; DROP TABLE symbol_entry_points;
             DROP TABLE symbol_parameters; DROP TABLE symbol_details;
             DROP TABLE join_points;
             DROP INDEX idx_relations_join; ALTER TABLE relations DROP COLUMN join_kind;
             DROP VIEW relation_candidates_view;
             DROP TABLE relation_candidates_state; DROP VIEW relation_candidates;
             DROP TABLE relation_candidate_sets; DROP TABLE candidate_set_members;
             DROP TABLE candidate_sets;
             ALTER TABLE files DROP COLUMN role; ALTER TABLE files DROP COLUMN project;
             DROP INDEX idx_symbols_name_file; CREATE INDEX idx_symbols_name ON symbols(name);
             DROP VIEW ts_alias_candidates;
             DROP TABLE ts_config_parents; DROP TABLE ts_paths; DROP TABLE ts_configs; DROP TABLE cargo_packages;
             DROP TABLE web_roots; ALTER TABLE relations DROP COLUMN web_app;
             DROP TABLE package_imports; DROP TABLE package_manifests; DROP TABLE cargo_renames;
             DROP TABLE include_dirs; ALTER TABLE relations DROP COLUMN include_spec;
             ALTER TABLE relations DROP COLUMN package; DROP TABLE vite_aliases;
             DROP TABLE path_catalog;
             ALTER TABLE relations DROP COLUMN not_field;
             ALTER TABLE relations DROP COLUMN top_level; ALTER TABLE symbols DROP COLUMN file_scoped;
             ALTER TABLE index_issues DROP COLUMN content_hash;
             CREATE VIEW relation_candidates AS SELECT NULL AS relation_id, NULL AS symbol_id;",
        )
        .unwrap();
    connection.pragma_update(None, "user_version", 11).unwrap();
}

#[test]
fn an_index_from_before_rockspec_items_upgrades_and_fills_without_a_forced_reindex() {
    let project = tempfile::tempdir().unwrap();
    std::fs::write(project.path().join("demo-1.0-1.rockspec"), ROCKSPEC).unwrap();
    // The database lives outside the project root so it is never indexed.
    let store = tempfile::tempdir().unwrap();
    let database = store.path().join("index.db");
    let registry = LanguageRegistry::new();

    {
        let mut index = Index::open(project.path(), &database, ExcludeSet::new(&[])).unwrap();
        index.reindex(&registry, false).unwrap();
        assert_eq!(index.rockspec_report(None).unwrap().rockspecs.len(), 1);
    }
    let latest = user_version(&database);
    rewind_before_rockspec_items(&database, latest);

    // A read-only open must refuse the older schema, not fail on a missing table.
    let before = std::fs::read(&database).unwrap();
    assert!(matches!(
        Index::open_existing_read_only(project.path(), &database, ExcludeSet::new(&[])),
        Err(IndexError::IncompatibleReadOnlySchema)
    ));
    assert_eq!(std::fs::read(&database).unwrap(), before);

    // The write path migrates in place: the new table exists and is empty.
    let mut index = Index::open(project.path(), &database, ExcludeSet::new(&[])).unwrap();
    assert_eq!(
        user_version(&database),
        latest,
        "the upgrade did not reach the latest schema, or rockspec_items is no longer the newest migration"
    );
    assert!(index.rockspec_report(None).unwrap().rockspecs.is_empty());

    // An ordinary, non-forced reindex fills it from the unchanged rockspec.
    index.reindex(&registry, false).unwrap();
    let report = index.rockspec_report(None).unwrap();
    assert_eq!(report.rockspecs.len(), 1);
    assert_eq!(report.rockspecs[0].package.as_deref(), Some("demo"));

    // A rockspec has no `files` row, so there is no content hash to invalidate.
    let rows: i64 = rusqlite::Connection::open(&database)
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM files WHERE relative_path LIKE '%.rockspec'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(rows, 0);
}
