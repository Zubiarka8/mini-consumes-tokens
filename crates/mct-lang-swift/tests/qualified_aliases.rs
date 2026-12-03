//! Swift names no namespace in source (a module is a build target), so a
//! member or nested type answers to its type-qualified name only:
//! `Invoice.Line.amount`.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use mct_lang_swift::SwiftParser;

#[test]
fn a_qualified_query_finds_the_declaration_by_its_qualified_name() {
    let hits = mct_corpus::qualified_search(
        Arc::new(SwiftParser),
        &[
        ("Sources/Invoice.swift", "struct Invoice {\n    struct Line {\n        func amount() -> Int { return 0 }\n    }\n    func total() -> Int { return 0 }\n}\n"),
        ("Sources/Order.swift", "struct Order {\n    func total() -> Int { return 1 }\n}\n"),
        ],
        &["Invoice.Line.amount", "Invoice.total", "Order.total"],
    );
    assert_eq!(
        hits,
        [
            // Invoice.Line.amount
            "Sources/Invoice.swift:3 method amount",
            // Invoice.total
            "Sources/Invoice.swift:5 method total",
            // Order.total
            "Sources/Order.swift:2 method total",
        ]
    );
}
