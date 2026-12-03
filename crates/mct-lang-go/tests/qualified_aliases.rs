//! A Go declaration answers to its package-qualified name, as other
//! packages write it: `billing.Invoice`, `billing.Invoice.Total` for a
//! method.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use mct_lang_go::GoParser;

#[test]
fn a_qualified_query_finds_the_declaration_by_its_qualified_name() {
    let hits = mct_corpus::qualified_search(
        Arc::new(GoParser),
        &[
        ("billing/invoice.go", "package billing\n\ntype Invoice struct {\n\tAmount int\n}\n\nfunc (i Invoice) Total() int { return i.Amount }\n\nfunc Parse(text string) Invoice { return Invoice{} }\n"),
        ("legacy/invoice.go", "package legacy\n\ntype Invoice struct{}\n"),
        ],
        &["billing.Invoice", "legacy.Invoice", "billing.Invoice.Total", "billing.Parse"],
    );
    assert_eq!(
        hits,
        [
            // billing.Invoice
            "billing/invoice.go:3 struct Invoice",
            // legacy.Invoice
            "legacy/invoice.go:3 struct Invoice",
            // billing.Invoice.Total
            "billing/invoice.go:7 method Total",
            // billing.Parse
            "billing/invoice.go:9 function Parse",
        ]
    );
}
