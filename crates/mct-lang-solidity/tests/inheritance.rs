//! Contracts, subcontracts and their parents through the real index:
//! `contract Dog is Animal, Walkable` extends both across files, a base
//! constructor run from a header or an `is` list is a call, and each
//! override belongs to its contract.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::sync::Arc;

use mct_index::Index;
use mct_lang_solidity::SolidityParser;

fn open_indexed() -> Index {
    mct_corpus::open_indexed(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/zoo"),
        Arc::new(SolidityParser),
        3,
        "Animal.sol, Walkable.sol and pets/Dog.sol should parse cleanly",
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
fn subcontracts_extend_their_parents() {
    let index = open_indexed();
    assert_eq!(
        references(&index, "Animal", "extends"),
        [("pets/Dog.sol".to_string(), "Dog".to_string())]
    );
    assert_eq!(
        references(&index, "Walkable", "extends"),
        [("pets/Dog.sol".to_string(), "Dog".to_string())]
    );
    assert_eq!(
        references(&index, "Dog", "extends"),
        [("pets/Dog.sol".to_string(), "Puppy".to_string())]
    );
}

#[test]
fn each_override_belongs_to_its_contract() {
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
    let mut walk: Vec<_> = index
        .find_symbol("walk")
        .unwrap()
        .into_iter()
        .map(|s| s.parent.unwrap_or_default())
        .collect();
    walk.sort();
    assert_eq!(walk, ["Dog", "Walkable"]);
}

#[test]
fn base_constructors_super_and_sibling_calls_are_callers() {
    let index = open_indexed();
    // `constructor(…) Animal(initial)` and `contract Puppy is Dog("puppy")`.
    assert_eq!(callers(&index, "Animal"), ["constructor"]);
    assert_eq!(callers(&index, "Dog"), ["Puppy"]);
    // `super.speak()` calls `speak`.
    assert_eq!(callers(&index, "speak"), ["speak"]);
    assert_eq!(callers(&index, "bark"), ["speak", "speak"]);
}

#[test]
fn relative_imports_resolve_to_the_imported_file() {
    let index = open_indexed();
    for (module, file) in [("Animal", "Animal.sol"), ("Walkable", "Walkable.sol")] {
        assert_eq!(
            mct_corpus::import_hits_from(&index, "pets/Dog.sol", module),
            [(mct_index::Resolution::Resolved, Some(file.to_string()))]
        );
    }
}
