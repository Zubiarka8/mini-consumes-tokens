//! Long, multi-file fixture corpus (issue #74): `shop`, a small store split
//! into value types (`Sources/Shop/Models.swift`), stock and reservations
//! (`Sources/Shop/Inventory.swift`), discounts (`Sources/Shop/Pricing.swift`),
//! the order lifecycle (`Sources/Shop/Orders.swift`) and its command line
//! front end (`Sources/ShopCLI/main.swift`), each 300–600 lines and calling
//! the others. The shared checks (size, line ranges, golden snapshot, index
//! round trip, malformed input) come from `mct-corpus`; the tests below pin
//! the constructs and cross-file relations Swift is expected to extract.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content (see crates/mct-lang-swift/src/ for that policy).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{RelationKind, SymbolKind};
use mct_lang_swift::SwiftParser;

mct_corpus::standard_tests!(SwiftParser);

fn parent<'a>(path: &str, name: &str, kind: SymbolKind) -> Option<&'a str> {
    corpus().symbol(path, name, kind).parent.as_deref()
}

#[test]
fn type_declarations_get_their_kind() {
    let c = corpus();
    c.symbol("Models.swift", "Money", SymbolKind::Struct);
    c.symbol("Models.swift", "Category", SymbolKind::Enum);
    c.symbol("Models.swift", "Describable", SymbolKind::Interface);
    c.symbol("Inventory.swift", "Inventory", SymbolKind::Class);
    c.symbol("Pricing.swift", "DiscountRule", SymbolKind::Interface);
    c.symbol("Orders.swift", "Order", SymbolKind::Class);
    // An actor is a class.
    c.symbol("Orders.swift", "FakeGateway", SymbolKind::Class);
    c.symbol("main.swift", "ShopApp", SymbolKind::Class);
    c.symbol("Models.swift", "SKU", SymbolKind::TypeAlias);
}

#[test]
fn conformances_and_protocol_parents() {
    let c = corpus();
    c.relation(
        "Models.swift",
        "Product",
        RelationKind::Implements,
        "Describable",
    );
    c.relation(
        "Pricing.swift",
        "BuyXGetY",
        RelationKind::Implements,
        "DiscountRule",
    );
    c.relation(
        "Orders.swift",
        "FakeGateway",
        RelationKind::Implements,
        "PaymentGateway",
    );
    c.relation(
        "Models.swift",
        "Describable",
        RelationKind::Extends,
        "CustomStringConvertible",
    );
}

#[test]
fn members_belong_to_their_type() {
    assert_eq!(
        parent("Inventory.swift", "reserve", SymbolKind::Method),
        Some("Inventory")
    );
    assert_eq!(
        parent("Orders.swift", "checkout", SymbolKind::Method),
        Some("Order")
    );
    // Extension members belong to the type they extend.
    assert_eq!(
        parent("Inventory.swift", "importCSV", SymbolKind::Method),
        Some("Inventory")
    );
    assert_eq!(
        parent("Pricing.swift", "explain", SymbolKind::Method),
        Some("PricingEngine")
    );
    assert_eq!(
        parent("Models.swift", "cents", SymbolKind::Field),
        Some("Money")
    );
    assert_eq!(
        parent("Models.swift", "electronics", SymbolKind::Constant),
        Some("Category")
    );
    assert_eq!(
        parent("Models.swift", "Amount", SymbolKind::TypeAlias),
        Some("Money")
    );
}

#[test]
fn file_scope_functions_and_bindings() {
    let c = corpus();
    c.symbol("Models.swift", "normalizeSKU", SymbolKind::Function);
    c.symbol("Pricing.swift", "parseRule", SymbolKind::Function);
    c.symbol("Models.swift", "defaultCurrency", SymbolKind::Constant);
    c.symbol("Models.swift", "roundingIncrement", SymbolKind::Variable);
    c.symbol("main.swift", "version", SymbolKind::Constant);
}

#[test]
fn locals_are_not_symbols() {
    for f in &corpus().files {
        for local in ["imported", "budget", "kept", "merged", "units"] {
            assert!(
                !f.parsed.symbols.iter().any(|s| s.name == local),
                "{local} in {} is a local",
                f.path
            );
        }
    }
}

#[test]
fn imports_and_cross_file_calls_are_extracted() {
    let c = corpus();
    for path in [
        "Models.swift",
        "Inventory.swift",
        "Pricing.swift",
        "Orders.swift",
        "main.swift",
    ] {
        assert!(
            c.files
                .iter()
                .filter(|f| f.path.ends_with(path))
                .flat_map(|f| &f.parsed.relations)
                .any(|r| r.kind == RelationKind::Imports && r.to_name == "Foundation"),
            "{path} imports Foundation"
        );
    }
    // The module is named after the file, not the target directory.
    c.relation("main.swift", "main", RelationKind::Imports, "Shop");
    c.relation(
        "Inventory.swift",
        "register",
        RelationKind::Calls,
        "isValidSKU",
    );
    c.relation("Orders.swift", "add", RelationKind::Calls, "reserve");
    c.relation("Orders.swift", "checkout", RelationKind::Calls, "quote");
    c.relation("Orders.swift", "complete", RelationKind::Calls, "ship");
    c.relation("main.swift", "load", RelationKind::Calls, "importCSV");
    c.relation("main.swift", "load", RelationKind::Calls, "parseRules");
    c.relation("main.swift", "buy", RelationKind::Calls, "renderReceipt");
}

#[test]
fn index_answers_cross_file_queries() {
    let index = corpus().index();
    let hits = index.find_symbol("applyRestockPlan").unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].relative_path, "Sources/Shop/Inventory.swift");
    assert_eq!(hits[0].language, "swift");

    let callers = index.find_callers("normalizeSKU").unwrap();
    for file in [
        "Sources/Shop/Models.swift",
        "Sources/Shop/Inventory.swift",
        "Sources/Shop/Orders.swift",
        "Sources/ShopCLI/main.swift",
    ] {
        assert!(callers.iter().any(|h| h.relative_path == file), "{file}");
    }

    let calls = index.find_calls("dispatch").unwrap();
    for callee in ["search", "show", "buy", "restock", "report"] {
        assert!(
            calls.iter().any(|h| h.to_name == callee),
            "dispatch should call {callee}"
        );
    }
}
