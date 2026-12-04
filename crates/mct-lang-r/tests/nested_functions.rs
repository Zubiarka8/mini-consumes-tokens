//! A function bound inside a function is a `Function` of it, lambdas
//! included, and its calls are its own; an anonymous function passed as an
//! argument keeps its calls with the function around it.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{ParsedFile, RelationKind, SymbolKind};
use mct_lang_r::RParser;

fn parse(source: &str) -> ParsedFile {
    mct_corpus::parse_source(&RParser, "R/report.R", "r", source)
}

fn function<'a>(parsed: &'a ParsedFile, name: &str) -> &'a mct_core::SymbolRecord {
    parsed
        .symbols
        .iter()
        .find(|s| s.name == name && s.kind == SymbolKind::Function)
        .unwrap_or_else(|| panic!("no function {name}"))
}

fn calls<'a>(parsed: &'a ParsedFile, from: &str) -> Vec<&'a str> {
    let id = function(parsed, from).id;
    parsed
        .relations
        .iter()
        .filter(|r| r.from == id && r.kind == RelationKind::Calls)
        .map(|r| r.to_name.as_str())
        .collect()
}

#[test]
fn nested_functions_and_lambdas_belong_to_their_function() {
    let parsed = parse(
        "\
render <- function(rows) {
  header <- function(col) toupper(col)
  tidy <- \\(r) trimws(r)
  lines <- vapply(rows, function(r) nchar(r), integer(1))
  paste(header(\"x\"), tidy(lines))
}
",
    );
    assert_eq!(function(&parsed, "render").parent, None);
    assert_eq!(
        function(&parsed, "header").parent.as_deref(),
        Some("render")
    );
    assert_eq!(function(&parsed, "tidy").parent.as_deref(), Some("render"));
    assert_eq!(calls(&parsed, "header"), ["toupper"]);
    assert_eq!(calls(&parsed, "tidy"), ["trimws"]);
    assert_eq!(
        calls(&parsed, "render"),
        ["vapply", "nchar", "integer", "paste", "header", "tidy"]
    );
}

#[test]
fn constructors_and_call_super_name_their_target() {
    let parsed = parse(
        "\
make <- function() {
  a <- Account$new(10)
  b <- pkg::Ledger$new()
  c <- new(\"Person\", name = \"x\")
  callSuper(a)
}
",
    );
    assert_eq!(
        calls(&parsed, "make"),
        ["Account", "Ledger", "Person", "super"]
    );
}
