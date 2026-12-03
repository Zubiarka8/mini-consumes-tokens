//! A Python declaration answers to its dotted module path from the file's
//! place in the tree (`__init__.py` names its package), or any trailing
//! part of it: `shop.billing.Invoice.total`. A nested `def` has none.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use mct_lang_python::PythonParser;

#[test]
fn a_qualified_query_finds_the_declaration_by_its_qualified_name() {
    let hits = mct_corpus::qualified_search(
        Arc::new(PythonParser),
        &[
        ("shop/billing.py", "class Invoice:\n    def total(self):\n        def inner():\n            return 0\n        return inner()\n\n\ndef parse(text):\n    return Invoice()\n"),
        ("shop/legacy/__init__.py", "class Invoice:\n    pass\n"),
        ],
        &["shop.billing.Invoice", "shop.legacy.Invoice", "billing.Invoice.total", "shop.billing.parse"],
    );
    assert_eq!(
        hits,
        [
            // shop.billing.Invoice
            "shop/billing.py:1 class Invoice",
            // shop.legacy.Invoice
            "shop/legacy/__init__.py:1 class Invoice",
            // billing.Invoice.total
            "shop/billing.py:2 method total",
            // shop.billing.parse
            "shop/billing.py:8 function parse",
        ]
    );
}
