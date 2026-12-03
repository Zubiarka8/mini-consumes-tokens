//! A C# declaration answers to its namespace-qualified name, written with
//! `.` (or `global::`), nested types included.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use mct_lang_csharp::CSharpParser;

#[test]
fn a_qualified_query_finds_the_declaration_by_its_qualified_name() {
    let hits = mct_corpus::qualified_search(
        Arc::new(CSharpParser),
        &[
        ("src/Billing/Invoice.cs", "namespace Acme.Billing\n{\n    public class Invoice\n    {\n        public int Total() { return 0; }\n        public class Line { }\n    }\n}\n"),
        ("src/Legacy/Invoice.cs", "namespace Acme.Legacy;\n\npublic class Invoice { }\n"),
        ],
        &["Acme.Billing.Invoice", "global::Acme.Legacy.Invoice", "Billing.Invoice.Total", "Invoice.Line"],
    );
    assert_eq!(
        hits,
        [
            // Acme.Billing.Invoice
            "src/Billing/Invoice.cs:3 class Invoice",
            // global::Acme.Legacy.Invoice
            "src/Legacy/Invoice.cs:3 class Invoice",
            // Billing.Invoice.Total
            "src/Billing/Invoice.cs:5 method Total",
            // Invoice.Line
            "src/Billing/Invoice.cs:6 class Line",
        ]
    );
}
