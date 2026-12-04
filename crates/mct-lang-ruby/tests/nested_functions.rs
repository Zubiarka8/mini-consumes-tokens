//! A `def` inside a method and a name bound to `->`, `lambda`, `proc` or
//! `Proc.new` are `Function`s of where they are defined, and own the calls
//! of their bodies. `super` and `super(…)` call `super`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{LanguageParser, ParsedFile, RelationKind, SourceFile, SymbolKind};
use mct_lang_ruby::RubyParser;

fn parse(source: &str) -> ParsedFile {
    RubyParser
        .parse(&SourceFile {
            relative_path: "app/shop.rb".to_string(),
            contents: source.to_string(),
        })
        .unwrap()
}

fn functions(parsed: &ParsedFile) -> Vec<(&str, SymbolKind, Option<&str>)> {
    parsed
        .symbols
        .iter()
        .filter(|s| matches!(s.kind, SymbolKind::Function | SymbolKind::Method))
        .map(|s| (s.name.as_str(), s.kind, s.parent.as_deref()))
        .collect()
}

fn calls<'a>(parsed: &'a ParsedFile, from: &str) -> Vec<&'a str> {
    let id = parsed.symbols.iter().find(|s| s.name == from).unwrap().id;
    parsed
        .relations
        .iter()
        .filter(|r| r.from == id && r.kind == RelationKind::Calls)
        .map(|r| r.to_name.as_str())
        .collect()
}

#[test]
fn nested_defs_and_closures_are_functions_of_their_scope() {
    let parsed = parse(
        "\
class Report
  FORMAT = ->(row) { row.join(',') }
  def render(rows)
    def header(cols); cols.first; end
    line = proc { |r| FORMAT.call(r) }
    rows.map { |r| line.call(r) }
  end
end
tidy = Proc.new { |s| s.strip }
",
    );
    assert_eq!(
        functions(&parsed),
        [
            ("render", SymbolKind::Method, Some("Report")),
            ("header", SymbolKind::Function, Some("render")),
            ("line", SymbolKind::Function, Some("render")),
            ("tidy", SymbolKind::Function, None),
        ]
    );
    // `FORMAT = ->…` is a constant: Ruby constants are not closures' names.
    assert!(parsed
        .symbols
        .iter()
        .any(|s| s.name == "FORMAT" && s.kind == SymbolKind::Constant));
    assert_eq!(calls(&parsed, "header"), ["first"]);
    assert_eq!(calls(&parsed, "line"), ["call"]);
    assert_eq!(calls(&parsed, "render"), ["map", "call"]);
    assert_eq!(calls(&parsed, "tidy"), ["strip"]);
}

#[test]
fn super_with_and_without_arguments_is_a_call() {
    let parsed = parse(
        "\
class Dog < Animal
  def initialize(name)
    super(name)
    @tricks = []
  end
  def speak
    super
    bark()
  end
end
",
    );
    assert_eq!(calls(&parsed, "initialize"), ["super"]);
    assert_eq!(calls(&parsed, "speak"), ["super", "bark"]);
}
