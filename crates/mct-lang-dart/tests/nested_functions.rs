//! A local function and a closure bound to a name are `Function`s of where
//! they are defined and own the calls of their bodies. A `super(…)`
//! initializer calls `super`; `super.m()` calls `m`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{LanguageParser, ParsedFile, RelationKind, SourceFile, SymbolKind};
use mct_lang_dart::DartParser;

fn parse(source: &str) -> ParsedFile {
    DartParser
        .parse(&SourceFile {
            relative_path: "lib/shop.dart".to_string(),
            contents: source.to_string(),
        })
        .unwrap()
}

/// Calls made by the callable `from` (a method or function, never the
/// class a constructor shares its name with).
fn calls<'a>(parsed: &'a ParsedFile, from: &str) -> Vec<&'a str> {
    let id = parsed
        .symbols
        .iter()
        .find(|s| s.name == from && matches!(s.kind, SymbolKind::Method | SymbolKind::Function))
        .unwrap()
        .id;
    parsed
        .relations
        .iter()
        .filter(|r| r.from == id && r.kind == RelationKind::Calls)
        .map(|r| r.to_name.as_str())
        .collect()
}

fn kind_and_parent<'a>(parsed: &'a ParsedFile, name: &str) -> (SymbolKind, Option<&'a str>) {
    let s = parsed.symbols.iter().find(|s| s.name == name).unwrap();
    (s.kind, s.parent.as_deref())
}

#[test]
fn local_functions_and_closures_are_functions_of_their_scope() {
    let parsed = parse(
        "\
class Report {
  String render(List<String> rows) {
    String header(String col) => col.trim();
    final line = (String r) => r.toUpperCase();
    return rows.map(line).join(header(','));
  }
}
final tidy = (String s) => s.trim();
",
    );
    assert_eq!(
        kind_and_parent(&parsed, "render"),
        (SymbolKind::Method, Some("Report"))
    );
    assert_eq!(
        kind_and_parent(&parsed, "header"),
        (SymbolKind::Function, Some("render"))
    );
    assert_eq!(
        kind_and_parent(&parsed, "line"),
        (SymbolKind::Function, Some("render"))
    );
    assert_eq!(
        kind_and_parent(&parsed, "tidy"),
        (SymbolKind::Function, None)
    );
    assert_eq!(calls(&parsed, "header"), ["trim"]);
    assert_eq!(calls(&parsed, "line"), ["toUpperCase"]);
    assert_eq!(calls(&parsed, "render"), ["join", "map", "header"]);
}

#[test]
fn super_initializers_and_super_calls() {
    let parsed = parse(
        "\
class Dog extends Animal {
  Dog(String name) : super(name);
  @override
  String speak() {
    super.speak();
    return bark();
  }
}
",
    );
    assert_eq!(calls(&parsed, "Dog"), ["super"]);
    assert_eq!(calls(&parsed, "speak"), ["speak", "bark"]);
}
