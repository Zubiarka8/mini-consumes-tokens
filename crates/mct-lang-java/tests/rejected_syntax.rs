//! Valid Java the grammar rejects must not drop the whole file, and what the
//! retry changes must not leak into names, lines or literals.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{LanguageParser, ParsedFile, SourceFile};
use mct_lang_java::JavaParser;

fn parse(contents: &str) -> Result<ParsedFile, mct_core::ParseError> {
    JavaParser.parse(&SourceFile {
        relative_path: "A.java".into(),
        contents: contents.to_string(),
    })
}

/// `(target, qualifier, line, column)` of every reference in `contents`.
fn references(contents: &str) -> Vec<(String, Option<String>, u32, u32)> {
    let parsed = parse(contents).unwrap();
    parsed
        .relations
        .iter()
        .enumerate()
        .filter(|(_, r)| r.kind == mct_core::RelationKind::References)
        .map(|(i, r)| {
            let target = parsed.relation_targets.iter().find(|t| t.relation == i);
            (
                r.to_name.clone(),
                target.and_then(|t| t.qualifier.clone()),
                r.location.line,
                r.location.column,
            )
        })
        .collect()
}

#[test]
fn a_qualified_record_pattern_keeps_the_file() {
    for body in [
        "return o instanceof Out.Rec(int v);",
        "return switch (o) { case Out.Rec(int v) when v > 1 -> true; default -> false; };",
        "return switch (o) { case a.b.Out.Rec(var v) -> true; default -> false; };",
        "return o instanceof Out . Rec (Out.In(var a, Out.In(int c, var d)), Out.T b);",
        "return o instanceof Box(Out.Rec(int v), java.util.List<Out.T> l);",
        "return o instanceof final Out.Rec(int v);",
        "return o instanceof Out./* c */Rec(int v);",
        "return o instanceof Größe.Rec(int v);",
        "switch (o) { case Out.X(), Out.Y() -> { } default -> { } } return true;",
    ] {
        let source = format!("class A {{ boolean f(Object o) {{ {body} }} void after() {{ }} }}");
        let parsed = parse(&source).unwrap_or_else(|e| panic!("{body}: {e:?}"));
        assert!(parsed.symbols.iter().any(|s| s.name == "after"), "{body}");
    }
}

#[test]
fn a_retried_pattern_is_named_and_placed_as_written() {
    let source =
        "class A {\n  boolean f(Object o) {\n    return o instanceof Out.Rec(int v);\n  }\n}\n";
    let references = references(source);
    assert!(
        references.contains(&("Rec".into(), Some("Out".into()), 3, 29)),
        "{references:?}"
    );
    assert!(references.iter().any(|r| r.0 == "Out"), "{references:?}");
}

#[test]
fn other_rejected_literals_keep_the_file() {
    let parsed = parse("class A { double a = 00d, b = 01.5, c = .05d; void after() { } }").unwrap();
    assert!(parsed.symbols.iter().any(|s| s.name == "after"));
    let parsed = parse("class A { String s = m(\"a\0b\"); void after() { } }").unwrap();
    assert!(parsed.symbols.iter().any(|s| s.name == "after"));
}

#[test]
fn text_that_only_looks_like_a_pattern_is_untouched() {
    let parsed = parse(
        "class A { boolean f(Object o) { return o instanceof Out.Rec(int v); }
          // case X.Y(int a) 00d
          String s() { return \"the case Foo.Bar(baz) is kept 00d\"; } char c = '\"'; }",
    )
    .unwrap();
    assert!(
        parsed
            .literals
            .iter()
            .any(|l| l.text == "the case Foo.Bar(baz) is kept 00d"),
        "{:?}",
        parsed.literals
    );
}

#[test]
fn malformed_java_is_still_rejected_at_its_line() {
    for source in [
        "class A {\n  boolean f(Object o) { return o instanceof Out.Rec(int v; }\n}",
        "class A {\n  void a( { }\n}",
        "class A {\n  int x = case Out.Rec(;\n}",
        "case A.B(",
        "class A { String s = \"open",
    ] {
        let Err(mct_core::ParseError::Syntax { .. }) = parse(source) else {
            panic!("accepted {source}");
        };
    }
    let deep = format!(
        "class A {{ boolean b = o instanceof {}",
        "A.B(".repeat(20_000)
    );
    assert!(parse(&deep).is_err());
}

#[test]
fn a_comment_before_a_type_is_not_its_qualifier() {
    let parsed = parse(
        "package a.c;
import a.p.Item;
class A {
  // Held for the parser.
  Item item;
}",
    )
    .unwrap();
    let reference = parsed
        .relations
        .iter()
        .position(|r| r.to_name == "Item" && r.kind == mct_core::RelationKind::References)
        .unwrap();
    let target = parsed
        .relation_targets
        .iter()
        .find(|t| t.relation == reference)
        .unwrap();
    assert_eq!(target.target_module.as_deref(), Some("a.p"));
}
