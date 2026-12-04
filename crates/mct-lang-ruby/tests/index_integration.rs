//! Runs the real `mct-index` pipeline (LanguageRegistry -> reindex ->
//! find_symbol / find_calls / find_callers / find_references) over a small
//! multi-file Ruby project, with only `RubyParser` registered.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content (see crates/mct-lang-ruby/src/ for that policy).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::sync::Arc;

use mct_index::Index;
use mct_lang_ruby::RubyParser;

fn open_indexed() -> Index {
    mct_corpus::open_indexed(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/shop"),
        Arc::new(RubyParser),
        3,
        "main.rb, lib/cart.rb and lib/logger.rb should parse cleanly",
    )
}

#[test]
fn find_symbol_locates_classes_and_methods_across_files() {
    let index = open_indexed();

    let cart = index.find_symbol("Cart").unwrap();
    assert_eq!(cart.len(), 1, "{cart:?}");
    assert_eq!(cart[0].relative_path, "lib/cart.rb");
    assert_eq!(cart[0].kind, "class");
    assert_eq!(cart[0].language, "ruby");

    let log = index.find_symbol("log").unwrap();
    assert_eq!(log.len(), 1, "{log:?}");
    assert_eq!(log[0].relative_path, "lib/logger.rb");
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
            ("lib/cart.rb".to_string(), "add".to_string()),
            ("lib/cart.rb".to_string(), "remove".to_string()),
            ("lib/logger.rb".to_string(), "warn".to_string()),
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
fn require_relative_is_an_import_reference() {
    let index = open_indexed();

    let imports: Vec<_> = index
        .find_references("lib/cart")
        .unwrap()
        .into_iter()
        .filter(|r| r.kind == "imports")
        .map(|r| r.relative_path)
        .collect();
    assert_eq!(imports, ["main.rb"]);
}
