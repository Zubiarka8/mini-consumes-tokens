//! Scoped lookups (`QueryScope`), the filesystem-backed file-vs-directory
//! resolution behind `list_symbols`/`path_is_directory`, and the aggregate
//! `fan_in_counts`. Covers §B1, §B4, §B5 and §C4 of `investigacion.md`.
//!
//! Uses the same toy `fn NAME calls OTHER`-per-line fake parser as
//! `reindex.rs`/`traversal.rs`, duplicated locally since Rust integration test
//! files don't share code — here parameterized by language id so a
//! `language` filter has two languages to tell apart.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content (see crates/mct-index/src/ for that policy).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use mct_core::{
    Location, ParseError, ParsedFile, RelationKind, RelationTarget, SourceFile, SymbolKind,
    SymbolRecord, SymbolRelation,
};
use mct_index::{ExcludeSet, Index, QueryScope};

#[path = "common/unique.rs"]
mod unique;
use unique::uuid_like;

/// One line per symbol: `fn NAME`, `fn NAME calls OTHER` or
/// `fn NAME imports OTHER`. `OTHER` written `LANG:NAME` states the language
/// the target is declared in — the evidence a cross-language edge needs.
struct FakeParser {
    language: &'static str,
    extensions: &'static [&'static str],
}

impl mct_core::LanguageParser for FakeParser {
    fn language_id(&self) -> &'static str {
        self.language
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        self.extensions
    }

    fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError> {
        let mut parsed = ParsedFile::default();
        for (line_no, line) in file.contents.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let mut parts = line.split_whitespace();
            if parts.next() != Some("fn") {
                return Err(ParseError::Syntax {
                    path: file.relative_path.clone(),
                    line: line_no as u32 + 1,
                    message: format!("expected `fn`, got `{line}`"),
                });
            }
            let name = parts.next().unwrap_or_default().to_string();
            let id = parsed.symbols.len() as u32;
            parsed.symbols.push(SymbolRecord {
                id,
                name,
                kind: SymbolKind::Function,
                location: Location {
                    line: line_no as u32 + 1,
                    column: 1,
                    byte_len: line.len() as u32,
                    end_line: Some(line_no as u32 + 1),
                },
                parent: None,
                level: None,
            });
            let kind = match parts.next() {
                Some("calls") => Some(RelationKind::Calls),
                Some("imports") => Some(RelationKind::Imports),
                _ => None,
            };
            if let Some(kind) = kind {
                if let Some(callee) = parts.next() {
                    let (language, callee) = match callee.split_once(':') {
                        Some((language, name)) => (Some(language.to_string()), name),
                        None => (None, callee),
                    };
                    if language.is_some() {
                        parsed.relation_targets.push(RelationTarget {
                            relation: parsed.relations.len(),
                            language,
                            ..Default::default()
                        });
                    }
                    parsed.relations.push(SymbolRelation {
                        from: id,
                        kind,
                        to_name: callee.to_string(),
                        location: Location {
                            line: line_no as u32 + 1,
                            column: 1,
                            byte_len: line.len() as u32,
                            end_line: None,
                        },
                    });
                }
            }
        }
        Ok(parsed)
    }
}

fn registry() -> mct_core::LanguageRegistry {
    let mut registry = mct_core::LanguageRegistry::new();
    registry.register(Arc::new(FakeParser {
        language: "fake",
        extensions: &["fake"],
    }));
    registry.register(Arc::new(FakeParser {
        language: "other",
        extensions: &["other"],
    }));
    registry
}

fn tempdir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mct-index-scope-test-{}", uuid_like()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(root: &Path, relative: &str, contents: &str) {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, contents).unwrap();
}

fn open(dir: &Path) -> Index {
    let mut index = Index::open_in_memory(dir, ExcludeSet::default()).unwrap();
    index.reindex(&registry(), false).unwrap();
    index
}

/// Four callers of `target`, spread over two directories, two languages and a
/// dot-prefixed directory — every axis a `QueryScope` can narrow on.
fn scoped_index() -> (PathBuf, Index) {
    let dir = tempdir();
    write(&dir, "src/a.fake", "fn a calls target\n");
    write(&dir, "src/b.fake", "fn b calls target\n");
    write(&dir, "libx/c.fake", "fn c calls target\n");
    write(&dir, "libx/d.other", "fn d calls target\n");
    write(&dir, ".hidden-pkg/e.fake", "fn e calls target\n");
    write(&dir, "target_def.fake", "fn target\n");
    let index = open(&dir);
    (dir, index)
}

/// Sorted `relative_path:from_symbol` pairs, for terse assertions.
fn hits(index_hits: &[mct_index::RelationHit]) -> Vec<String> {
    let mut out: Vec<String> = index_hits
        .iter()
        .map(|h| format!("{}:{}", h.relative_path, h.from_symbol))
        .collect();
    out.sort();
    out
}

#[test]
fn indexed_relative_paths_use_forward_slashes_on_every_os() {
    // Every scope predicate below (`= path` / `LIKE path/%`) assumes this.
    let (_dir, index) = scoped_index();
    let all = hits(&index.find_callers("target").unwrap());
    assert!(
        all.contains(&"src/a.fake:a".to_string()),
        "unexpected path spelling: {all:?}"
    );
}

#[test]
fn scope_narrows_by_directory_prefix() {
    let (_dir, index) = scoped_index();
    let scoped = index
        .find_callers_scoped(
            "target",
            QueryScope {
                path: Some("src"),
                language: None,
            },
        )
        .unwrap();
    assert_eq!(hits(&scoped), vec!["src/a.fake:a", "src/b.fake:b"]);
}

fn assert_scoped_callers(path: &str, expected: &str) {
    let (_dir, index) = scoped_index();
    let scoped = index
        .find_callers_scoped(
            "target",
            QueryScope {
                path: Some(path),
                language: None,
            },
        )
        .unwrap();
    assert_eq!(hits(&scoped), vec![expected]);
}

#[test]
fn scope_narrows_by_exact_file() {
    assert_scoped_callers("src/a.fake", "src/a.fake:a");
}

#[test]
fn scope_narrows_by_language() {
    let (_dir, index) = scoped_index();
    let scoped = index
        .find_callers_scoped(
            "target",
            QueryScope {
                path: None,
                language: Some("other"),
            },
        )
        .unwrap();
    assert_eq!(hits(&scoped), vec!["libx/d.other:d"]);
}

#[test]
fn scope_combines_path_and_language_with_and() {
    let (_dir, index) = scoped_index();
    let both = index
        .find_callers_scoped(
            "target",
            QueryScope {
                path: Some("libx"),
                language: Some("other"),
            },
        )
        .unwrap();
    assert_eq!(hits(&both), vec!["libx/d.other:d"]);

    // Same directory, the other language: the two predicates are ANDed, not ORed.
    let contradictory = index
        .find_callers_scoped(
            "target",
            QueryScope {
                path: Some("src"),
                language: Some("other"),
            },
        )
        .unwrap();
    assert!(contradictory.is_empty(), "{contradictory:?}");
}

#[test]
fn scope_applies_to_find_symbol_and_find_references_and_find_calls_too() {
    let (_dir, index) = scoped_index();
    let defs = index
        .find_symbol_scoped(
            "a",
            QueryScope {
                path: Some("src"),
                language: None,
            },
        )
        .unwrap();
    assert_eq!(defs.len(), 1);
    assert_eq!(defs[0].relative_path, "src/a.fake");

    let out_of_scope = index
        .find_symbol_scoped(
            "a",
            QueryScope {
                path: Some("libx"),
                language: None,
            },
        )
        .unwrap();
    assert!(out_of_scope.is_empty(), "{out_of_scope:?}");

    let refs = index
        .find_references_scoped(
            "target",
            QueryScope {
                path: Some(".hidden-pkg"),
                language: None,
            },
        )
        .unwrap();
    assert_eq!(hits(&refs), vec![".hidden-pkg/e.fake:e"]);

    let calls = index
        .find_calls_scoped(
            "a",
            QueryScope {
                path: Some("libx"),
                language: None,
            },
        )
        .unwrap();
    assert!(
        calls.is_empty(),
        "`a` is defined in src/, not libx/: {calls:?}"
    );
}

/// The compatibility guarantee: an empty scope must reproduce the unscoped
/// method exactly, since 228 existing call sites depend on it.
#[test]
fn default_scope_returns_exactly_what_the_unscoped_method_returns() {
    let (_dir, index) = scoped_index();
    let empty = QueryScope::default();
    assert!(empty.is_empty());

    let debug = |v: &[mct_index::RelationHit]| format!("{v:?}");

    assert_eq!(
        debug(&index.find_callers("target").unwrap()),
        debug(&index.find_callers_scoped("target", empty).unwrap())
    );
    assert_eq!(
        debug(&index.find_references("target").unwrap()),
        debug(&index.find_references_scoped("target", empty).unwrap())
    );
    assert_eq!(
        debug(&index.find_calls("a").unwrap()),
        debug(&index.find_calls_scoped("a", empty).unwrap())
    );
    assert_eq!(
        format!("{:?}", index.find_symbol("target").unwrap()),
        format!("{:?}", index.find_symbol_scoped("target", empty).unwrap())
    );

    for depth in [1u32, 3] {
        assert_eq!(
            debug(&index.find_callers_bfs("target", depth, 50, 0).unwrap()),
            debug(
                &index
                    .find_callers_bfs_scoped("target", depth, 50, 0, empty)
                    .unwrap()
            )
        );
        assert_eq!(
            debug(&index.find_calls_bfs("a", depth, 50, 0).unwrap()),
            debug(
                &index
                    .find_calls_bfs_scoped("a", depth, 50, 0, empty)
                    .unwrap()
            )
        );
        assert_eq!(
            debug(&index.find_references_bfs("target", depth, 50, 0).unwrap()),
            debug(
                &index
                    .find_references_bfs_scoped("target", depth, 50, 0, empty)
                    .unwrap()
            )
        );
    }
}

/// `a` (in `src/`) calls `b` (in `libx/`), which calls `c`. Scoped to
/// `src/`, hop 1 is scoped and the walk then follows exact symbol ids into
/// `libx/`, so the depth-2 hit is still reported.
fn two_hop_index() -> (PathBuf, Index) {
    let dir = tempdir();
    write(&dir, "src/a.fake", "fn a calls b\n");
    write(&dir, "libx/b.fake", "fn b calls c\n");
    write(&dir, "libx/c.fake", "fn c\n");
    let index = open(&dir);
    (dir, index)
}

#[test]
fn bfs_applies_the_scope_to_the_first_hop_only() {
    let (_dir, index) = two_hop_index();

    // Unscoped: both hops are reported.
    let unscoped = index.find_calls_bfs("a", 3, 50, 0).unwrap();
    assert_eq!(hits(&unscoped), vec!["libx/b.fake:b", "src/a.fake:a"]);

    // Scoped to src/: hop 1 is in scope; hop 2 follows `b`'s id into libx/.
    let scoped = index
        .find_calls_bfs_scoped(
            "a",
            3,
            50,
            0,
            QueryScope {
                path: Some("src"),
                language: None,
            },
        )
        .unwrap();
    assert_eq!(hits(&scoped), vec!["libx/b.fake:b", "src/a.fake:a"]);
    assert_eq!((scoped[0].depth, scoped[1].depth), (1, 2));
}

#[test]
fn bfs_scope_by_language_applies_to_the_first_hop_only() {
    let dir = tempdir();
    write(&dir, "src/a.fake", "fn a calls other:b\n");
    write(&dir, "src/b.other", "fn b calls fake:c\n");
    write(&dir, "src/c.fake", "fn c\n");
    let index = open(&dir);

    assert_eq!(index.find_calls_bfs("a", 3, 50, 0).unwrap().len(), 2);

    let scoped = index
        .find_calls_bfs_scoped(
            "a",
            3,
            50,
            0,
            QueryScope {
                path: None,
                language: Some("fake"),
            },
        )
        .unwrap();
    assert_eq!(hits(&scoped), vec!["src/a.fake:a", "src/b.other:b"]);
}

#[test]
fn path_is_directory_uses_the_filesystem_not_the_dot_heuristic() {
    let (dir, index) = scoped_index();

    // A dot-prefixed directory: the old `contains('.')` heuristic called this
    // a file and silently matched nothing (§B5).
    assert!(index.path_is_directory(".hidden-pkg"));
    assert!(index.path_is_directory("src"));

    // A dotted file is still a file.
    assert!(!index.path_is_directory("src/a.fake"));
    assert!(!index.path_is_directory("target_def.fake"));

    // A dotted directory with no leading dot, e.g. a version-named folder.
    fs::create_dir_all(dir.join("v1.2")).unwrap();
    assert!(index.path_is_directory("v1.2"));

    // A path that does not exist is not a directory.
    assert!(!index.path_is_directory("nope"));
}

#[test]
fn list_symbols_on_a_dot_prefixed_directory_returns_its_symbols() {
    let (_dir, index) = scoped_index();
    let entries = index.list_symbols(".hidden-pkg", None, None).unwrap();
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(entries[0].name, "e");
    assert_eq!(entries[0].relative_path, ".hidden-pkg/e.fake");
}

#[test]
fn symbols_at_returns_the_rows_of_those_places_in_symbols_in_files_order() {
    let (_dir, index) = scoped_index();
    let all = index.list_symbols(".", None, None).unwrap();
    let paths: Vec<&str> = all.iter().map(|e| e.relative_path.as_str()).collect();
    let every = index.symbols_in_files(&paths).unwrap();
    let places: Vec<(&str, u32, u32)> = every
        .iter()
        .step_by(2)
        .map(|h| (h.relative_path.as_str(), h.line, h.column))
        .collect();
    let wanted: Vec<_> = every
        .iter()
        .filter(|h| places.contains(&(h.relative_path.as_str(), h.line, h.column)))
        .map(|h| h.id)
        .collect();
    let got: Vec<_> = index
        .symbols_at(&places)
        .unwrap()
        .iter()
        .map(|h| h.id)
        .collect();
    assert!(!wanted.is_empty());
    assert_eq!(got, wanted);
    assert!(index.symbols_at(&[("nope.fake", 1, 1)]).unwrap().is_empty());
}

#[test]
fn list_symbols_page_is_the_counted_prefix_of_the_full_listing() {
    let (_dir, index) = scoped_index();
    for path in [".", ".hidden-pkg", "nope"] {
        let all = index.list_symbols(path, None, None).unwrap();
        for limit in [0, 1, 50] {
            let (total, page) = index.list_symbols_page(path, None, None, limit).unwrap();
            assert_eq!(total, all.len(), "{path} {limit}");
            assert_eq!(
                format!("{page:?}"),
                format!("{:?}", &all[..all.len().min(limit)]),
                "{path} {limit}"
            );
        }
    }
}

#[test]
fn list_symbols_on_a_dotted_directory_created_after_indexing_still_matches_it() {
    let dir = tempdir();
    write(&dir, "v1.2/a.fake", "fn a\n");
    let index = open(&dir);
    let entries = index.list_symbols("v1.2", None, None).unwrap();
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(entries[0].relative_path, "v1.2/a.fake");
}

#[test]
fn list_symbols_falls_back_to_the_string_heuristic_for_a_deleted_path() {
    let dir = tempdir();
    write(&dir, "src/a.fake", "fn a\n");
    let index = open(&dir);

    // The file is gone from disk but still indexed (no reindex since): the
    // filesystem can't classify it, so the last-segment heuristic decides,
    // exactly as it always did.
    fs::remove_file(dir.join("src").join("a.fake")).unwrap();
    let entries = index.list_symbols("src/a.fake", None, None).unwrap();
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(entries[0].name, "a");
}

#[test]
fn scope_resolves_a_dot_prefixed_directory_as_a_prefix_too() {
    assert_scoped_callers(".hidden-pkg", ".hidden-pkg/e.fake:e");
}

#[test]
fn fan_in_counts_matches_find_callers_len_for_every_name() {
    let dir = tempdir();
    write(&dir, "src/a.fake", "fn a calls target\n");
    write(&dir, "src/b.fake", "fn b calls target\n");
    write(&dir, "libx/c.fake", "fn c calls target\nfn c2 calls a\n");
    write(&dir, "libx/d.other", "fn d calls a\n");
    write(&dir, "lonely.fake", "fn lonely\n");
    let index = open(&dir);

    let counts = index.fan_in_counts().unwrap();
    for name in ["target", "a", "b", "c", "d", "lonely"] {
        let expected = index.find_callers(name).unwrap().len();
        let actual = counts.get(name).copied().unwrap_or(0);
        assert_eq!(actual, expected, "fan-in mismatch for `{name}`");
    }
    assert_eq!(counts.get("target").copied(), Some(3));
    assert_eq!(counts.get("a").copied(), Some(2));
    assert_eq!(counts.get("lonely").copied(), None);

    // Nothing that is not a `calls` relation leaks in, and no name is missing.
    let named: Vec<&String> = counts.keys().collect();
    assert_eq!(named.len(), 2, "{counts:?}");
}

#[test]
fn reference_counts_matches_find_references_len_for_every_name() {
    let dir = tempdir();
    write(&dir, "src/a.fake", "fn a calls target\n");
    write(&dir, "src/b.fake", "fn b calls target\n");
    write(&dir, "libx/c.fake", "fn c calls target\nfn c2 calls a\n");
    write(&dir, "lonely.fake", "fn lonely\n");
    let index = open(&dir);

    let counts = index.reference_counts().unwrap();
    for name in ["target", "a", "c2", "lonely"] {
        let expected = index.find_references(name).unwrap().len();
        let actual = counts.get(name).copied().unwrap_or(0);
        assert_eq!(actual, expected, "reference mismatch for `{name}`");
    }
    assert_eq!(counts.get("target").copied(), Some(3));
    assert_eq!(counts.get("a").copied(), Some(1));
    // Never referenced anywhere: absent from the map entirely.
    assert_eq!(counts.get("lonely").copied(), None);
    assert!(!counts.contains_key("c2"));
}

#[test]
fn find_dependencies_returns_only_the_non_call_relations_a_symbol_makes() {
    let dir = tempdir();
    write(
        &dir,
        "src/a.fake",
        "fn a imports config\nfn a calls helper\n",
    );
    write(&dir, "libx/b.other", "fn a imports other_config\n");
    write(&dir, "src/c.fake", "fn c imports a\n");
    let index = open(&dir);

    let deps = index
        .find_dependencies_scoped("a", QueryScope::default())
        .unwrap();
    let mut targets: Vec<String> = deps
        .iter()
        .map(|h| format!("{}:{}->{}", h.relative_path, h.kind, h.to_name))
        .collect();
    targets.sort();
    // The call to `helper` belongs to find_calls, and `c imports a` is a
    // reference *to* `a`, not one it makes.
    assert_eq!(
        targets,
        vec![
            "libx/b.other:imports->other_config",
            "src/a.fake:imports->config"
        ]
    );

    let scoped = index
        .find_dependencies_scoped(
            "a",
            QueryScope {
                path: Some("src"),
                language: None,
            },
        )
        .unwrap();
    assert_eq!(hits(&scoped), vec!["src/a.fake:a"]);
}

#[test]
fn directory_scopes_treat_percent_and_underscore_literally() {
    use mct_index::QueryScope;
    let dir = tempdir();
    for path in [
        "foo_bar/a.fake",
        "fooXbar/b.fake",
        "percent%/a.fake",
        "percentXYZ/b.fake",
    ] {
        write(&dir, path, "fn wanted\n");
    }
    let index = open(&dir);
    for prefix in ["foo_bar", "percent%"] {
        let listed = index.list_symbols(prefix, Some("function"), None).unwrap();
        assert_eq!(listed.len(), 1);
        assert!(listed[0].relative_path.starts_with(prefix));
        let found = index
            .find_symbol_scoped(
                "wanted",
                QueryScope {
                    path: Some(prefix),
                    language: None,
                },
            )
            .unwrap();
        assert_eq!(found.len(), 1);
    }
}

#[test]
fn a_directory_scope_spelled_with_a_trailing_slash_or_a_leading_dot_slash_still_narrows() {
    // `src/`, `./src` and `./src/` name the same directory as `src`; `./`
    // and `.` name the project root, i.e. no narrowing.
    let (_dir, index) = scoped_index();
    let all = hits(&index.find_callers("target").unwrap());
    for path in ["src/", "./src", "./src/", "src//"] {
        let scoped = index
            .find_callers_scoped(
                "target",
                QueryScope {
                    path: Some(path),
                    language: None,
                },
            )
            .unwrap();
        assert_eq!(
            hits(&scoped),
            vec!["src/a.fake:a", "src/b.fake:b"],
            "{path}"
        );
        let listed: Vec<String> = index
            .list_symbols(path, None, None)
            .unwrap()
            .into_iter()
            .map(|e| e.relative_path)
            .collect();
        assert_eq!(listed, ["src/a.fake", "src/b.fake"], "{path}");
    }
    for path in ["./", "."] {
        let scoped = index
            .find_callers_scoped(
                "target",
                QueryScope {
                    path: Some(path),
                    language: None,
                },
            )
            .unwrap();
        assert_eq!(hits(&scoped), all, "{path}");
    }
    let file = index
        .find_callers_scoped(
            "target",
            QueryScope {
                path: Some("./src/a.fake"),
                language: None,
            },
        )
        .unwrap();
    assert_eq!(hits(&file), vec!["src/a.fake:a"]);
}
