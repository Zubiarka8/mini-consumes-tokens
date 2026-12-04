#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{
    LanguageParser, ParseError, ParsedFile, RelationKind, SourceFile, SymbolKind, SymbolRecord,
};
use mct_lang_r::RParser;

fn parse(source: &str) -> ParsedFile {
    RParser
        .parse(&SourceFile {
            relative_path: "R/model.R".to_string(),
            contents: source.to_string(),
        })
        .unwrap()
}

fn symbol<'a>(parsed: &'a ParsedFile, name: &str) -> &'a SymbolRecord {
    parsed
        .symbols
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("no symbol `{name}` in {:?}", parsed.symbols))
}

fn member<'a>(parsed: &'a ParsedFile, parent: &str, name: &str) -> &'a SymbolRecord {
    parsed
        .symbols
        .iter()
        .find(|s| s.name == name && s.parent.as_deref() == Some(parent))
        .unwrap_or_else(|| panic!("no {parent}.{name} in {:?}", parsed.symbols))
}

fn relations<'a>(parsed: &'a ParsedFile, from: &SymbolRecord, kind: RelationKind) -> Vec<&'a str> {
    parsed
        .relations
        .iter()
        .filter(|r| r.from == from.id && r.kind == kind)
        .map(|r| r.to_name.as_str())
        .collect()
}

const MODEL: &str = "\
library(dplyr)
require(\"stats\")
source(\"helpers.R\")
LIMIT <- 10
counter = 0
add <- function(a, b = 2) { local <- helper(a); local + stats::sd(b) }
`%+%` <- function(x, y) paste(x, y)
10 -> ten
Account <- setRefClass(\"Account\", contains = \"Base\", fields = list(balance = \"numeric\"),
  methods = list(deposit = function(x) { balance <<- balance + x; invisible(.self) }))
setClass(\"Person\", representation(name = \"character\"), contains = \"Entity\")
setGeneric(\"greet\", function(obj, ...) standardGeneric(\"greet\"))
setMethod(\"greet\", \"Person\", function(obj, ...) cat(\"hi\", obj@name))
Stack <- R6::R6Class(\"Stack\", inherit = Base, public = list(items = list(),
  push = function(x) { self$items <- c(self$items, x); helper(x) }), private = list(secret = 1))
f <- function(x) { g <- function(y) y; g(x) |> h() }
x %>% filter(a > 1) %>% mutate(b = 2)
";

#[test]
fn registers_r_sources_in_both_cases() {
    assert_eq!(RParser.language_id(), "r");
    assert_eq!(RParser.file_extensions(), &["r", "R"]);
}

#[test]
fn bindings_get_their_kind() {
    let parsed = parse(MODEL);
    for (name, kind) in [
        ("model", SymbolKind::Module),
        ("add", SymbolKind::Function),
        ("%+%", SymbolKind::Function),
        ("ten", SymbolKind::Variable),
        ("f", SymbolKind::Function),
        ("LIMIT", SymbolKind::Variable),
        ("counter", SymbolKind::Variable),
        ("greet", SymbolKind::Function),
    ] {
        assert_eq!(symbol(&parsed, name).kind, kind, "{name}");
    }
}

#[test]
fn locals_nested_functions_and_parameters_belong_to_their_function() {
    let parsed = parse(MODEL);
    for (name, kind, parent) in [
        ("a", SymbolKind::Variable, "add"),
        ("b", SymbolKind::Variable, "add"),
        ("local", SymbolKind::Variable, "add"),
        ("g", SymbolKind::Function, "f"),
        ("y", SymbolKind::Variable, "g"),
    ] {
        let found = member(&parsed, parent, name);
        assert_eq!(found.kind, kind, "{name}");
    }
}

#[test]
fn library_require_and_source_are_imports() {
    let parsed = parse(MODEL);
    assert_eq!(
        relations(&parsed, symbol(&parsed, "model"), RelationKind::Imports),
        ["dplyr", "stats", "helpers"]
    );
}

#[test]
fn reference_classes_have_fields_methods_and_parents() {
    let parsed = parse(MODEL);
    assert_eq!(symbol(&parsed, "Account").kind, SymbolKind::Class);
    assert_eq!(
        member(&parsed, "Account", "balance").kind,
        SymbolKind::Field
    );
    assert_eq!(
        member(&parsed, "Account", "deposit").kind,
        SymbolKind::Method
    );
    assert_eq!(
        relations(&parsed, symbol(&parsed, "Account"), RelationKind::Extends),
        ["Base"]
    );
    // The variable the class is bound to is not a second symbol.
    assert_eq!(
        parsed
            .symbols
            .iter()
            .filter(|s| s.name == "Account")
            .count(),
        1
    );
}

#[test]
fn s4_classes_generics_and_methods() {
    let parsed = parse(MODEL);
    assert_eq!(symbol(&parsed, "Person").kind, SymbolKind::Class);
    assert_eq!(member(&parsed, "Person", "name").kind, SymbolKind::Field);
    assert_eq!(
        relations(&parsed, symbol(&parsed, "Person"), RelationKind::Extends),
        ["Entity"]
    );
    let method = member(&parsed, "Person", "greet");
    assert_eq!(method.kind, SymbolKind::Method);
    assert_eq!(relations(&parsed, method, RelationKind::Calls), ["cat"]);
}

#[test]
fn r6_classes_split_functions_from_fields() {
    let parsed = parse(MODEL);
    assert_eq!(symbol(&parsed, "Stack").kind, SymbolKind::Class);
    assert_eq!(member(&parsed, "Stack", "items").kind, SymbolKind::Field);
    assert_eq!(member(&parsed, "Stack", "secret").kind, SymbolKind::Field);
    let push = member(&parsed, "Stack", "push");
    assert_eq!(push.kind, SymbolKind::Method);
    assert_eq!(
        relations(&parsed, push, RelationKind::Calls),
        ["c", "helper"]
    );
    assert_eq!(
        relations(&parsed, symbol(&parsed, "Stack"), RelationKind::Extends),
        ["Base"]
    );
}

#[test]
fn calls_attach_to_the_enclosing_function() {
    let parsed = parse(MODEL);
    let add = relations(&parsed, symbol(&parsed, "add"), RelationKind::Calls);
    assert_eq!(add, ["helper", "sd"]);
    // Pipes and nested closures keep their calls with the function around them.
    assert_eq!(
        relations(&parsed, symbol(&parsed, "f"), RelationKind::Calls),
        ["g", "h"]
    );
    // Top-level pipelines belong to the file module.
    let module = relations(&parsed, symbol(&parsed, "model"), RelationKind::Calls);
    assert!(module.contains(&"filter") && module.contains(&"mutate"));
}

#[test]
fn deeply_nested_input_does_not_overflow_the_stack() {
    let depth = 5_000;
    let source = format!("x <- {}1{}\n", "(".repeat(depth), ")".repeat(depth));
    let _ = RParser.parse(&SourceFile {
        relative_path: "deep.R".to_string(),
        contents: source,
    });
}

#[test]
fn a_syntax_error_is_reported() {
    let err = RParser
        .parse(&SourceFile {
            relative_path: "bad.R".to_string(),
            contents: "f <- function( {\n".to_string(),
        })
        .unwrap_err();
    assert!(matches!(err, ParseError::Syntax { .. }));
}
