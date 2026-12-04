//! Declaration details (ADR-034) of Dart callables: header as written,
//! parameters with type, default and kind, return type, type parameters
//! and visibility.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{LanguageParser, ParameterKind, ParsedFile, SourceFile, SymbolDetail, Visibility};
use mct_lang_dart::DartParser;

fn parse(source: &str) -> ParsedFile {
    DartParser
        .parse(&SourceFile {
            relative_path: "lib/shop.dart".to_string(),
            contents: source.to_string(),
        })
        .unwrap()
}

fn detail<'a>(parsed: &'a ParsedFile, name: &str) -> &'a SymbolDetail {
    let id = parsed.symbols.iter().find(|s| s.name == name).unwrap().id;
    parsed
        .symbol_details
        .iter()
        .find(|d| d.symbol == id)
        .unwrap_or_else(|| panic!("no details for {name}"))
}

type Row<'a> = (
    Option<&'a str>,
    Option<&'a str>,
    ParameterKind,
    Option<&'a str>,
);

fn parameters(detail: &SymbolDetail) -> Vec<Row<'_>> {
    detail
        .parameters
        .iter()
        .map(|p| {
            (
                p.name.as_deref(),
                p.type_text.as_ref().map(|t| t.text.as_str()),
                p.kind,
                p.default.as_deref(),
            )
        })
        .collect()
}

#[test]
fn positional_optional_and_named_parameters() {
    let parsed = parse(
        "class Cart {\n  Future<List<int>> add(int item, [int qty = 1, String? note]) async => [];\n  void pay({required double total, bool receipt = false}) {}\n}\n",
    );
    let add = detail(&parsed, "add");
    assert_eq!(
        add.signature.as_deref(),
        Some("Future<List<int>> add(int item, [int qty = 1, String? note])")
    );
    assert_eq!(
        add.return_type.as_ref().map(|t| t.text.as_str()),
        Some("Future<List<int>>")
    );
    assert_eq!(
        parameters(add),
        [
            (Some("item"), Some("int"), ParameterKind::Positional, None),
            (
                Some("qty"),
                Some("int"),
                ParameterKind::Positional,
                Some("1")
            ),
            (
                Some("note"),
                Some("String?"),
                ParameterKind::Positional,
                None
            ),
        ]
    );
    assert_eq!(
        parameters(detail(&parsed, "pay")),
        [
            (
                Some("total"),
                Some("double"),
                ParameterKind::KeywordOnly,
                None
            ),
            (
                Some("receipt"),
                Some("bool"),
                ParameterKind::KeywordOnly,
                Some("false")
            ),
        ]
    );
}

#[test]
fn constructors_take_field_parameters_and_return_nothing() {
    let parsed = parse("class Dog {\n  final String name;\n  Dog(this.name, int age);\n}\n");
    let constructor = parsed
        .symbols
        .iter()
        .find(|s| s.name == "Dog" && s.kind == mct_core::SymbolKind::Method)
        .unwrap();
    let detail = parsed
        .symbol_details
        .iter()
        .find(|d| d.symbol == constructor.id)
        .unwrap();
    assert!(detail.return_type.is_none());
    assert_eq!(
        parameters(detail),
        [
            (Some("name"), None, ParameterKind::Positional, None),
            (Some("age"), Some("int"), ParameterKind::Positional, None),
        ]
    );
}

#[test]
fn generics_getters_and_private_names() {
    let parsed = parse(
        "T first<T>(List<T> items) => items.first;\nclass Cart {\n  int get _count => 0;\n}\n",
    );
    let first = detail(&parsed, "first");
    assert_eq!(first.generics.as_deref(), Some("<T>"));
    assert_eq!(
        first.return_type.as_ref().map(|t| t.text.as_str()),
        Some("T")
    );
    assert_eq!(first.visibility, Some(Visibility::Public));
    let count = detail(&parsed, "_count");
    assert!(count.parameters_known && count.parameters.is_empty());
    assert_eq!(count.visibility, Some(Visibility::Private));
}

#[test]
fn closures_bound_to_names_have_their_parameters() {
    let parsed = parse("final shout = (String s) => s.toUpperCase();\n");
    let shout = detail(&parsed, "shout");
    assert_eq!(shout.signature.as_deref(), Some("final shout = (String s)"));
    assert_eq!(
        parameters(shout),
        [(Some("s"), Some("String"), ParameterKind::Positional, None)]
    );
}
