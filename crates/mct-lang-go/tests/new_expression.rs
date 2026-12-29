//! `new(expr)` (Go 1.26): the argument may be a value, not only a type.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{LanguageParser, ParseError, ParsedFile, RelationKind, SourceFile, SymbolKind};
use mct_lang_go::GoParser;

fn parse(body: &str) -> Result<ParsedFile, ParseError> {
    GoParser.parse(&SourceFile {
        relative_path: "app/run.go".to_string(),
        contents: format!("package app\n\n{body}\n"),
    })
}

#[test]
fn every_expression_argument_is_accepted() {
    for argument in [
        "\"x\"",
        "1",
        "1 + 2",
        "true",
        "x",
        "f()",
        "int64(10)",
        "[]int{1}",
        "[]string{\")\", `(`}",
        "map[string]int{\"a\": 1}",
        "struct{ a int }{1}",
        "func() int { return 1 }()",
        "new(1)",
        "f(new(new(\"deep\")))",
        "'('",
        "1 /* ) */",
    ] {
        let source = format!("func run() {{\n\tp := new({argument})\n\t_ = p\n}}");
        assert!(parse(&source).is_ok(), "new({argument})");
    }
}

#[test]
fn a_type_argument_beside_an_expression_one_still_names_a_type() {
    let source = "type T struct{}\n\nfunc run() {\n\t_ = new([]T)\n\t_ = new(map[string]T)\n\t_ = new(1)\n\t_ = new(chan T)\n}";
    assert!(parse(source).is_ok());
}

#[test]
fn names_and_positions_are_those_of_the_source() {
    let parsed =
        parse("func run() {\n\ta := new(1)\n\tb := new(load(\"é\"))\n\tsave(a, b)\n}").unwrap();
    assert!(parsed
        .symbols
        .iter()
        .any(|s| s.name == "run" && s.kind == SymbolKind::Function));
    let calls: Vec<_> = parsed
        .relations
        .iter()
        .filter(|r| r.kind == RelationKind::Calls)
        .map(|r| (r.to_name.as_str(), r.location.line, r.location.column))
        .collect();
    assert!(calls.contains(&("load", 5, 11)), "{calls:?}");
    assert!(calls.contains(&("save", 6, 2)), "{calls:?}");
    assert!(!calls.iter().any(|(name, ..)| *name == "neW"), "{calls:?}");
}

#[test]
fn a_real_error_is_still_reported() {
    for body in [
        "func run() { _ = new(1 }",
        "func run() { _ = new(1); x := := 2 }",
        "func run() { _ = new(1 +) }",
        "func run() { _ = new(\"open) }",
    ] {
        assert!(
            matches!(parse(body), Err(ParseError::Syntax { .. })),
            "{body}"
        );
    }
}

#[test]
fn deeply_nested_or_unclosed_calls_stay_bounded() {
    let started = std::time::Instant::now();
    let _ = parse(&format!("var x = {}", "new(".repeat(50_000)));
    let _ = parse(&format!("var x = 1 + {}", "new ".repeat(50_000)));
    let _ = parse(&format!(
        "var x = {}1{}",
        "new(".repeat(400),
        ")".repeat(400)
    ));
    assert!(started.elapsed().as_secs() < 10);
}
