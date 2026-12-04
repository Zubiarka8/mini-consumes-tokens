//! Runs the real `mct-index` pipeline (LanguageRegistry -> reindex ->
//! find_symbol / find_calls / find_callers / find_references) over a small
//! multi-file R project, with only `RParser` registered.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content (see crates/mct-lang-r/src/ for that policy).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::sync::Arc;

use mct_index::Index;
use mct_lang_r::RParser;

fn open_indexed() -> Index {
    mct_corpus::open_indexed(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/shop"),
        Arc::new(RParser),
        3,
        "main.R, R/cart.R and R/logger.R should parse cleanly",
    )
}

#[test]
fn find_symbol_locates_classes_and_methods_across_files() {
    let index = open_indexed();

    let cart: Vec<_> = index
        .find_symbol("Cart")
        .unwrap()
        .into_iter()
        .filter(|s| s.kind == "class")
        .collect();
    assert_eq!(cart.len(), 1, "{cart:?}");
    assert_eq!(cart[0].relative_path, "R/cart.R");
    assert_eq!(cart[0].kind, "class");
    assert_eq!(cart[0].language, "r");

    let log = index.find_symbol("log").unwrap();
    assert_eq!(log.len(), 1, "{log:?}");
    assert_eq!(log[0].relative_path, "R/logger.R");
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
            ("R/cart.R".to_string(), "add".to_string()),
            ("R/cart.R".to_string(), "remove".to_string()),
            ("R/logger.R".to_string(), "warn".to_string()),
        ]
    );
}

#[test]
fn find_calls_lists_what_a_function_calls() {
    let index = open_indexed();

    let calls: Vec<_> = index
        .find_calls("checkout")
        .unwrap()
        .into_iter()
        .map(|r| r.to_name)
        .collect();
    // `Cart$new(…)` calls `Cart`; `cart$add(item)` calls `add`.
    assert!(calls.contains(&"Cart".to_string()), "got: {calls:?}");
    assert!(calls.contains(&"Logger".to_string()), "got: {calls:?}");
    assert!(calls.contains(&"add".to_string()), "got: {calls:?}");
}

#[test]
fn source_is_an_import_reference() {
    let index = open_indexed();

    let imports: Vec<_> = index
        .find_references("cart")
        .unwrap()
        .into_iter()
        .filter(|r| r.kind == "imports")
        .map(|r| r.relative_path)
        .collect();
    assert_eq!(imports, ["main.R"]);
}
