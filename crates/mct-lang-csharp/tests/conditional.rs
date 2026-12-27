//! `#if` groups and the C# 13-15 syntax the 0.25 grammar reads: one of these
//! used to drop its whole file from the index.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{
    LanguageParser, ParsedFile, RelationKind, SourceFile, SymbolKind, TokenSource, Visibility,
};
use mct_lang_csharp::{CSharpParser, CSharpTokenSource};

fn parse(source: &str) -> ParsedFile {
    mct_corpus::parse_source(&CSharpParser, "src/Program.cs", "C#", source)
}

/// `(name, line, end line)` of every symbol of `kind`, after checking
/// that its span holds its name in the original text.
fn symbols(parsed: &ParsedFile, source: &str, kind: SymbolKind) -> Vec<(String, u32, u32)> {
    parsed
        .symbols
        .iter()
        .filter(|s| s.kind == kind)
        .map(|s| {
            let line_start: usize = source
                .split_inclusive('\n')
                .take(s.location.line as usize - 1)
                .map(str::len)
                .sum();
            let start = line_start + s.location.column as usize - 1;
            let span = &source[start..start + s.location.byte_len as usize];
            assert!(span.contains(&s.name), "{} not in {span:?}", s.name);
            (
                s.name.clone(),
                s.location.line,
                s.location.end_line.unwrap(),
            )
        })
        .collect()
}

fn targets(parsed: &ParsedFile, kind: RelationKind) -> Vec<(&str, u32)> {
    parsed
        .relations
        .iter()
        .filter(|r| r.kind == kind)
        .map(|r| (r.to_name.as_str(), r.location.line))
        .collect()
}

fn found(name: &str, line: u32, end: u32) -> (String, u32, u32) {
    (name.to_string(), line, end)
}

#[test]
fn a_header_split_by_a_condition_keeps_the_first_branch_and_the_rest_of_the_file() {
    let source = r#"class Store
{
#if NET // é
    public void Save(string key)
#else
    internal void Save(object key)
#endif
    {
        Write(key);
    }

#if DEBUG
    void Trace() { }
#else
    void Log() { Flush(); }
#endif
}
"#;
    let parsed = parse(source);
    assert_eq!(
        symbols(&parsed, source, SymbolKind::Method),
        [
            found("Save", 4, 10),
            found("Trace", 13, 13),
            found("Log", 15, 15)
        ]
    );
    assert_eq!(
        targets(&parsed, RelationKind::Calls),
        [("Write", 9), ("Flush", 15)]
    );
    let save = parsed.symbols.iter().find(|s| s.name == "Save").unwrap();
    let detail = parsed
        .symbol_details
        .iter()
        .find(|d| d.symbol == save.id)
        .unwrap();
    assert_eq!(detail.visibility, Some(Visibility::Public));
    assert_eq!(detail.parameters.len(), 1);
}

#[test]
fn the_token_source_sees_the_callables_the_parser_indexes() {
    let source = "class A\n{\n#if X\n    void F(int a)\n#else\n    void F()\n#endif\n    { G(); }\n#if X\n    void H() { }\n#else\n    void I() { }\n#endif\n}\n";
    let parsed = parse(source);
    let tokenized = CSharpTokenSource.tokenize("A.cs", source).unwrap();
    let callables: Vec<_> = tokenized
        .callables
        .unwrap()
        .into_iter()
        .map(|c| (c.name, c.lines.start, c.lines.end))
        .collect();
    assert_eq!(callables, symbols(&parsed, source, SymbolKind::Method));
    assert_eq!(callables.len(), 3);
}

#[test]
fn conditional_file_scoped_namespaces_keep_both_branches_of_other_groups() {
    let source = "#if X\nnamespace A;\n#else\nnamespace B;\n#endif\nclass C\n{\n#if X\n    int a;\n#else\n    int b;\n#endif\n}\n";
    let parsed = parse(source);
    let class = parsed.symbols.iter().find(|s| s.name == "C").unwrap();
    assert_eq!(class.parent.as_deref(), Some("A"));
    assert_eq!(
        symbols(&parsed, source, SymbolKind::Field),
        [found("a", 9, 9), found("b", 11, 11)]
    );
}

#[test]
fn a_real_syntax_error_is_still_reported_on_its_line() {
    let source = "class A\n{\n#if X\n    int a;\n#else\n    int b;\n#endif\n    void M( { }\n}\n";
    let error = CSharpParser
        .parse(&SourceFile {
            relative_path: "A.cs".to_string(),
            contents: source.to_string(),
        })
        .unwrap_err();
    assert!(error.to_string().contains("line 8"), "{error}");
}

#[test]
fn extension_blocks_and_unions_are_indexed() {
    let source = r#"static class Extensions
{
    extension(Order order)
    {
        public bool IsEmpty => Check(order);
        void Clear() { }
    }
}
union Shape(Circle, Square)
{
    public int Sides() => 0;
}
"#;
    let parsed = parse(source);
    assert_eq!(
        symbols(&parsed, source, SymbolKind::Struct),
        [found("Shape", 9, 12)]
    );
    for (name, parent) in [
        ("IsEmpty", "Extensions"),
        ("Clear", "Extensions"),
        ("Sides", "Shape"),
    ] {
        let symbol = parsed.symbols.iter().find(|s| s.name == name).unwrap();
        assert_eq!(symbol.parent.as_deref(), Some(parent), "{name}");
    }
    assert!(!parsed.symbols.iter().any(|s| s.name == "extension"));
    let references = targets(&parsed, RelationKind::References);
    for expected in [("Order", 3), ("Circle", 9), ("Square", 9)] {
        assert!(
            references.contains(&expected),
            "{expected:?}: {references:?}"
        );
    }
    assert_eq!(targets(&parsed, RelationKind::Calls), [("Check", 5)]);
}

#[test]
fn recent_syntax_no_longer_drops_the_file() {
    for source in [
        "class A { void M(A a) { a?.Next = Make(); } }",
        "class A { void M<T>(T t) where T : allows ref struct { Make(); } }",
        "ref partial struct A { void M() { Make(); } }",
        "class A { void M() { Unsafe.Add(ref root, i++) = Make(); } }",
    ] {
        let parsed = parse(source);
        assert!(
            parsed
                .relations
                .iter()
                .any(|r| r.kind == RelationKind::Calls && r.to_name == "Make"),
            "{source}"
        );
    }
}

#[test]
fn a_null_conditional_call_keeps_its_receiver() {
    let source = "class A { void M(Store s) { s?.Save(); s?.Items.Clear(); s?.Open()?.Close(); } }";
    let parsed = parse(source);
    let qualifier = |name: &str| {
        let call = parsed
            .relations
            .iter()
            .position(|r| r.kind == RelationKind::Calls && r.to_name == name)
            .unwrap();
        parsed
            .relation_targets
            .iter()
            .find(|t| t.relation == call)
            .and_then(|t| t.qualifier.clone())
    };
    assert_eq!(qualifier("Save").as_deref(), Some("Store"));
    assert_eq!(qualifier("Open").as_deref(), Some("Store"));
    // What `Items` and `Open()` return is unknown.
    assert_eq!(qualifier("Clear"), None);
    assert_eq!(qualifier("Close"), None);
}

#[test]
fn deconstruction_declares_its_locals_and_a_product_is_no_pointer() {
    let source = "class A { void M(A o) { foreach (var (k, v) in o) { } var (l, r) = o; F(o.Size * n, o is Color.Red); } }";
    let parsed = parse(source);
    let names: Vec<_> = symbols(&parsed, source, SymbolKind::Variable)
        .into_iter()
        .map(|s| s.0)
        .collect();
    assert_eq!(names, ["o", "k", "v", "l", "r"]);
    let references = targets(&parsed, RelationKind::References);
    assert_eq!(references, [("A", 1), ("Red", 1), ("Color", 1)]);
}
