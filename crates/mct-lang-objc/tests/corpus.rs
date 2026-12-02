//! Long, multi-file fixture corpus (issue #74): `lbr`, a small library
//! lending system split into books and copies (`Sources/Book.m`), members
//! and fines (`Sources/Member.m`), a searchable catalog
//! (`Sources/Catalog.m`), the loan desk (`Sources/LoanDesk.m`) and its
//! command line front end (`Sources/main.m`), each 300–600 lines and
//! messaging the others. The shared header `Library.h` is imported but not
//! part of the corpus: `.h` files belong to the C++ parser. The shared
//! checks (size, line ranges, golden snapshot, index round trip, malformed
//! input) come from `mct-corpus`; the tests below pin the constructs and
//! cross-file relations Objective-C is expected to extract.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content (see crates/mct-lang-objc/src/ for that policy).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{RelationKind, SymbolKind};
use mct_lang_objc::ObjcParser;

mct_corpus::standard_tests!(ObjcParser);

fn parent<'a>(path: &str, name: &str, kind: SymbolKind) -> Option<&'a str> {
    corpus().symbol(path, name, kind).parent.as_deref()
}

#[test]
fn classes_protocols_and_their_inheritance() {
    let c = corpus();
    for (path, class) in [
        ("Book.m", "Book"),
        ("Book.m", "Copy"),
        ("Member.m", "Member"),
        ("Member.m", "MemberDirectory"),
        ("Catalog.m", "Catalog"),
        ("LoanDesk.m", "LoanDesk"),
        ("LoanDesk.m", "Hold"),
        ("main.m", "LibraryApp"),
    ] {
        c.symbol(path, class, SymbolKind::Class);
    }
    c.symbol("Book.m", "LBRDescribable", SymbolKind::Interface);
    c.symbol("Member.m", "LBRMemberDelegate", SymbolKind::Interface);
    c.relation("Book.m", "Book", RelationKind::Extends, "NSObject");
    c.relation("Book.m", "Book", RelationKind::Implements, "LBRDescribable");
    c.relation(
        "LoanDesk.m",
        "LoanDesk",
        RelationKind::Implements,
        "LBRMemberDelegate",
    );
}

#[test]
fn methods_properties_and_categories_hang_off_their_class() {
    assert_eq!(
        parent("Book.m", "bookWithISBN:title:error:", SymbolKind::Method),
        Some("Book")
    );
    assert_eq!(
        parent("LoanDesk.m", "lendBarcode:toMember:at:", SymbolKind::Method),
        Some("LoanDesk")
    );
    // Category methods belong to the class they extend.
    assert_eq!(
        parent("Book.m", "citation", SymbolKind::Method),
        Some("Book")
    );
    assert_eq!(
        parent("Catalog.m", "importLines:errors:", SymbolKind::Method),
        Some("Catalog")
    );
    assert_eq!(parent("Book.m", "isbn", SymbolKind::Field), Some("Book"));
    assert_eq!(
        parent("Book.m", "_timesLent", SymbolKind::Field),
        Some("Copy")
    );
}

#[test]
fn c_constructs_keep_working() {
    let c = corpus();
    c.symbol("Book.m", "LBRNormalizeISBN", SymbolKind::Function);
    c.symbol("Book.m", "LBR_ISBN_LENGTH", SymbolKind::Constant);
    c.symbol("main.m", "LBRCommandLend", SymbolKind::Function);
    c.symbol("main.m", "LBRCommands", SymbolKind::Variable);
    assert_eq!(
        parent("LoanDesk.m", "LoanResultHeldForOther", SymbolKind::Constant),
        Some("LoanResult")
    );
    assert_eq!(
        parent("Member.m", "maxRenewals", SymbolKind::Field),
        Some("LBRTierLimits")
    );
}

#[test]
fn imports_and_cross_file_messages_are_extracted() {
    let c = corpus();
    for path in ["Book.m", "Member.m", "Catalog.m", "LoanDesk.m", "main.m"] {
        for header in ["Foundation/Foundation.h", "Library.h"] {
            assert!(
                c.files
                    .iter()
                    .filter(|f| f.path.ends_with(path))
                    .flat_map(|f| &f.parsed.relations)
                    .any(|r| r.kind == RelationKind::Imports && r.to_name == header),
                "{path} imports {header}"
            );
        }
    }
    c.relation(
        "Catalog.m",
        "addBookWithISBN:title:authors:year:error:",
        RelationKind::Calls,
        "bookWithISBN:title:error:",
    );
    c.relation(
        "Catalog.m",
        "bookWithISBN:",
        RelationKind::Calls,
        "LBRNormalizeISBN",
    );
    c.relation(
        "LoanDesk.m",
        "lendBarcode:toMember:at:",
        RelationKind::Calls,
        "memberWithId:",
    );
    c.relation(
        "LoanDesk.m",
        "lendBarcode:toMember:at:",
        RelationKind::Calls,
        "recordLoan",
    );
    c.relation(
        "main.m",
        "LBRCommandLend",
        RelationKind::Calls,
        "lendBarcode:toMember:at:",
    );
    c.relation(
        "main.m",
        "LBRCommandLend",
        RelationKind::Calls,
        "LBRLoanResultMessage",
    );
}

#[test]
fn index_answers_cross_file_queries() {
    let index = corpus().index();
    let hits = index.find_symbol("lendBarcode:toMember:at:").unwrap();
    assert!(!hits.is_empty());
    assert!(hits
        .iter()
        .all(|h| h.relative_path == "Sources/LoanDesk.m" && h.language == "objc"));

    let callers = index.find_callers("LBRNormalizeISBN").unwrap();
    for file in ["Sources/Book.m", "Sources/Catalog.m"] {
        assert!(callers.iter().any(|h| h.relative_path == file), "{file}");
    }

    let calls = index.find_calls("loadCatalog").unwrap();
    for callee in ["importLines:errors:", "LBRWarn"] {
        assert!(
            calls.iter().any(|h| h.to_name == callee),
            "loadCatalog should call {callee}"
        );
    }
}
