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
fn a_header_split_by_a_condition_keeps_every_overload_and_the_rest_of_the_file() {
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
            found("Log", 15, 15),
            found("Save", 6, 10)
        ]
    );
    assert_eq!(
        targets(&parsed, RelationKind::Calls),
        [("Write", 9), ("Flush", 15), ("Write", 9)]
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
    // Tokens are one stream: the second header of a body is not in it.
    let mut methods = symbols(&parsed, source, SymbolKind::Method);
    methods.retain(|method| *method != found("F", 6, 8));
    assert_eq!(callables, methods);
    assert_eq!(callables.len(), 3);
}

#[test]
fn conditional_file_scoped_namespaces_own_only_their_types() {
    let source = "#if X\nnamespace A;\nclass InA { }\n#else\nnamespace B;\nclass InB { }\n#endif\nclass C\n{\n#if X\n    int a;\n#else\n    int b;\n#endif\n}\n";
    let parsed = parse(source);
    let parents: Vec<_> = parsed
        .symbols
        .iter()
        .filter(|s| s.kind == SymbolKind::Class)
        .map(|s| (s.name.as_str(), s.parent.as_deref()))
        .collect();
    assert_eq!(
        parents,
        [("InA", Some("A")), ("C", Some("A")), ("InB", Some("B"))]
    );
    assert_eq!(
        symbols(&parsed, source, SymbolKind::Field),
        [found("a", 11, 11), found("b", 13, 13)]
    );
    // `C` is one declaration with a qualified name in each namespace.
    let class = parsed.symbols.iter().find(|s| s.name == "C").unwrap();
    let aliases: Vec<_> = parsed
        .symbol_aliases
        .iter()
        .filter(|a| a.symbol == class.id)
        .map(|a| a.name.as_str())
        .collect();
    assert_eq!(aliases, ["A.C", "B.C"]);
}

#[test]
fn a_comment_marker_in_an_interpolation_hole_hides_no_branch() {
    for text in [
        r#"$"{p.Replace("//", "/")}""#,
        r#"$"{Url("/*")}""#,
        r#"$@"{Url(@"//x")}""#,
    ] {
        let source = format!(
            "class A {{\n void M() {{ var u = {text};\n#if X\n  Net();\n#else\n  Legacy();\n#endif\n }}\n#if X\n void N() {{ }}\n#else\n void OnlyLegacy() {{ }}\n#endif\n}}\n"
        );
        let parsed = parse(&source);
        let calls = targets(&parsed, RelationKind::Calls);
        assert!(calls.contains(&("Net", 4)), "{text}: {calls:?}");
        assert!(calls.contains(&("Legacy", 6)), "{text}: {calls:?}");
        assert_eq!(
            symbols(&parsed, &source, SymbolKind::Method),
            [
                found("M", 2, 8),
                found("N", 10, 10),
                found("OnlyLegacy", 12, 12)
            ]
        );
    }
}

#[test]
fn a_branch_that_never_parses_fails_the_file_on_its_line() {
    // The rest of the file is fine, but `int = ;` may stand for anything.
    let source = "class A {\n#if X\n int a;\n#else\n int = ;\n#endif\n#if Y\n void N() { }\n#else\n void OnlyLegacy() { }\n#endif\n}\n";
    let error = CSharpParser
        .parse(&SourceFile {
            relative_path: "A.cs".to_string(),
            contents: source.to_string(),
        })
        .unwrap_err();
    assert!(error.to_string().contains("line 5"), "{error}");
}

#[test]
fn every_branch_of_a_split_construct_is_indexed_once() {
    let source = r#"class A
{
#if X
    public void F(string key)
#else
    internal void F(string other)
#endif
    {
        Shared(
#if X
            Ascii.IsValid(key)
#else
            IsAscii(other)
#endif
        );
    }

    bool G()
#if X
        => New();
#else
    {
        return Old();
    }

    void OnlyLegacy() { }
#endif
}

#if X
public
#else
internal
#endif
class B : Base
{
    int field;
}
"#;
    let parsed = parse(source);
    // One body is one `F`, and `B` is one class whatever its modifier.
    assert_eq!(
        symbols(&parsed, source, SymbolKind::Method),
        [
            found("F", 4, 16),
            found("G", 18, 20),
            found("OnlyLegacy", 26, 26)
        ]
    );
    assert_eq!(
        symbols(&parsed, source, SymbolKind::Class),
        [found("A", 1, 28), found("B", 31, 38)]
    );
    assert_eq!(
        symbols(&parsed, source, SymbolKind::Field),
        [found("field", 37, 37)]
    );
    assert_eq!(
        targets(&parsed, RelationKind::Calls),
        [
            ("Shared", 9),
            ("IsValid", 11),
            ("New", 20),
            ("IsAscii", 13),
            ("Old", 23)
        ]
    );
    // The text of a signature is that of one branch.
    let signature = |name: &str| {
        let symbol = parsed.symbols.iter().find(|s| s.name == name).unwrap();
        let mut details = parsed.symbol_details.iter();
        let detail = details.find(|d| d.symbol == symbol.id).unwrap();
        let signature = detail.signature.as_deref().unwrap();
        signature.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    assert_eq!(signature("F"), "public void F(string key)");
    assert_eq!(signature("G"), "bool G()");
    assert_eq!(signature("B"), "public class B : Base");
    // The calls of a later branch belong to the declaration they are in.
    let from = |name: &str| {
        let call = parsed.relations.iter().find(|r| r.to_name == name).unwrap();
        let owner = parsed.symbols.iter().find(|s| s.id == call.from).unwrap();
        owner.name.as_str()
    };
    assert_eq!((from("IsAscii"), from("Old")), ("F", "G"));
    let extends = targets(&parsed, RelationKind::Extends);
    assert_eq!(extends, [("Base", 35)]);
}

#[test]
fn branches_with_opposite_conditions_are_paired() {
    let source = "class A {\n#if X\n void F() {\n#else\n void G() { {\n#endif\n  H();\n#if !X\n } }\n#else\n }\n#endif\n}\n";
    let parsed = parse(source);
    assert_eq!(
        symbols(&parsed, source, SymbolKind::Method),
        [found("F", 3, 11), found("G", 5, 9)]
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
    let receiver = parsed.symbols.iter().find(|s| s.name == "order").unwrap();
    assert_eq!(
        (
            receiver.kind,
            receiver.location.line,
            receiver.location.column
        ),
        (SymbolKind::Variable, 3, 21)
    );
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

#[test]
fn an_extension_receiver_types_the_calls_of_its_block_only() {
    let source = r#"static class E
{
    extension(Helper h)
    {
        public void Run() { h.Go(); }
        public int Size => h.Count();
        public void Shadow(Other o) { o.Stop(); }
    }
    extension<T>(List<T> h) { public void Each() { h.Walk(); } }
    extension(Unnamed) { public static void Make() { Unnamed.Build(); } }
    static void Outside() { h.Leave(); }
}
"#;
    let parsed = parse(source);
    let qualifier = |name: &str| {
        let call = parsed.relations.iter().position(|r| r.to_name == name);
        parsed
            .relation_targets
            .iter()
            .find(|t| Some(t.relation) == call)
            .and_then(|t| t.qualifier.as_deref())
    };
    assert_eq!(qualifier("Go"), Some("Helper"));
    assert_eq!(qualifier("Count"), Some("Helper"));
    assert_eq!(qualifier("Stop"), Some("Other"));
    assert_eq!(qualifier("Walk"), Some("List"));
    assert_eq!(qualifier("Build"), Some("Unnamed"));
    assert_eq!(qualifier("Leave"), None);
}

#[test]
fn every_header_of_a_split_body_makes_its_calls() {
    let source = "class A
{
#if X
    void Split1() {
#else
    void Split2() {
#endif
        Shared(new Box<Row>()); }
    void Shared(object o) { }
}
#if X
class AA
#else
class BB
#endif
    : Base
{ public void InBoth() { Shared(); } }
";
    let parsed = parse(source);
    let owner = |id| {
        let symbol = parsed.symbols.iter().find(|s| s.id == id).unwrap();
        symbol.name.as_str()
    };
    let from = |name: &str, line: u32| {
        let mut owners: Vec<_> = parsed
            .relations
            .iter()
            .filter(|r| r.to_name == name && r.location.line == line)
            .map(|r| owner(r.from))
            .collect();
        owners.sort_unstable();
        owners
    };
    for name in ["Shared", "Box", "Row"] {
        assert_eq!(from(name, 8), ["Split1", "Split2"], "{name}");
    }
    assert_eq!(from("Base", 16), ["AA", "BB"]);
    // A member of a type with two names is one symbol, with one caller each.
    assert_eq!(from("Shared", 17), ["InBoth"]);
    let member: Vec<_> = parsed
        .symbols
        .iter()
        .filter(|s| s.name == "InBoth")
        .collect();
    assert_eq!(member.len(), 1);
    assert_eq!(member[0].parent.as_deref(), Some("AA"));
    let mut aliases = parsed.symbol_aliases.iter();
    assert!(aliases.any(|a| a.symbol == member[0].id && a.name == "BB.InBoth"));
}

#[test]
fn a_body_split_at_both_ends_is_one_method_that_calls_once() {
    let source = "class C {
#if X
  public void F() {
#else
  internal void F() {
#endif
    Shared();
#if X
  }
#elif Y
    More(); }
#else
    Extra(); }
#endif
  void F(int a) { Shared(); }
}
";
    let parsed = parse(source);
    assert_eq!(
        symbols(&parsed, source, SymbolKind::Method),
        [found("F", 3, 9), found("F", 15, 15)]
    );
    let first = parsed.symbols.iter().find(|s| s.name == "F").unwrap().id;
    let calls = parsed.relations.iter();
    let calls: Vec<_> = calls
        .filter(|r| r.kind == RelationKind::Calls)
        .map(|r| (r.to_name.as_str(), r.location.line, r.from == first))
        .collect();
    assert_eq!(
        calls,
        [
            ("Shared", 7, true),
            ("Shared", 15, false),
            ("More", 11, true),
            ("Extra", 13, true)
        ]
    );
}

#[test]
fn a_namespace_and_a_type_of_the_same_name_inside_another_stay_apart() {
    // One inside the other is no second reading of it.
    let source = "namespace N {
#if X
  class A { }
#else
  namespace N { class B { } }
#endif
  class D { void M() {
#if X
    if (a) {
#else
    {
#endif
  } } }
}
";
    let parsed = parse(source);
    let spaces = parsed.symbols.iter().filter(|s| s.name == "N").count();
    assert_eq!(spaces, 2);
}

/// Every symbol but the file's module as `lines parent.name: signature`, and
/// every relation as `line owner -> target`, the owner by its first line.
fn everything(source: &str) -> (Vec<String>, Vec<String>) {
    let parsed = parse(source);
    let symbols = parsed.symbols.iter().skip(1).map(|s| {
        let detail = parsed.symbol_details.iter().find(|d| d.symbol == s.id);
        let signature = detail.and_then(|d| d.signature.as_deref()).unwrap_or("");
        let parent = s.parent.as_deref().unwrap_or("");
        let (line, end) = (s.location.line, s.location.end_line.unwrap());
        format!("{line}-{end} {parent}.{}: {signature}", s.name)
    });
    let relations = parsed.relations.iter().map(|r| {
        let owner = parsed.symbols.iter().find(|s| s.id == r.from).unwrap();
        let (line, first) = (r.location.line, owner.location.line);
        format!("{line} {}@{first} -> {}", owner.name, r.to_name)
    });
    let (mut symbols, mut relations): (Vec<_>, Vec<_>) = (symbols.collect(), relations.collect());
    symbols.sort_unstable();
    relations.sort_unstable();
    (symbols, relations)
}

#[track_caller]
fn assert_everything(source: &str, symbols: &[&str], relations: &[&str]) {
    let (found, related) = everything(source);
    assert_eq!(found, symbols, "symbols of\n{source}");
    assert_eq!(related, relations, "relations of\n{source}");
}

#[test]
fn an_overload_opened_in_a_branch_is_kept_when_the_last_brace_is_shared() {
    let split = "class C {
void F() {
a();
#if X
b();
#else
}
void F(int y) {
c();
#endif
d(); }
}
";
    let symbols = [
        "1-12 .C: class C",
        "2-11 C.F: void F()",
        "8-11 C.F: void F(int y)",
        "8-8 F.y: ",
    ];
    let relations = [
        "11 F@2 -> d",
        "11 F@8 -> d",
        "3 F@2 -> a",
        "5 F@2 -> b",
        "9 F@8 -> c",
    ];
    assert_everything(split, &symbols, &relations);

    // The same with the branches the other way round.
    let swapped = "class C {
void F() {
a();
#if X
}
void F(int y) {
c();
#else
b();
#endif
d(); }
}
";
    let symbols = [
        "1-12 .C: class C",
        "2-5 C.F: void F()",
        "6-11 C.F: void F(int y)",
        "6-6 F.y: ",
    ];
    let relations = [
        "11 F@2 -> d",
        "11 F@6 -> d",
        "3 F@2 -> a",
        "7 F@6 -> c",
        "9 F@2 -> b",
    ];
    assert_everything(swapped, &symbols, &relations);
}

#[test]
fn an_overload_opened_in_a_branch_is_kept_when_the_last_brace_is_split() {
    let source = "class C {
void F() {
#if X
x();
#else
}
void F(int y) {
#endif
s();
#if Y
w(); }
#else
z(); }
#endif
}
";
    let symbols = [
        "1-15 .C: class C",
        "2-11 C.F: void F()",
        "7-13 C.F: void F(int y)",
        "7-7 F.y: ",
    ];
    let relations = [
        "11 F@2 -> w",
        "11 F@7 -> w",
        "13 F@2 -> z",
        "13 F@7 -> z",
        "4 F@2 -> x",
        "9 F@2 -> s",
        "9 F@7 -> s",
    ];
    assert_everything(source, &symbols, &relations);
}

#[test]
fn headers_in_two_branches_are_one_method_only_with_the_same_parameters() {
    let source = |first: &str, second: &str| {
        format!(
            "class C {{
#if X
{first} {{
#else
void G() {{ g(); }}
{second} {{
#endif
s();
#if X
}}
#else
b(); }}
#endif
}}
"
        )
    };
    let relations = ["12 F@3 -> b", "5 G@5 -> g", "8 F@3 -> s"];
    let one = source("public void F(int a)", "internal void F(int b)");
    let symbols = [
        "1-14 .C: class C",
        "3-10 C.F: public void F(int a)",
        "3-3 F.a: ",
        "5-5 C.G: void G()",
        "6-6 F.b: ",
    ];
    assert_everything(&one, &symbols, &relations);

    let relations = ["12 F@6 -> b", "5 G@5 -> g", "8 F@3 -> s", "8 F@6 -> s"];
    let parameters = source("void F()", "void F(int y)");
    let symbols = [
        "1-14 .C: class C",
        "3-10 C.F: void F()",
        "5-5 C.G: void G()",
        "6-12 C.F: void F(int y)",
        "6-6 F.y: ",
    ];
    assert_everything(&parameters, &symbols, &relations);
    let generic = source("void F()", "void F<T>()");
    let symbols = [
        "1-14 .C: class C",
        "3-10 C.F: void F()",
        "5-5 C.G: void G()",
        "6-12 C.F: void F<T>()",
    ];
    assert_everything(&generic, &symbols, &relations);
}

#[test]
fn a_declaration_opened_in_a_branch_is_not_the_one_closed_before_it() {
    // Nothing in the headers tells these apart, but one reading has both.
    let partial = "partial class P {
void A() { a(); }
#if X
int z;
#else
}
partial class P {
#endif
void B() { b(); }
}
";
    let symbols = [
        "1-10 .P: partial class P",
        "2-2 P.A: void A()",
        "4-4 P.z: int z",
        "7-10 .P: partial class P",
        "9-9 P.B: void B()",
    ];
    assert_everything(partial, &symbols, &["2 A@2 -> a", "9 B@9 -> b"]);

    let types = "#if X
class A { void F() {
#else
class B { void F() {
#endif
s(); } }
";
    let symbols = [
        "2-6 .A: class A",
        "2-6 A.F: void F()",
        "4-6 .B: class B",
        "4-6 B.F: void F()",
    ];
    assert_everything(types, &symbols, &["6 F@2 -> s", "6 F@4 -> s"]);
}

#[test]
fn three_headers_in_as_many_branches_leave_no_symbol_twice() {
    let source = "class C {
#if X
public void F(int a) {
#elif Y
void F(long b) {
#elif Z
internal void F(long c) {
#else
private void F(int d) {
#endif
s(); }
}
";
    let symbols = [
        "1-12 .C: class C",
        "3-11 C.F: public void F(int a)",
        "3-3 F.a: ",
        "5-11 C.F: void F(long b)",
        "5-5 F.b: ",
        "7-7 F.c: ",
        "9-9 F.d: ",
    ];
    assert_everything(source, &symbols, &["11 F@3 -> s", "11 F@5 -> s"]);
}

#[test]
fn a_type_under_conditional_namespaces_with_two_headers_is_one_type() {
    let source = "#if X
namespace N1;
#else
namespace N2;
#endif
#if X
public class T
#else
internal class T
#endif
{ void M() { a(); } }
";
    let symbols = [
        "11-11 T.M: void M()",
        "2-11 .N1: ",
        "4-11 .N2: ",
        "7-11 N1.T: public class T",
    ];
    assert_everything(source, &symbols, &["11 M@11 -> a"]);
    let parsed = parse(source);
    let aliases: Vec<_> = parsed.symbol_aliases.iter().map(|a| &a.name).collect();
    assert!(aliases.iter().any(|a| *a == "N1.T") && aliases.iter().any(|a| *a == "N2.T"));
}

#[test]
fn headers_are_overloads_by_the_rules_of_the_language() {
    let methods = |first: &str, second: &str| {
        let source =
            format!("class C {{\n#if X\nvoid F({first} a) {{\n#else\nvoid F({second} a) {{\n#endif\n}} }}\n");
        symbols(&parse(&source), &source, SymbolKind::Method).len()
    };
    for (first, second) in [
        ("string?", "string"),
        ("List<object?>", "List<object>"),
        ("Row[]?", "Row[]"),
        ("Map<int, int>", "Map<int,int>"),
        ("ref int", "out int"),
    ] {
        assert_eq!(methods(first, second), 1, "{first} and {second}");
    }
    for (first, second) in [
        ("int?", "int"),
        ("ref int", "int"),
        ("ref int b, int", "int b, ref int"),
        ("Row[]", "Row"),
    ] {
        assert_eq!(methods(first, second), 2, "{first} and {second}");
    }
    let types = "#if X
public record R(int A)
#else
internal record R(string A)
#endif
{ void M() { } }
";
    assert_eq!(symbols(&parse(types), types, SymbolKind::Class).len(), 1);
    let indexers = types.replace("record R(int A)", "class C { int this[int a]");
    let indexers = indexers.replace(
        "internal record R(string A)",
        "public class C { int this[string a]",
    );
    let indexers = indexers.replace("{ void M() { } }", "{ get { return 1; } } }");
    assert_eq!(
        symbols(&parse(&indexers), &indexers, SymbolKind::Class).len(),
        1
    );
    assert_eq!(
        symbols(&parse(&indexers), &indexers, SymbolKind::Field).len(),
        2
    );
}
