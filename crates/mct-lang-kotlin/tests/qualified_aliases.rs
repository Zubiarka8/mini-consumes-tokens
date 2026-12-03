//! A Kotlin declaration answers to its package-qualified name: a class, its
//! members, a top-level function.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use mct_lang_kotlin::KotlinParser;

#[test]
fn a_qualified_query_finds_the_declaration_by_its_qualified_name() {
    let hits = mct_corpus::qualified_search(
        Arc::new(KotlinParser),
        &[
        ("src/billing/Invoice.kt", "package com.acme.billing\n\nclass Invoice {\n    fun total(): Int = 0\n}\n\nfun parse(text: String): Invoice = Invoice()\n"),
        ("src/legacy/Invoice.kt", "package com.acme.legacy\n\nclass Invoice\n"),
        ],
        &["com.acme.billing.Invoice", "com.acme.legacy.Invoice", "billing.Invoice.total", "com.acme.billing.parse"],
    );
    assert_eq!(
        hits,
        [
            // com.acme.billing.Invoice
            "src/billing/Invoice.kt:3 class Invoice",
            // com.acme.legacy.Invoice
            "src/legacy/Invoice.kt:3 class Invoice",
            // billing.Invoice.total
            "src/billing/Invoice.kt:4 method total",
            // com.acme.billing.parse
            "src/billing/Invoice.kt:7 function parse",
        ]
    );
}
