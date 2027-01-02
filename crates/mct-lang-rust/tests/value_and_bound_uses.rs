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

/// The functions that bind a local `name`, in source order.
fn binders<'a>(parsed: &'a ParsedFile, name: &str) -> Vec<&'a str> {
    parsed
        .symbols
        .iter()
        .filter(|s| s.name == name && s.kind == SymbolKind::Variable)
        .filter_map(|s| s.parent.as_deref())
        .collect()
}

// rustc accepts the source of the next eight tests.

#[test]
fn a_binding_or_a_const_parameter_in_capitals_is_not_a_constant() {
    let parsed = parse(
        "fn local() -> usize { let N = 2; N }
fn param(N: usize) -> usize { N }
fn closure() -> usize { (|N: usize| N + 1)(1) }
fn each() { for N in [1] { drop(N); } }
fn generic<const N: usize>() -> usize { N }
",
    );
    assert_eq!(uses(&parsed, "N"), [0; 0]);
    assert_eq!(binders(&parsed, "N"), ["local", "param", "closure", "each"]);
}

#[test]
fn a_constant_in_a_pattern_that_cannot_fail_is_a_use() {
    let parsed = parse(
        "const ZERO: () = ();
fn param(ZERO: ()) {}
fn local(x: ()) { let ZERO = x; }
fn tuple(x: ((), u8)) -> u8 { let (ZERO, N) = x; N }
fn closure() { (|ZERO: ()| ZERO)(()) }
fn each() { for ZERO in [()] {} }
",
    );
    assert_eq!(uses(&parsed, "ZERO"), [2, 3, 4, 5, 5, 6]);
    assert!(binders(&parsed, "ZERO").is_empty());
    assert_eq!(binders(&parsed, "N"), ["tuple"]);
}

#[test]
fn an_imported_constant_in_a_pattern_is_a_use_and_a_glob_proves_neither() {
    let parsed = parse(
        "mod m { pub const ZERO: () = (); pub const UNIT: () = (); }
mod named { use super::m::{UNIT as NIL, ZERO}; fn a(ZERO: (), NIL: ()) {} }
mod glob { use super::m::*; fn b(ZERO: ()) { ZERO } }
",
    );
    assert_eq!(uses(&parsed, "ZERO"), [2]);
    assert_eq!(uses(&parsed, "UNIT"), [2]);
    for name in ["ZERO", "UNIT", "NIL"] {
        assert!(binders(&parsed, name).is_empty(), "{name}");
    }
}

#[test]
fn a_local_that_shadows_a_function_or_a_type_is_no_use_of_it() {
    let parsed = parse(
        "fn F() {}
struct R { a: u8 }
trait Q {}
fn param(F: u8) -> u8 { F }
fn local(x: u8) -> u8 { let F = x; F }
fn types(R: u8, Q: u8) -> u8 { R + Q }
fn run(f: fn()) {}
fn real() { run(F) }
",
    );
    assert_eq!(uses(&parsed, "F"), [8]);
    assert_eq!(binders(&parsed, "F"), ["param", "local"]);
    for name in ["R", "Q"] {
        assert_eq!(uses(&parsed, name), [0; 0], "{name}");
        assert_eq!(binders(&parsed, name), ["types"], "{name}");
    }

    // What an import or a glob names may be a constant: no local, no use.
    let parsed = parse(
        "mod m { pub fn F() {} pub struct R { a: u8 } }
enum Level { A { x: u8 } }
mod named { use super::m::{F, F as G, R}; fn f(F: u8, G: u8, R: u8) -> u8 { F + G + R } }
mod glob { use super::Level::*; fn f(A: u8) -> u8 { A } }
",
    );
    for name in ["F", "G", "R", "A"] {
        assert_eq!(uses(&parsed, name), [0; 0], "{name}");
        assert!(binders(&parsed, name).is_empty(), "{name}");
    }
}

/// Each line of `src` is one file: the uses of `F` and the locals it binds.
fn each_line(src: &str) -> Vec<(usize, usize)> {
    src.lines()
        .map(|line| {
            let parsed = parse(line);
            (uses(&parsed, "F").len(), binders(&parsed, "F").len())
        })
        .collect()
}

#[test]
fn an_import_is_the_constant_only_when_its_path_leads_to_it() {
    let constants = "mod m { pub const F: () = (); } use m::F; fn g(F: ()) { F }
mod a { pub mod m { pub const F: () = (); } } use a::m::F; fn g(F: ()) { F }
mod m { pub const F: () = (); } mod n { use super::m::F; fn g(F: ()) { F } }
mod n { use self::m::F; mod m { pub const F: () = (); } fn g(F: ()) { F } }
mod m { pub const F: () = (); } mod n { use super::m::{self, F as Y}; fn g(Y: ()) { Y } }
mod m { pub const F: () = (); } fn f() { use m::F; let F = F; }
mod m { pub struct F; } use m::F; fn g(x: F) { let F = x; }
";
    assert_eq!(each_line(constants), [(2, 0); 7]);
    // A constant of that name elsewhere in the file is not the one imported.
    let shadowed = "mod m { pub fn F() {} } mod k { pub const F: () = (); } use m::F; fn g(F: u8) -> u8 { F }
mod m { pub fn F() {} } mod k { pub const F: () = (); } use m::F as Y; fn g(Y: u8) -> u8 { Y }
mod a { pub mod m { pub fn F() {} } } mod b { pub mod m { pub const F: () = (); } } use a::m::F; fn g(F: u8) -> u8 { F }
mod m { pub fn F() {} } fn k() { const F: () = (); } use m::F; fn g(F: u8) -> u8 { F }
";
    assert_eq!(each_line(shadowed), [(0, 0); 4]);
}

#[test]
fn a_constant_does_not_reach_into_a_module_without_an_import() {
    let bound = "const F: () = (); mod n { fn g(F: u8) -> u8 { F } }
mod m { pub const F: () = (); } fn g(F: u8) -> u8 { F }
";
    assert_eq!(each_line(bound), [(0, 1); 2]);
    let imported = "const F: () = (); mod n { use super::*; fn g(F: ()) { F } }
const F: () = (); mod n { use super::F; fn g(F: ()) { F } }
";
    assert_eq!(each_line(imported), [(2, 0); 2]);
}

#[test]
fn a_unit_struct_in_a_pattern_is_a_use() {
    let parsed = parse(
        "struct Unit;
fn run(x: Unit) { let Unit = x; }
",
    );
    assert_eq!(uses(&parsed, "Unit"), [2, 2]);
    assert!(binders(&parsed, "Unit").is_empty());
}

#[test]
fn a_constant_reaches_only_the_block_it_is_declared_in() {
    let parsed = parse(
        "fn owner() -> u8 { const Z: u8 = 1; Z }
fn other(Z: u8) -> u8 { Z }
",
    );
    assert_eq!(uses(&parsed, "Z"), [1]);
    assert_eq!(binders(&parsed, "Z"), ["owner", "other"][1..]);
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
