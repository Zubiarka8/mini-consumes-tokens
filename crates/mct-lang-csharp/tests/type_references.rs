//! A type named in a field, property, parameter, return type, local,
//! generic argument, cast, `is`/`as` check, `typeof` or `catch` is a
//! `references` relation from the member it is written in, so a class or
//! interface used only as a type is not dead code. A type parameter, the
//! name of a tuple element, the type of `new` (already a call, unlike its
//! type arguments) and a base type (already `extends`/`implements`) add nothing; built-in keywords (`int`,
//! `string`) are no identifiers.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{ParsedFile, RelationKind};
use mct_lang_csharp::CSharpParser;

const SOURCE: &str = r#"class A<T> : Base, IHandler
{
    private Config config;
    List<Row> rows;
    T value;
    Dictionary<Key, int> Index { get; }

    Out Make(In input)
    {
        Local l = new Maker();
        var k = typeof(Kind);
        try { } catch (Failure e) { }
        return (Out) input;
    }

    bool Check(object o) => o is Marker;
    object Cast(object o) => o as Flag;
    U Generic<U>(U u) => u;
}
"#;

fn parsed() -> ParsedFile {
    mct_corpus::parse_source(&CSharpParser, "A.cs", "C#", SOURCE)
}

fn references(file: &ParsedFile) -> Vec<(String, String)> {
    file.relations
        .iter()
        .filter(|r| r.kind == RelationKind::References)
        .map(|r| {
            let from = file.symbols.iter().find(|s| s.id == r.from).unwrap();
            (from.name.clone(), r.to_name.clone())
        })
        .collect()
}

#[test]
fn a_type_in_a_declaration_or_expression_is_referenced() {
    let refs = references(&parsed());
    for name in [
        "Config", "Row", "Key", "Out", "In", "Local", "Kind", "Failure", "Marker", "Flag",
    ] {
        assert!(
            refs.iter().any(|(_, to)| to == name),
            "{name} missing from {refs:?}"
        );
    }
}

#[test]
fn a_reference_comes_from_the_member_that_names_the_type() {
    let refs = references(&parsed());
    assert!(refs.contains(&("Make".into(), "In".into())), "{refs:?}");
    assert!(
        refs.contains(&("Check".into(), "Marker".into())),
        "{refs:?}"
    );
    assert!(
        refs.contains(&("config".into(), "Config".into())),
        "{refs:?}"
    );
}

#[test]
fn a_type_parameter_a_creation_and_a_base_type_add_no_reference() {
    let refs = references(&parsed());
    for name in ["T", "U", "Maker", "Base", "IHandler"] {
        assert!(!refs.iter().any(|(_, to)| to == name), "{name} in {refs:?}");
    }
}

/// `(name, column)` of the references on each line, in source order.
fn references_at(source: &str) -> Vec<(String, u32, u32)> {
    let parsed = mct_corpus::parse_source(&CSharpParser, "src/New.cs", "C#", source);
    let mut found: Vec<_> = parsed
        .relations
        .iter()
        .filter(|r| r.kind == RelationKind::References)
        .map(|r| (r.to_name.clone(), r.location.line, r.location.column))
        .collect();
    found.sort_by_key(|(_, line, column)| (*line, *column));
    found
}

#[test]
fn the_type_arguments_of_new_are_references_once() {
    let source = "class C<T>
{
    object a = new Box<(object Entry, Reason Why)>();
    object b = new Box<(A.B.Money[] m, Dictionary<Sku, (T, int)?> d)>();
    object c = new Lib.Box<Row>(new List<Item> { new Item() });
    List<Row> d = new List<Row>();
    object e = new Plain();
    object f = less < Reason && (Entry > (1));
}
";
    let expected: Vec<_> = [
        ("Reason", 3, 39),
        ("Money", 4, 29),
        ("Dictionary", 4, 40),
        ("Sku", 4, 51),
        ("Row", 5, 28),
        ("Item", 5, 42),
        // The field's type, and the constructed one.
        ("List", 6, 5),
        ("Row", 6, 10),
        ("Row", 6, 28),
    ]
    .map(|(name, line, column)| (name.to_string(), line, column))
    .into();
    assert_eq!(references_at(source), expected);
}
