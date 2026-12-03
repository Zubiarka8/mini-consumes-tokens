//! A Java declaration answers to its package-qualified name, nested types
//! included: `com.acme.billing.Invoice.Line.amount`, or any trailing part
//! of it. A local has no qualified name.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use mct_lang_java::JavaParser;

#[test]
fn a_qualified_query_finds_the_declaration_by_its_qualified_name() {
    let hits = mct_corpus::qualified_search(
        Arc::new(JavaParser),
        &[
        ("src/com/acme/billing/Invoice.java", "package com.acme.billing;\n\npublic class Invoice {\n    public static final int LIMIT = 3;\n    public int total() { return 0; }\n    public static class Line {\n        public int amount() { int local = 1; return local; }\n    }\n}\n"),
        ("src/com/acme/legacy/Invoice.java", "package com.acme.legacy;\n\npublic class Invoice {}\n"),
        ],
        &["com.acme.billing.Invoice", "com.acme.legacy.Invoice", "billing.Invoice.total", "Invoice.Line.amount", "Invoice.LIMIT"],
    );
    assert_eq!(
        hits,
        [
            // com.acme.billing.Invoice
            "src/com/acme/billing/Invoice.java:3 class Invoice",
            // com.acme.legacy.Invoice
            "src/com/acme/legacy/Invoice.java:3 class Invoice",
            // billing.Invoice.total
            "src/com/acme/billing/Invoice.java:5 method total",
            // Invoice.Line.amount
            "src/com/acme/billing/Invoice.java:7 method amount",
            // Invoice.LIMIT
            "src/com/acme/billing/Invoice.java:4 constant LIMIT",
        ]
    );
}
