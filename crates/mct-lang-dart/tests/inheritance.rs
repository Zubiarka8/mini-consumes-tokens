//! Classes, subclasses and their parent classes through the real index:
//! `class Dog extends Animal` extends `Animal` across files, `with Walkable`
//! implements a mixin, and each method belongs to its class.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::sync::Arc;

use mct_index::Index;
use mct_lang_dart::DartParser;

fn open_indexed() -> Index {
    mct_corpus::open_indexed(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/zoo"),
        Arc::new(DartParser),
        3,
        "animal.dart, dog.dart and walkable.dart should parse cleanly",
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

#[test]
fn subclasses_extend_their_parent_class() {
    let index = open_indexed();
    assert_eq!(
        references(&index, "Animal", "extends"),
        [("dog.dart".to_string(), "Dog".to_string())]
    );
    assert_eq!(
        references(&index, "Dog", "extends"),
        [("dog.dart".to_string(), "Puppy".to_string())]
    );
    assert_eq!(
        references(&index, "Walkable", "implements"),
        [("dog.dart".to_string(), "Dog".to_string())]
    );
}

#[test]
fn each_override_belongs_to_its_class() {
    let index = open_indexed();
    let mut speak: Vec<_> = index
        .find_symbol("speak")
        .unwrap()
        .into_iter()
        .map(|s| (s.kind, s.parent.unwrap_or_default()))
        .collect();
    speak.sort();
    assert_eq!(
        speak,
        [
            ("method".to_string(), "Animal".to_string()),
            ("method".to_string(), "Dog".to_string()),
            ("method".to_string(), "Puppy".to_string()),
        ]
    );
    let walk = index.find_symbol("walk").unwrap();
    assert_eq!(walk[0].parent.as_deref(), Some("Walkable"));
}

#[test]
fn super_and_sibling_calls_are_callers() {
    let index = open_indexed();
    let mut callers: Vec<_> = index
        .find_callers("bark")
        .unwrap()
        .into_iter()
        .map(|h| h.from_symbol)
        .collect();
    callers.sort();
    assert_eq!(callers, ["speak", "speak"]);
    let supers: Vec<_> = index
        .find_callers("super")
        .unwrap()
        .into_iter()
        .map(|h| h.from_symbol)
        .collect();
    assert_eq!(supers, ["Dog", "Puppy"]);
}

#[test]
fn relative_imports_resolve_to_the_imported_file() {
    let index = open_indexed();
    assert_eq!(
        mct_corpus::import_hits_from(&index, "dog.dart", "animal"),
        [(
            mct_index::Resolution::Resolved,
            Some("animal.dart".to_string())
        )]
    );
    assert_eq!(
        mct_corpus::import_hits_from(&index, "dog.dart", "walkable"),
        [(
            mct_index::Resolution::Resolved,
            Some("walkable.dart".to_string())
        )]
    );
}
