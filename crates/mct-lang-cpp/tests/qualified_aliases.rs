//! A C++ declaration answers to its namespace-qualified name, written with
//! `::` (a leading `::` too) or `.`: nested namespaces, classes, members.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use mct_lang_cpp::CppParser;

#[test]
fn a_qualified_query_finds_the_declaration_by_its_qualified_name() {
    let hits = mct_corpus::qualified_search(
        Arc::new(CppParser),
        &[
        ("src/billing.hpp", "namespace acme {\nnamespace billing {\nclass Invoice {\npublic:\n    int total() const;\n};\nint parse(const char* text);\n}\n}\n"),
        ("src/legacy.hpp", "namespace acme::legacy {\nclass Invoice {};\n}\n"),
        ],
        &["acme::billing::Invoice", "::acme::legacy::Invoice", "billing::Invoice::total", "acme.billing.parse"],
    );
    assert_eq!(
        hits,
        [
            // acme::billing::Invoice
            "src/billing.hpp:3 class Invoice",
            // ::acme::legacy::Invoice
            "src/legacy.hpp:2 class Invoice",
            // billing::Invoice::total
            "src/billing.hpp:5 method total",
            // acme.billing.parse
            "src/billing.hpp:7 function parse",
        ]
    );
}
