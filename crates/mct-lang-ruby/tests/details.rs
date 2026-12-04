//! Declaration details (ADR-034) of Ruby methods and named closures: the
//! header as written, every parameter kind with its default, and no return
//! type (Ruby writes none).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{LanguageParser, ParameterKind, ParsedFile, SourceFile, SymbolDetail};
use mct_lang_ruby::RubyParser;

fn parse(source: &str) -> ParsedFile {
    RubyParser
        .parse(&SourceFile {
            relative_path: "app/shop.rb".to_string(),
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

fn parameters(detail: &SymbolDetail) -> Vec<(Option<&str>, ParameterKind, Option<&str>)> {
    detail
        .parameters
        .iter()
        .map(|p| (p.name.as_deref(), p.kind, p.default.as_deref()))
        .collect()
}

#[test]
fn every_parameter_kind_with_its_default() {
    let parsed = parse(
        "class Cart\n  def add(item, qty = 1, *rest, price:, tax: 0.21, **opts, &done)\n    item\n  end\nend\n",
    );
    let add = detail(&parsed, "add");
    assert_eq!(
        add.signature.as_deref(),
        Some("def add(item, qty = 1, *rest, price:, tax: 0.21, **opts, &done)")
    );
    assert!(add.parameters_known);
    assert_eq!(
        parameters(add),
        [
            (Some("item"), ParameterKind::Positional, None),
            (Some("qty"), ParameterKind::Positional, Some("1")),
            (Some("rest"), ParameterKind::Variadic, None),
            (Some("price"), ParameterKind::KeywordOnly, None),
            (Some("tax"), ParameterKind::KeywordOnly, Some("0.21")),
            (Some("opts"), ParameterKind::KeywordVariadic, None),
            (Some("done"), ParameterKind::Positional, None),
        ]
    );
    // Ruby writes no types.
    assert!(add.return_type.is_none());
    assert!(add.parameters.iter().all(|p| p.type_text.is_none()));
}

#[test]
fn a_def_without_parameters_declares_none() {
    let parsed = parse("def total\n  0\nend\n");
    let total = detail(&parsed, "total");
    assert_eq!(total.signature.as_deref(), Some("def total"));
    assert!(total.parameters_known);
    assert!(total.parameters.is_empty());
}

#[test]
fn singleton_methods_and_forwarding_have_details() {
    let parsed =
        parse("class Cart\n  def self.build(*, **, &)\n  end\n  def relay(...)\n  end\nend\n");
    assert_eq!(
        detail(&parsed, "build").signature.as_deref(),
        Some("def self.build(*, **, &)")
    );
    assert_eq!(
        parameters(detail(&parsed, "relay")),
        [(None, ParameterKind::Variadic, None)]
    );
}

#[test]
fn named_closures_have_their_parameters() {
    let parsed =
        parse("square = ->(n, by = 2) { n * by }\nshout = lambda { |text| text.upcase }\n");
    let square = detail(&parsed, "square");
    assert_eq!(square.signature.as_deref(), Some("square = ->(n, by = 2)"));
    assert_eq!(
        parameters(square),
        [
            (Some("n"), ParameterKind::Positional, None),
            (Some("by"), ParameterKind::Positional, Some("2")),
        ]
    );
    assert_eq!(
        parameters(detail(&parsed, "shout")),
        [(Some("text"), ParameterKind::Positional, None)]
    );
}
