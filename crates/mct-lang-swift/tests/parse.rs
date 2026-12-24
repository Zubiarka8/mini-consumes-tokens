#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{
    LanguageParser, ParseError, ParsedFile, RelationKind, SourceFile, SymbolKind, SymbolRecord,
};
use mct_lang_swift::SwiftParser;

fn parse(source: &str) -> ParsedFile {
    SwiftParser
        .parse(&SourceFile {
            relative_path: "App/Zoo.swift".to_string(),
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

fn relations<'a>(parsed: &'a ParsedFile, from: &str, kind: RelationKind) -> Vec<&'a str> {
    let id = symbol(parsed, from).id;
    parsed
        .relations
        .iter()
        .filter(|r| r.from == id && r.kind == kind)
        .map(|r| r.to_name.as_str())
        .collect()
}

const ZOO: &str = "\
import Foundation
import struct Foo.Bar
protocol Greeter: Named { func greet(name: String) -> String; var title: String { get } }
class Animal: Base, Greeter {
    var name: String
    static let shared = Animal(name: \"x\")
    init(name: String) { self.name = name; super.init() }
    deinit { print(\"bye\") }
    func greet(name: String) -> String { return helper(name) + self.other() }
    subscript(i: Int) -> Int { return i }
    struct Inner { var z: Int }
}
struct Point { var x: Int }
enum Dir: String { case up, down(Int) }
extension Animal: Other { func extra() { run() } }
actor Counter { var n = 0 }
typealias Label = String
func helper(_ s: String) -> String { let local = s; return local }
let limit = 3
var counter = 0
";

#[test]
fn registers_swift_sources_only() {
    assert_eq!(SwiftParser.language_id(), "swift");
    assert_eq!(SwiftParser.file_extensions(), &["swift"]);
}

#[test]
fn type_declarations_get_their_kind() {
    let parsed = parse(ZOO);
    let kinds = [
        ("Animal", SymbolKind::Class),
        ("Counter", SymbolKind::Class),
        ("Point", SymbolKind::Struct),
        ("Dir", SymbolKind::Enum),
        ("Greeter", SymbolKind::Interface),
        ("Label", SymbolKind::TypeAlias),
    ];
    for (name, kind) in kinds {
        assert_eq!(symbol(&parsed, name).kind, kind, "{name}");
    }
}

#[test]
fn inherited_types_are_implements_and_protocol_parents_are_extends() {
    let parsed = parse(ZOO);
    assert_eq!(
        relations(&parsed, "Animal", RelationKind::Implements),
        ["Base", "Greeter"]
    );
    assert_eq!(
        relations(&parsed, "Greeter", RelationKind::Extends),
        ["Named"]
    );
}

#[test]
fn methods_belong_to_their_type_and_functions_to_the_file() {
    let parsed = parse(ZOO);
    for (name, parent) in [
        ("greet", "Animal"),
        ("init", "Animal"),
        ("deinit", "Animal"),
    ] {
        let method = parsed
            .symbols
            .iter()
            .find(|s| s.name == name && s.parent.as_deref() == Some(parent))
            .unwrap_or_else(|| panic!("no {parent}.{name}"));
        assert_eq!(method.kind, SymbolKind::Method);
    }
    assert_eq!(symbol(&parsed, "subscript").kind, SymbolKind::Method);
    assert_eq!(symbol(&parsed, "helper").kind, SymbolKind::Function);
    assert_eq!(symbol(&parsed, "helper").parent, None);
}

#[test]
fn protocol_requirements_are_members_of_the_protocol() {
    let parsed = parse(ZOO);
    let requirement = parsed
        .symbols
        .iter()
        .find(|s| s.name == "greet" && s.parent.as_deref() == Some("Greeter"))
        .unwrap();
    assert_eq!(requirement.kind, SymbolKind::Method);
    let title = symbol(&parsed, "title");
    assert_eq!(
        (title.kind, title.parent.as_deref()),
        (SymbolKind::Field, Some("Greeter"))
    );
}

#[test]
fn properties_cases_and_file_scope_bindings() {
    let parsed = parse(ZOO);
    for (name, kind, parent) in [
        ("name", SymbolKind::Field, Some("Animal")),
        ("shared", SymbolKind::Field, Some("Animal")),
        ("z", SymbolKind::Field, Some("Inner")),
        ("up", SymbolKind::Constant, Some("Dir")),
        ("down", SymbolKind::Constant, Some("Dir")),
        ("limit", SymbolKind::Constant, None),
        ("counter", SymbolKind::Variable, None),
    ] {
        // `greet(name:)` has a parameter of the same name: skip it.
        let s = parsed
            .symbols
            .iter()
            .find(|s| s.name == name && s.parent.as_deref() != Some("greet"))
            .unwrap();
        assert_eq!((s.kind, s.parent.as_deref()), (kind, parent), "{name}");
    }
}

#[test]
fn a_local_is_a_variable_of_its_function() {
    let parsed = parse(ZOO);
    let local = symbol(&parsed, "local");
    assert_eq!(local.kind, SymbolKind::Variable);
    assert!(parsed.symbols.iter().any(|s| {
        matches!(s.kind, SymbolKind::Function | SymbolKind::Method)
            && local.parent.as_deref() == Some(s.name.as_str())
    }));
}

#[test]
fn an_extension_adds_members_to_its_type_without_a_new_symbol() {
    let parsed = parse(ZOO);
    let extra = parsed.symbols.iter().find(|s| s.name == "extra").unwrap();
    assert_eq!(extra.parent.as_deref(), Some("Animal"));
    let animals = parsed.symbols.iter().filter(|s| s.name == "Animal").count();
    assert_eq!(animals, 1);
    assert_eq!(relations(&parsed, "extra", RelationKind::Calls), ["run"]);
}

#[test]
fn calls_attach_to_the_enclosing_function() {
    let parsed = parse(ZOO);
    // `greet` is also a protocol requirement; the call belongs to the class's.
    let greet = parsed
        .symbols
        .iter()
        .find(|s| s.name == "greet" && s.parent.as_deref() == Some("Animal"))
        .unwrap();
    let mut callees: Vec<&str> = parsed
        .relations
        .iter()
        .filter(|r| r.from == greet.id && r.kind == RelationKind::Calls)
        .map(|r| r.to_name.as_str())
        .collect();
    // `helper(name) + self.other()`: both calls, in the grammar's order.
    callees.sort_unstable();
    assert_eq!(callees, ["helper", "other"]);
    assert_eq!(relations(&parsed, "deinit", RelationKind::Calls), ["print"]);
    assert_eq!(relations(&parsed, "init", RelationKind::Calls), ["init"]);
}

#[test]
fn imports_are_recorded_on_the_module() {
    let parsed = parse(ZOO);
    assert_eq!(
        relations(&parsed, "Zoo", RelationKind::Imports),
        ["Foundation", "Foo.Bar"]
    );
    assert_eq!(symbol(&parsed, "Zoo").kind, SymbolKind::Module);
}

#[test]
fn a_closure_call_belongs_to_the_function_around_it() {
    let parsed = parse("func run() { items.forEach { item in handle(item) } }\n");
    assert_eq!(
        relations(&parsed, "run", RelationKind::Calls),
        ["forEach", "handle"]
    );
}

#[test]
fn deeply_nested_input_does_not_overflow_the_stack() {
    let depth = 5_000;
    let source = format!("let x = {}1{}\n", "(".repeat(depth), ")".repeat(depth));
    let _ = SwiftParser.parse(&SourceFile {
        relative_path: "deep.swift".to_string(),
        contents: source,
    });
}

#[test]
fn a_syntax_error_is_reported_with_its_line() {
    let err = SwiftParser
        .parse(&SourceFile {
            relative_path: "bad.swift".to_string(),
            contents: "func ok() {}\nfunc broken( {\n".to_string(),
        })
        .unwrap_err();
    assert!(matches!(err, ParseError::Syntax { line: 2, .. }));
}

#[test]
fn nested_types_closures_and_initializer_calls() {
    let parsed = parse(
        "class Outer {\n    struct Inner { var z: Int }\n    static let shared = Outer()\n}\nlet double = { (x: Int) in x * 2 }\n",
    );
    let inner = symbol(&parsed, "Inner");
    assert_eq!(
        (inner.kind, inner.parent.as_deref()),
        (SymbolKind::Struct, Some("Outer"))
    );
    // A closure bound to a file-scope name is a symbol of its own.
    assert_eq!(symbol(&parsed, "double").kind, SymbolKind::Constant);
    // `Outer()` calls the initializer, recorded as a call to the type name.
    assert_eq!(relations(&parsed, "Outer", RelationKind::Calls), ["Outer"]);
}

#[test]
fn a_type_alias_in_a_type_belongs_to_it() {
    let parsed = parse("struct Box {\n    typealias Item = Int\n}\ntypealias Boxes = [Box]\n");
    let item = symbol(&parsed, "Item");
    assert_eq!(
        (item.kind, item.parent.as_deref()),
        (SymbolKind::TypeAlias, Some("Box"))
    );
    assert_eq!(symbol(&parsed, "Boxes").parent, None);
}

fn detail<'a>(parsed: &'a ParsedFile, name: &str) -> &'a mct_core::SymbolDetail {
    let id = symbol(parsed, name).id;
    parsed
        .symbol_details
        .iter()
        .find(|d| d.symbol == id)
        .unwrap()
}

#[test]
fn a_function_records_parameters_defaults_and_its_return_type() {
    let parsed = parse(
        "class A {\n    @discardableResult\n    public static func pick(_ value: Int, to limit: Int = 3, rest: Int...) async throws -> [String: Int]? { nil }\n    open override func run() {}\n}\n",
    );
    let pick = detail(&parsed, "pick");
    let params: Vec<_> = pick
        .parameters
        .iter()
        .map(|p| {
            (
                p.name.as_deref(),
                p.type_text.as_ref().map(|t| t.text.as_str()),
                p.default.as_deref(),
                p.kind,
            )
        })
        .collect();
    assert_eq!(
        params,
        [
            (
                Some("value"),
                Some("Int"),
                None,
                mct_core::ParameterKind::Positional
            ),
            (
                Some("limit"),
                Some("Int"),
                Some("3"),
                mct_core::ParameterKind::Positional
            ),
            (
                Some("rest"),
                Some("Int"),
                None,
                mct_core::ParameterKind::Variadic
            ),
        ]
    );
    assert_eq!(
        pick.return_type.as_ref().map(|t| t.text.as_str()),
        Some("[String: Int]?")
    );
    assert_eq!(pick.visibility, Some(mct_core::Visibility::Public));
    assert_eq!(
        pick.modifiers,
        [mct_core::Modifier::Async, mct_core::Modifier::Static]
    );
    // The attribute is not part of the header.
    assert!(pick
        .signature
        .as_deref()
        .unwrap()
        .starts_with("public static func pick("));
    let run = detail(&parsed, "run");
    assert!(run.parameters_known && run.parameters.is_empty());
    assert_eq!(run.return_type, None);
    assert_eq!(
        run.modifiers,
        [mct_core::Modifier::Open, mct_core::Modifier::Override]
    );
}

/// Names of the calls and of the symbols making them.
fn calls_of(parsed: &ParsedFile) -> Vec<(String, String)> {
    let name = |id| {
        let symbol = parsed.symbols.iter().find(|s| s.id == id);
        symbol.map(|s| s.name.clone()).unwrap_or_default()
    };
    let mut calls: Vec<_> = parsed
        .relations
        .iter()
        .filter(|r| r.kind == RelationKind::Calls)
        .map(|r| (name(r.from), r.to_name.clone()))
        .collect();
    calls.sort_unstable();
    calls
}

#[test]
fn a_leading_multiply_or_modulo_reads_like_a_trailing_one() {
    for operator in ["*", "%"] {
        let source = |line_break: String| {
            format!(
                "struct S {{\n    func f(a: Int) {{\n        var x = 0\n        x = a.g() + h(a){line_break}i(a).j() / 2\n    }}\n    func after() {{}}\n}}\n"
            )
        };
        let leading = parse(&source(format!("\n            {operator} ")));
        let trailing = parse(&source(format!(" {operator}\n            ")));
        assert_eq!(calls_of(&leading), calls_of(&trailing));
        assert_eq!(leading.symbols.len(), trailing.symbols.len());
        assert_eq!(symbol(&leading, "after").location.line, 7);
    }
}

#[test]
fn comments_and_strings_are_read_as_written_next_to_a_continuation() {
    let parsed = parse(
        "/*\n * not() an operator\n */\nlet text = \"\"\"\n    * the first item of the list\n    \"\"\"\nfunc f(a: Int) -> Int {\n    return a\n        * a\n}\n",
    );
    assert!(parsed
        .literals
        .iter()
        .any(|l| l.text.contains("* the first item")));
    assert!(calls_of(&parsed).is_empty());
}

#[test]
fn invalid_or_unsupported_lines_stay_diagnosed() {
    for body in [
        "let x = (a)\n        * \n    return x +",
        "* a\n    return 1",
        "g(a,\n        * a)\n    return 1",
        "return\n        * a +",
        "return a\n        * a\n    let = 1",
        // Unsupported by the grammar, so reported rather than guessed.
        "return a\n        === a",
    ] {
        let result = SwiftParser.parse(&SourceFile {
            relative_path: "App/Bad.swift".to_string(),
            contents: format!("func f(a: Int) -> Int {{\n    {body}\n}}\n"),
        });
        assert!(matches!(result, Err(ParseError::Syntax { .. })), "{body}");
    }
}

fn qualified(source: &str) -> Vec<String> {
    let parsed = parse(source);
    parsed
        .relation_targets
        .iter()
        .filter(|t| parsed.relations[t.relation].kind == RelationKind::Calls)
        .map(|t| parsed.relations[t.relation].to_name.clone())
        .collect()
}

#[test]
fn a_call_is_qualified_when_the_file_declares_the_type_and_signature() {
    assert_eq!(
        qualified(
            "struct A {\n    static func s() {}\n    func go(_ x: Int, to y: Int) {}\n    func run() { go(1, to: 2); self.go(1, to: 2); Self.s(); A.s() }\n}\n"
        ),
        ["go", "go", "s", "s"]
    );
}

#[test]
fn a_call_without_that_evidence_keeps_every_candidate() {
    for source in [
        // Type declared elsewhere: may be an alias, module or variable.
        "struct A { func run() { B.s() } }",
        "typealias B = C\nstruct A { func run() { B.s() } }",
        "extension A { func go() {}\n func run() { go(); self.go() } }",
        // Another signature, as of an overload or an inherited method.
        "struct A { func go(x: Int) {}\n func run() { go(); self.go(y: 1) } }",
        "struct A { func go(_ f: () -> Void) {}\n func run() { go {} } }",
        // The name is rebound.
        "struct A { func go() {}\n func run(go: () -> Void) { go() } }",
        "struct A { func go() {}\n func run() { let go = other; go() } }",
        "struct A { func go() {}\n func run() { func go() {}\n go() } }",
        "struct A { func go() {}\n func run() { list.forEach { go in go() } } }",
        "struct B { static func s() {} }\nstruct A { func run(B: C) { B.s() } }",
        "struct B { static func s() {} }\nstruct A { let B: C\n func run() { B.s() } }",
        // A local type has its own `self`.
        "struct A { func go() {}\n func run() { struct L { func f() { self.go() } } } }",
    ] {
        assert!(qualified(source).is_empty(), "{source}");
    }
}
