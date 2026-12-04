//! Classes, subclasses and their parents through the real index: R6
//! `inherit = Animal` and reference-class `contains = "Walker"` extend
//! across files, each override belongs to its class, and `super$f()`,
//! `callSuper()` and `Cls$new()` are calls.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::sync::Arc;

use mct_index::Index;
use mct_lang_r::RParser;

fn open_indexed() -> Index {
    mct_corpus::open_indexed(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/zoo"),
        Arc::new(RParser),
        3,
        "animal.R, R/dog.R and main.R should parse cleanly",
    )
}

fn references(index: &Index, name: &str, kind: &str) -> Vec<(String, String)> {
    let mut hits: Vec<_> = index
        .find_references(name)
        .unwrap()
        .into_iter()
        .filter(|h| h.kind == kind)
        .map(|h| (h.relative_path, h.from_symbol))
        .collect();
    hits.sort();
    hits
}

fn callers(index: &Index, name: &str) -> Vec<String> {
    let mut callers: Vec<_> = index
        .find_callers(name)
        .unwrap()
        .into_iter()
        .map(|h| h.from_symbol)
        .collect();
    callers.sort();
    callers
}

#[test]
fn subclasses_extend_their_parent_class() {
    let index = open_indexed();
    assert_eq!(
        references(&index, "Animal", "extends"),
        [("R/dog.R".to_string(), "Dog".to_string())]
    );
    assert_eq!(
        references(&index, "Walker", "extends"),
        [("R/dog.R".to_string(), "Pup".to_string())]
    );
}

#[test]
fn each_override_belongs_to_its_class() {
    let index = open_indexed();
    let parents = |name| {
        let mut found: Vec<_> = index
            .find_symbol(name)
            .unwrap()
            .into_iter()
            .map(|s| (s.kind, s.parent.unwrap_or_default()))
            .collect();
        found.sort();
        found
    };
    assert_eq!(
        parents("speak"),
        [
            ("method".to_string(), "Animal".to_string()),
            ("method".to_string(), "Dog".to_string()),
        ]
    );
    assert_eq!(
        parents("walk"),
        [
            ("method".to_string(), "Pup".to_string()),
            ("method".to_string(), "Walker".to_string()),
        ]
    );
}

#[test]
fn super_constructor_and_sibling_calls_are_callers() {
    let index = open_indexed();
    // `super$speak()` calls `speak`; `rex$speak()` too.
    assert_eq!(callers(&index, "speak"), ["main", "speak"]);
    assert_eq!(callers(&index, "bark"), ["speak"]);
    assert_eq!(callers(&index, "super"), ["walk"]);
    // `Dog$new(…)` and `new("Pup")`.
    assert_eq!(callers(&index, "Dog"), ["main"]);
    assert_eq!(callers(&index, "Pup"), ["main"]);
}

#[test]
fn sourced_files_resolve_from_the_project_root() {
    let index = open_indexed();
    assert_eq!(
        mct_corpus::import_hits_from(&index, "main.R", "dog"),
        [(mct_index::Resolution::Resolved, Some("R/dog.R".to_string()))]
    );
    assert_eq!(
        mct_corpus::import_hits_from(&index, "R/dog.R", "animal"),
        [(
            mct_index::Resolution::Resolved,
            Some("animal.R".to_string())
        )]
    );
}
