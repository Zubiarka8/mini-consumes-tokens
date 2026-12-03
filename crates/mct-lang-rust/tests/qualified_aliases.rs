//! A Rust item answers to its module path, from the file's place under
//! `src/` and its inline `mod`s: `crate::billing::Invoice` (or without
//! `crate::`), an impl's method as `billing::Invoice::total`.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use mct_lang_rust::RustParser;

#[test]
fn a_qualified_query_finds_the_declaration_by_its_qualified_name() {
    let hits = mct_corpus::qualified_search(
        Arc::new(RustParser),
        &[
        ("src/billing/mod.rs", "pub struct Invoice {\n    pub amount: u32,\n}\n\nimpl Invoice {\n    pub fn total(&self) -> u32 {\n        self.amount\n    }\n}\n\npub mod tax {\n    pub fn rate() -> u32 {\n        2\n    }\n}\n"),
        ("src/legacy.rs", "pub struct Invoice;\n"),
        ],
        &["crate::billing::Invoice", "legacy::Invoice", "billing::Invoice::total", "billing::tax::rate"],
    );
    assert_eq!(
        hits,
        [
            // crate::billing::Invoice
            "src/billing/mod.rs:1 struct Invoice",
            // legacy::Invoice
            "src/legacy.rs:1 struct Invoice",
            // billing::Invoice::total
            "src/billing/mod.rs:6 method total",
            // billing::tax::rate
            "src/billing/mod.rs:12 function rate",
        ]
    );
}
