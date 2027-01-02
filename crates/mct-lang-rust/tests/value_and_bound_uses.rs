//! Uses of constants, statics, imported values and trait bounds, the parent
//! of an item declared in a function, and the imports of a module.

// Test code: an unwrap()/expect() here means a broken test precondition.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{ParsedFile, RelationKind, RelationTarget, SymbolKind};
use mct_lang_rust::RustParser;

fn parse(src: &str) -> ParsedFile {
    mct_corpus::parse_source(&RustParser, "src/app.rs", "Rust", src)
}

/// `line` of every relation of `kind` to `name`, in source order.
fn lines(parsed: &ParsedFile, kind: RelationKind, name: &str) -> Vec<u32> {
    let mut lines: Vec<u32> = parsed
        .relations
        .iter()
        .filter(|r| r.kind == kind && r.to_name == name)
        .map(|r| r.location.line)
        .collect();
    lines.sort_unstable();
    lines
}

fn uses(parsed: &ParsedFile, name: &str) -> Vec<u32> {
    lines(parsed, RelationKind::References, name)
}

fn target(parsed: &ParsedFile, kind: RelationKind, name: &str) -> RelationTarget {
    let relation = parsed
        .relations
        .iter()
        .position(|r| r.kind == kind && r.to_name == name)
        .unwrap();
    parsed
        .relation_targets
        .iter()
        .find(|t| t.relation == relation)
        .cloned()
        .unwrap_or_default()
}

#[test]
fn constants_and_statics_are_used_where_they_are_read_or_written() {
    let parsed = parse(
        "const MAX: usize = 4;
static mut COUNT: u32 = MAX as u32;
struct Row([u8; MAX]);
enum Code { A = BASE }
fn run(x: usize) -> usize {
    unsafe { COUNT += 1; }
    match x { MAX => 1, FROM_GLOB => 2, _ => 3 }
}
fn logs() {
    println!(\"{}\", MAX);
    println!(\"{}\", limits::DEPTH);
    define_ids!(UNKNOWN_TOKEN);
}
",
    );
    assert_eq!(uses(&parsed, "MAX"), [2, 3, 7, 10]);
    assert_eq!(uses(&parsed, "COUNT"), [6]);
    assert_eq!(uses(&parsed, "BASE"), [4]);
    assert_eq!(uses(&parsed, "FROM_GLOB"), [7]);
    assert_eq!(uses(&parsed, "DEPTH"), [11]);
    // A macro's bare token can be anything.
    assert_eq!(uses(&parsed, "UNKNOWN_TOKEN"), [0; 0]);
    let here = target(&parsed, RelationKind::References, "MAX");
    assert_eq!(here.path.as_deref(), Some("src/app.rs"));
    let path = target(&parsed, RelationKind::References, "DEPTH");
    assert_eq!(path.module.as_deref(), Some("limits"));
}

#[test]
fn a_binding_or_a_const_parameter_in_capitals_is_not_the_constant() {
    let parsed = parse(
        "const N: usize = 1;
fn generic<const N: usize>() -> usize { N }
fn local() -> usize { let N = 2; N }
fn param(N: usize) -> usize { N }
fn closure() { run(|N| N + 1); }
fn real() -> usize { N }
",
    );
    assert_eq!(uses(&parsed, "N"), [6]);
    let bound: Vec<_> = parsed
        .symbols
        .iter()
        .filter(|s| s.name == "N" && s.kind == SymbolKind::Variable)
        .map(|s| s.parent.as_deref().unwrap())
        .collect();
    assert_eq!(bound, ["local", "param", "closure"]);
}

#[test]
fn an_imported_function_or_unit_type_used_as_a_value_is_a_use() {
    let parsed = parse(
        "use crate::rules::{eligible, Marker};
use crate::rules::strict as check;
fn run(items: Vec<u8>) {
    items.iter().filter(eligible).map(check);
    spawn(Marker);
}
fn shadowed(eligible: u8) -> u8 { eligible }
fn tokens() { json!({ eligible: 1 }); }
",
    );
    assert_eq!(uses(&parsed, "eligible"), [4]);
    assert_eq!(uses(&parsed, "Marker"), [5]);
    assert_eq!(uses(&parsed, "strict"), [4]);
    assert_eq!(uses(&parsed, "check"), [0; 0]);
}

#[test]
fn generic_parameters_and_where_clauses_use_their_traits_and_types() {
    let parsed = parse(
        "struct Holder<T: Priced = Money>(T);
enum Either<T> where T: Priced { A(T) }
trait Shop<T: Priced> { type Out: Priced; }
impl<T: Priced> Holder<T> {}
fn inline<T: Priced + 'static>(t: T) {}
fn clause<F, T>(f: F) where F: Fn(Key) -> Val, Vec<T>: Priced {}
type Alias<T> where T: Priced = T;
",
    );
    assert_eq!(uses(&parsed, "Priced"), [1, 2, 3, 3, 4, 5, 6, 7]);
    for (name, line) in [("Money", 1), ("Key", 6), ("Val", 6)] {
        assert_eq!(uses(&parsed, name), [line], "{name}");
    }
    assert_eq!(uses(&parsed, "T"), [0; 0], "a parameter is no type");
}

#[test]
fn a_qualified_type_path_uses_the_type_and_calls_the_trait_item() {
    let parsed = parse("fn run(s: &S) { <Shop as Priced>::price(s); }\n");
    assert_eq!(uses(&parsed, "Shop"), [1]);
    assert_eq!(uses(&parsed, "Priced"), [1]);
    let call = target(&parsed, RelationKind::Calls, "price");
    assert_eq!(call.qualifier.as_deref(), Some("Priced"));
}

#[test]
fn an_item_declared_in_a_function_belongs_to_it() {
    let parsed = parse(
        "fn run() {
    const LIMIT: u32 = 1;
    static SEEN: u32 = 2;
    struct Row;
    enum Kind { A }
    trait Local {}
    type Id = u32;
    impl Row { const SIZE: u32 = 1; fn size(&self) {} }
}
",
    );
    for (name, parent) in [
        ("LIMIT", "run"),
        ("SEEN", "run"),
        ("Row", "run"),
        ("Kind", "run"),
        ("Local", "run"),
        ("Id", "run"),
        ("SIZE", "Row"),
        ("size", "Row"),
    ] {
        let symbol = parsed.symbols.iter().find(|s| s.name == name).unwrap();
        assert_eq!(symbol.parent.as_deref(), Some(parent), "{name}");
    }
}

#[test]
fn a_glob_a_self_and_an_alias_import_what_they_name() {
    let parsed = parse(
        "use crate::store::*;
use crate::{model::{self, Event::*}, api::{*, Client}};
use crate::ledger::Ledger as Book;
use crate::util::{self as tools};
use super::*;
fn run(b: Book) { Book::open(); }
",
    );
    let imports = |name: &str| lines(&parsed, RelationKind::Imports, name);
    for (name, line) in [
        ("store", 1),
        ("model", 2),
        ("Event", 2),
        ("api", 2),
        ("Client", 2),
        ("Ledger", 3),
        ("util", 4),
    ] {
        assert_eq!(imports(name), [line], "{name}");
    }
    let all = parsed
        .relations
        .iter()
        .filter(|r| r.kind == RelationKind::Imports);
    assert_eq!(all.count(), 7);
    let store = target(&parsed, RelationKind::Imports, "store");
    assert_eq!(
        (store.module.as_deref(), store.kind),
        (Some("store"), Some(SymbolKind::Module))
    );
    let ledger = target(&parsed, RelationKind::Imports, "Ledger");
    assert_eq!(ledger.module.as_deref(), Some("ledger"));
    // Every use names the type itself, not the alias.
    assert_eq!(uses(&parsed, "Ledger"), [6, 6]);
    assert_eq!(uses(&parsed, "Book"), [0; 0]);
    let open = target(&parsed, RelationKind::Calls, "open");
    assert_eq!(open.qualifier.as_deref(), Some("Ledger"));
}
