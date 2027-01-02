//! Valid syntax `tree-sitter-rust` 0.24.2 rejects, and errors a mask must
//! not hide (see `src/repair.rs`).

// Test code: an unwrap()/expect() here means a broken test precondition.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{LanguageParser, ParseError, ParsedFile, SourceFile};
use mct_lang_rust::RustParser;

fn parse(src: &str) -> Result<ParsedFile, ParseError> {
    RustParser.parse(&SourceFile {
        relative_path: "src/app.rs".into(),
        contents: src.into(),
    })
}

/// `name:line:column` of every symbol but the file's module.
fn symbols(src: &str) -> Vec<String> {
    let parsed = parse(src).unwrap();
    parsed.symbols[1..]
        .iter()
        .map(|s| format!("{}:{}:{}", s.name, s.location.line, s.location.column))
        .collect()
}

#[test]
fn safe_items_of_an_extern_block_are_read_from_the_source() {
    let src = "unsafe extern \"C\" {
    pub safe fn abs(x: i32) -> i32;
    safe static LIMIT: u32;
}
fn safe() { let text = \"call a safe fn here\"; }
";
    assert_eq!(
        symbols(src),
        ["abs:2:5", "x:2:21", "LIMIT:3:10", "safe:5:1", "text:5:17"]
    );
    let parsed = parse(src).unwrap();
    assert_eq!(
        parsed.symbol_details[0].signature.as_deref(),
        Some("pub safe fn abs(x: i32) -> i32")
    );
    assert_eq!(parsed.literals.last().unwrap().text, "call a safe fn here");
}

#[test]
fn a_struct_assignment_with_a_rest_is_read() {
    let src = "fn run(w: S) { let q; S { q, .. } = w; let S { r, .. } = w; }\n";
    assert_eq!(symbols(src), ["run:1:1", "w:1:8", "q:1:20", "r:1:48"]);
}

#[test]
fn a_rest_is_read_only_where_the_struct_is_assigned_to() {
    let items = "struct S { q: u8 }\nstruct T { s: S }\nstruct W(S);\n";
    // rustc accepts these.
    for body in [
        "fn f(w: S) { S { .. } = w; }",
        "fn f(w: S) { let q; (S { q, .. }) = w; drop(q); }",
        "fn f(w: S) { let q; (S { q, .. }, _) = (w, 1); drop(q); }",
        "fn f(w: [S; 1]) { let q; [S { q, .. }] = w; drop(q); }",
        "fn f(w: T) { let q; T { s: S { q, .. }, .. } = w; drop(q); }",
        "fn f(w: W) { let q; W(S { q, .. }) = w; drop(q); }",
    ] {
        assert!(parse(&format!("{items}{body}\n")).is_ok(), "{body}");
    }
    // rustc rejects these: E0797, a base is required after `..`.
    for body in [
        "fn f() { let x = S { .. }; }",
        "fn f() -> S { S { q: 1, .. } }",
        "fn f(mut w: S) { w = S { .. }; }",
        "fn f(w: u8) { S { .. }.q = w; }",
        "fn g(s: S) -> usize { 0 } fn f(mut a: [u8; 1]) { a[g(S { .. })] = 1; }",
        "fn f(w: S) { let q; S { q, .. } = w; let x = S { .. }; }",
    ] {
        let result = parse(&format!("{items}{body}\n"));
        assert!(matches!(result, Err(ParseError::Syntax { .. })), "{body}");
    }
}

#[test]
fn a_struct_pattern_with_a_turbofish_or_an_attribute_is_read() {
    let src = "fn run(g: G<u8>, s: S) {
    let G::<Vec<u8>> { a } = g;
    let S { #[cfg(any())] b, #[allow(x)] c: d, .. } = s;
}
";
    let names: Vec<String> = symbols(src);
    assert_eq!(
        names,
        ["run:1:1", "g:1:8", "s:1:18", "a:2:24", "b:3:27", "d:3:45"]
    );
}

#[test]
fn a_mask_does_not_accept_an_error() {
    for src in [
        "safe fn outside() {}\n",
        "fn f() { let x = [1, ..}; }\n",
        "fn f() { g(1, ..}\n",
        "unsafe extern \"C\" { safe fn a(; }\n",
        "fn f() { let S { #[cfg(x)] } = s; }\n",
        "fn f() { let S { #[cfg(x)] .. } = s; }\n",
        "fn f() { let G::<u8 { a } = g; }\n",
    ] {
        assert!(
            matches!(parse(src), Err(ParseError::Syntax { .. })),
            "{src}"
        );
    }
}
