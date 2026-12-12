//! A file with a syntax error keeps no `files` row, so nothing used to tell a
//! reindex that it had already failed on exactly this content. The issue now
//! carries the content hash: an unchanged broken file is not parsed again,
//! while everything a run reports and the index stores stays what a fresh
//! index of the tree would hold.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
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
use mct_index::{ExcludeSet, Index, UnsupportedKind};

/// `fn NAME` lines are symbols; anything else is a syntax error. Counts every
/// parse of a file whose name starts with `broken`.
struct CountingParser(Arc<AtomicUsize>);

impl LanguageParser for CountingParser {
    fn language_id(&self) -> &'static str {
        "fake"
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        &["fake"]
    }

    fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError> {
        if file.relative_path.contains("broken") {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
        let mut parsed = ParsedFile::default();
        for (n, line) in file.contents.lines().enumerate() {
            let Some(name) = line.trim().strip_prefix("fn ") else {
                return Err(ParseError::Syntax {
                    path: file.relative_path.clone(),
                    line: n as u32 + 1,
                    message: format!("expected `fn`, got `{line}`"),
                });
            };
            parsed.symbols.push(SymbolRecord {
                id: n as u32,
                name: name.into(),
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

fn registry(parses: &Arc<AtomicUsize>) -> LanguageRegistry {
    let mut registry = LanguageRegistry::new();
    registry.register(Arc::new(CountingParser(parses.clone())));
    registry
}

fn project() -> PathBuf {
    let root = scratch_dir("mct-syntax-hash");
    write(&root, "ok.fake", "fn fine\n");
    write(&root, "broken.fake", "fn fine\nnot a function\n");
    root
}

fn errors(index: &Index) -> Vec<String> {
    let mut e: Vec<_> = index
        .status()
        .unwrap()
        .syntax_errors
        .iter()
        .map(|e| format!("{} {}", e.relative_path, e.detail))
        .collect();
    e.sort();
    e
}

fn fresh_errors(root: &Path) -> Vec<String> {
    let parses = Arc::new(AtomicUsize::new(0));
    let mut fresh = Index::open_in_memory(root, ExcludeSet::default()).unwrap();
    fresh.reindex(&registry(&parses), false).unwrap();
    errors(&fresh)
}

#[test]
fn an_unchanged_broken_file_is_not_parsed_again_but_is_still_reported() {
    let root = project();
    let parses = Arc::new(AtomicUsize::new(0));
    let mut index = Index::open_in_memory(&root, ExcludeSet::default()).unwrap();
    let first = index.reindex(&registry(&parses), false).unwrap();
    assert_eq!(parses.load(Ordering::SeqCst), 1);

    let second = index.reindex(&registry(&parses), false).unwrap();
    assert_eq!(parses.load(Ordering::SeqCst), 1, "parsed again");
    let described = |r: &mct_index::ReindexReport| -> Vec<String> {
        r.issues
            .iter()
            .map(|i| format!("{} {:?} {}", i.relative_path, i.kind, i.detail))
            .collect()
    };
    assert_eq!(described(&second), described(&first), "still reported");
    assert_eq!(second.issues[0].kind, UnsupportedKind::SyntaxError);
    assert_eq!(errors(&index), fresh_errors(&root));
    assert!(!second.published, "an unchanged tree writes nothing");
}

#[test]
fn an_edited_broken_file_is_parsed_and_a_fixed_one_loses_its_issue() {
    let root = project();
    let parses = Arc::new(AtomicUsize::new(0));
    let mut index = Index::open_in_memory(&root, ExcludeSet::default()).unwrap();
    index.reindex(&registry(&parses), false).unwrap();

    write(&root, "broken.fake", "fn fine\nstill not a function\n");
    index.reindex(&registry(&parses), false).unwrap();
    assert_eq!(parses.load(Ordering::SeqCst), 2);
    assert_eq!(errors(&index), fresh_errors(&root));

    write(&root, "broken.fake", "fn fine\n");
    index.reindex(&registry(&parses), false).unwrap();
    assert!(errors(&index).is_empty());
    assert_eq!(index.find_symbol("fine").unwrap().len(), 2);

    // Back to the broken content: the old hash must not hide the new failure.
    write(&root, "broken.fake", "fn fine\nstill not a function\n");
    index.reindex(&registry(&parses), false).unwrap();
    assert_eq!(errors(&index), fresh_errors(&root));
}

#[test]
fn force_parses_a_broken_file_again() {
    let root = project();
    let parses = Arc::new(AtomicUsize::new(0));
    let mut index = Index::open_in_memory(&root, ExcludeSet::default()).unwrap();
    index.reindex(&registry(&parses), false).unwrap();
    index.reindex(&registry(&parses), true).unwrap();
    assert_eq!(parses.load(Ordering::SeqCst), 2);
}
