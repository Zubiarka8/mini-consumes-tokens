//! Runs the real `mct-index` pipeline (LanguageRegistry -> reindex ->
//! find_symbol / find_calls / find_callers / find_references) over a small
//! multi-file Solidity project, with only `SolidityParser` registered.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content (see crates/mct-lang-solidity/src/ for that policy).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::sync::Arc;

use mct_index::Index;
use mct_lang_solidity::SolidityParser;

fn open_indexed() -> Index {
    mct_corpus::open_indexed(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/shop"),
        Arc::new(SolidityParser),
        3,
        "Shop.sol, contracts/Cart.sol and contracts/Logger.sol should parse cleanly",
    )
}

#[test]
fn find_symbol_locates_contracts_and_functions_across_files() {
    let index = open_indexed();

    // `Cart.sol` is also a file module named `Cart`; the contract is the class.
    let cart: Vec<_> = index
        .find_symbol("Cart")
        .unwrap()
        .into_iter()
        .filter(|s| s.kind != "module")
        .collect();
    assert_eq!(cart.len(), 1, "{cart:?}");
    assert_eq!(cart[0].relative_path, "contracts/Cart.sol");
    assert_eq!(cart[0].kind, "class");
    assert_eq!(cart[0].language, "solidity");

    let log = index.find_symbol("log").unwrap();
    assert_eq!(log.len(), 1, "{log:?}");
    assert_eq!(log[0].relative_path, "contracts/Logger.sol");
    assert_eq!(log[0].kind, "method");
    assert_eq!(log[0].parent.as_deref(), Some("Logger"));
}

#[test]
fn find_callers_reaches_call_sites_in_other_files() {
    let index = open_indexed();

    let mut callers: Vec<_> = index
        .find_callers("log")
        .unwrap()
        .into_iter()
        .map(|r| (r.relative_path, r.from_symbol))
        .collect();
    callers.sort();
    assert_eq!(
        callers,
        [
            ("contracts/Cart.sol".to_string(), "add".to_string()),
            ("contracts/Cart.sol".to_string(), "remove".to_string()),
            ("contracts/Logger.sol".to_string(), "warn".to_string()),
        ]
    );
}

#[test]
fn find_calls_lists_what_a_method_calls() {
    let index = open_indexed();

    let calls: Vec<_> = index
        .find_calls("checkout")
        .unwrap()
        .into_iter()
        .map(|r| r.to_name)
        .collect();
    assert!(calls.contains(&"Cart".to_string()), "got: {calls:?}");
    assert!(calls.contains(&"add".to_string()), "got: {calls:?}");
}

#[test]
fn import_is_a_reference_to_the_path() {
    let index = open_indexed();

    let imports: Vec<_> = index
        .find_references("./contracts/Cart.sol")
        .unwrap()
        .into_iter()
        .filter(|r| r.kind == "imports")
        .map(|r| r.relative_path)
        .collect();
    assert_eq!(imports, ["Shop.sol"]);
}
