//! The `relation_candidates` view is far too heavy for SQLite to plan well
//! without statistics: with none, every evaluation of it rebuilds an automatic
//! index over `symbols`. A reindex therefore leaves `sqlite_stat1` behind, once
//! per index, and an unchanged tree still publishes nothing after that.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

#[path = "common/scratch_dir.rs"]
mod scratch_dir;
use scratch_dir::scratch_dir;

#[path = "common/write.rs"]
mod fixture_files;
use fixture_files::write;

use mct_core::{
    LanguageParser, LanguageRegistry, Location, ParseError, ParsedFile, SourceFile, SymbolKind,
    SymbolRecord,
};
use mct_index::{ExcludeSet, Index};

struct Parser;

impl LanguageParser for Parser {
    fn language_id(&self) -> &'static str {
        "fake"
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        &["fake"]
    }

    fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError> {
        let mut parsed = ParsedFile::default();
        for (n, line) in file.contents.lines().enumerate() {
            parsed.symbols.push(SymbolRecord {
                id: n as u32,
                name: line.trim().into(),
                kind: SymbolKind::Function,
                location: Location {
                    line: n as u32 + 1,
                    column: 1,
                    byte_len: 1,
                    end_line: None,
                },
                parent: None,
                level: None,
            });
        }
        Ok(parsed)
    }
}

fn registry() -> LanguageRegistry {
    let mut registry = LanguageRegistry::new();
    registry.register(Arc::new(Parser));
    registry
}

/// Rows of `sqlite_stat1`; 0 when the table does not exist.
fn stat_rows(db: &std::path::Path) -> i64 {
    let conn = rusqlite::Connection::open(db).unwrap();
    conn.query_row("SELECT COUNT(*) FROM sqlite_stat1", [], |row| row.get(0))
        .unwrap_or(0)
}

#[test]
fn a_reindex_leaves_planner_statistics_and_an_unchanged_one_publishes_nothing() {
    let root = scratch_dir("mct-planner-stats");
    write(&root, "a.fake", "alpha\nbeta\n");
    let db = root.join(".mct-index").join("index.sqlite3");
    let mut index = Index::open(&root, &db, ExcludeSet::default()).unwrap();

    index.reindex(&registry(), false).unwrap();
    assert!(stat_rows(&db) > 0, "no statistics after the first reindex");

    let again = index.reindex(&registry(), false).unwrap();
    assert!(!again.published, "an unchanged tree writes nothing");
}

#[test]
fn an_index_without_statistics_gets_them_on_its_next_reindex() {
    let root = scratch_dir("mct-planner-stats-upgrade");
    write(&root, "a.fake", "alpha\nbeta\n");
    let db = root.join(".mct-index").join("index.sqlite3");
    let mut index = Index::open(&root, &db, ExcludeSet::default()).unwrap();
    index.reindex(&registry(), false).unwrap();

    // An index built before the statistics existed has no such table.
    rusqlite::Connection::open(&db)
        .unwrap()
        .execute_batch("DROP TABLE IF EXISTS sqlite_stat1")
        .unwrap();
    assert_eq!(stat_rows(&db), 0);

    index.reindex(&registry(), false).unwrap();
    assert!(stat_rows(&db) > 0);
}
