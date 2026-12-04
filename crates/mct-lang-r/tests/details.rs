//! Declaration details (ADR-034): each function and method keeps its
//! header and its parameters with their defaults; `...` is variadic. R
//! writes no types and has no visibility keyword.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{ParameterKind, ParsedFile, SymbolDetail};
use mct_lang_r::RParser;

const SOURCE: &str = "\
summarise <- function(data, by = \"id\", ..., na.rm = TRUE) {
  aggregate(data, by)
}
square <- \\(x) x^2
Stack <- R6::R6Class(\"Stack\", public = list(
  push = function(item, times = 1L) invisible(self)
))
setGeneric(\"area\", function(shape) standardGeneric(\"area\"))
setMethod(\"area\", \"Circle\", function(shape) pi * shape@r^2)
";

fn parse(source: &str) -> ParsedFile {
    mct_corpus::parse_source(&RParser, "R/stats.R", "r", source)
}

fn detail<'a>(parsed: &'a ParsedFile, name: &str) -> &'a SymbolDetail {
    let id = parsed
        .symbols
        .iter()
        .find(|s| s.name == name && s.kind != mct_core::SymbolKind::Variable)
        .unwrap_or_else(|| panic!("no symbol {name}"))
        .id;
    parsed
        .symbol_details
        .iter()
        .find(|d| d.symbol == id)
        .unwrap_or_else(|| panic!("no details for {name}"))
}

type Row<'a> = (Option<&'a str>, Option<&'a str>, ParameterKind);

fn parameters(detail: &SymbolDetail) -> Vec<Row<'_>> {
    detail
        .parameters
        .iter()
        .map(|p| (p.name.as_deref(), p.default.as_deref(), p.kind))
        .collect()
}

#[test]
fn defaults_and_dots_are_kept() {
    let parsed = parse(SOURCE);
    let summarise = detail(&parsed, "summarise");
    assert_eq!(
        summarise.signature.as_deref(),
        Some("summarise <- function(data, by = \"id\", ..., na.rm = TRUE)")
    );
    assert!(summarise.parameters_known);
    assert_eq!(
        parameters(summarise),
        [
            (Some("data"), None, ParameterKind::Positional),
            (Some("by"), Some("\"id\""), ParameterKind::Positional),
            (Some("..."), None, ParameterKind::Variadic),
            (Some("na.rm"), Some("TRUE"), ParameterKind::Positional),
        ]
    );
    assert_eq!(summarise.return_type, None);
    assert!(summarise.parameters.iter().all(|p| p.type_text.is_none()));
}

#[test]
fn lambdas_and_class_methods_have_details() {
    let parsed = parse(SOURCE);
    assert_eq!(
        parameters(detail(&parsed, "square")),
        [(Some("x"), None, ParameterKind::Positional)]
    );
    assert_eq!(
        parameters(detail(&parsed, "push")),
        [
            (Some("item"), None, ParameterKind::Positional),
            (Some("times"), Some("1L"), ParameterKind::Positional),
        ]
    );
    let area = parsed
        .symbols
        .iter()
        .find(|s| s.name == "area" && s.kind == mct_core::SymbolKind::Method)
        .unwrap();
    let area = parsed
        .symbol_details
        .iter()
        .find(|d| d.symbol == area.id)
        .unwrap();
    assert_eq!(
        parameters(area),
        [(Some("shape"), None, ParameterKind::Positional)]
    );
}
