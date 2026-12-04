//! Classes, subclasses and their parent classes through the real index:
//! `class Dog < Animal` extends `Animal` across files, `include` implements
//! a module, and each method belongs to its class.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::sync::Arc;

use mct_index::Index;
use mct_lang_ruby::RubyParser;

fn open_indexed() -> Index {
    mct_corpus::open_indexed(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/zoo"),
        Arc::new(RubyParser),
        3,
        "animal.rb, dog.rb and walkable.rb should parse cleanly",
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
        [("dog.rb".to_string(), "Dog".to_string())]
    );
    assert_eq!(
        references(&index, "Dog", "extends"),
        [("dog.rb".to_string(), "Puppy".to_string())]
    );
    assert_eq!(
        references(&index, "Walkable", "implements"),
        [("dog.rb".to_string(), "Dog".to_string())]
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
        .find_calls("initialize")
        .unwrap()
        .into_iter()
        .filter(|h| h.relative_path == "dog.rb")
        .map(|h| h.to_name)
        .collect();
    assert_eq!(supers, ["super"]);
}

#[test]
fn require_relative_resolves_to_the_required_file() {
    let index = open_indexed();
    assert_eq!(
        mct_corpus::import_hits_from(&index, "dog.rb", "animal"),
        [(
            mct_index::Resolution::Resolved,
            Some("animal.rb".to_string())
        )]
    );
    assert_eq!(
        mct_corpus::import_hits_from(&index, "dog.rb", "walkable"),
        [(
            mct_index::Resolution::Resolved,
            Some("walkable.rb".to_string())
        )]
    );
}
