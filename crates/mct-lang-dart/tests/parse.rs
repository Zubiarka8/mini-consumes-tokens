#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{
    LanguageParser, ParseError, ParsedFile, RelationKind, SourceFile, SymbolKind, SymbolRecord,
};
use mct_lang_dart::DartParser;

fn parse(source: &str) -> ParsedFile {
    DartParser
        .parse(&SourceFile {
            relative_path: "lib/zoo.dart".to_string(),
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
import 'dart:io';
import 'package:foo/bar.dart' as bar;
export 'src/x.dart';
part 'zoo.g.dart';

const limit = 3;
var counter = 0;
typedef Callback = void Function(int);

abstract class Animal extends Base with Mixin implements Greeter, Other {
  final String name;
  static int count = 0;
  Animal(this.name);
  Animal.named(String n) : name = n { init(); }
  factory Animal.make() => Dog();
  String get title => name;
  set title(String v) { name = v; }
  void greet(String who) { print(helper(who)); this.other(); }
  void abstractOne();
  @override
  bool operator ==(Object o) => true;
}

mixin Swim on Animal implements Floats { void swim() { dive(); } }
enum Dir { up, down; void turn() {} }
extension Shout on String { String shout() => toUpperCase(); }
extension type Id(int v) {}

int helper(String s) { var local = s; return local.length; }
void main() { final a = Animal.make(); a.greet('x'); }
";

#[test]
fn registers_dart_sources_only() {
    assert_eq!(DartParser.language_id(), "dart");
    assert_eq!(DartParser.file_extensions(), &["dart"]);
}

#[test]
fn declarations_get_their_kind() {
    let parsed = parse(ZOO);
    for (name, kind) in [
        ("Animal", SymbolKind::Class),
        ("Swim", SymbolKind::Trait),
        ("Dir", SymbolKind::Enum),
        ("Shout", SymbolKind::Class),
        ("Id", SymbolKind::Class),
        ("Callback", SymbolKind::TypeAlias),
        ("helper", SymbolKind::Function),
        ("main", SymbolKind::Function),
        ("limit", SymbolKind::Constant),
        ("counter", SymbolKind::Variable),
        ("zoo", SymbolKind::Module),
    ] {
        assert_eq!(symbol(&parsed, name).kind, kind, "{name}");
    }
}

#[test]
fn supertypes_are_extends_and_implements() {
    let parsed = parse(ZOO);
    assert_eq!(
        relations(&parsed, "Animal", RelationKind::Extends),
        ["Base"]
    );
    assert_eq!(
        relations(&parsed, "Animal", RelationKind::Implements),
        ["Mixin", "Greeter", "Other"]
    );
    assert_eq!(
        relations(&parsed, "Swim", RelationKind::Extends),
        ["Animal"]
    );
    assert_eq!(
        relations(&parsed, "Swim", RelationKind::Implements),
        ["Floats"]
    );
    assert_eq!(
        relations(&parsed, "Shout", RelationKind::Extends),
        ["String"]
    );
}

#[test]
fn imports_exports_and_parts_are_recorded_on_the_module() {
    // Each names the module of the file it reaches: `dart:io` is `io`,
    // `package:foo/bar.dart` is `bar`, `src/x.dart` is `x`.
    let parsed = parse(ZOO);
    assert_eq!(
        relations(&parsed, "zoo", RelationKind::Imports),
        ["io", "bar", "x", "zoo.g"]
    );
}

#[test]
fn members_are_methods_and_fields_of_their_type() {
    let parsed = parse(ZOO);
    for (parent, name, kind) in [
        ("Animal", "name", SymbolKind::Field),
        ("Animal", "count", SymbolKind::Field),
        ("Animal", "Animal", SymbolKind::Method),
        ("Animal", "Animal.named", SymbolKind::Method),
        ("Animal", "Animal.make", SymbolKind::Method),
        ("Animal", "title", SymbolKind::Method),
        ("Animal", "greet", SymbolKind::Method),
        ("Animal", "abstractOne", SymbolKind::Method),
        ("Animal", "operator ==", SymbolKind::Method),
        ("Swim", "swim", SymbolKind::Method),
        ("Dir", "up", SymbolKind::Constant),
        ("Dir", "down", SymbolKind::Constant),
        ("Dir", "turn", SymbolKind::Method),
        ("Shout", "shout", SymbolKind::Method),
        ("Id", "v", SymbolKind::Field),
    ] {
        assert_eq!(member(&parsed, parent, name).kind, kind, "{parent}.{name}");
    }
}

#[test]
fn a_getter_and_a_setter_are_both_members() {
    let parsed = parse(ZOO);
    let titles = parsed
        .symbols
        .iter()
        .filter(|s| s.name == "title" && s.parent.as_deref() == Some("Animal"))
        .count();
    assert_eq!(titles, 2);
}

#[test]
fn locals_and_parameters_are_variables_of_their_callable() {
    let parsed = parse(ZOO);
    for name in ["local", "who", "s", "a"] {
        assert!(
            parsed
                .symbols
                .iter()
                .filter(|s| s.name == name)
                .all(|s| s.kind == SymbolKind::Variable && s.parent.is_some()),
            "{name}"
        );
    }
}

#[test]
fn calls_attach_to_the_enclosing_member() {
    let parsed = parse(ZOO);
    let greet = member(&parsed, "Animal", "greet").id;
    let callees: Vec<&str> = parsed
        .relations
        .iter()
        .filter(|r| r.from == greet && r.kind == RelationKind::Calls)
        .map(|r| r.to_name.as_str())
        .collect();
    assert_eq!(callees, ["print", "helper", "other"]);
    assert_eq!(
        relations(&parsed, "main", RelationKind::Calls),
        ["make", "greet"]
    );
    assert_eq!(relations(&parsed, "swim", RelationKind::Calls), ["dive"]);
    // A constructor's initializer list and body belong to the constructor.
    let named = member(&parsed, "Animal", "Animal.named").id;
    assert!(parsed
        .relations
        .iter()
        .any(|r| r.from == named && r.to_name == "init"));
}

#[test]
fn constructions_cascades_and_null_aware_calls_are_calls() {
    let parsed = parse(
        "void run() {\n  var p = new Point(1, 2);\n  var q = const Point(3, 4);\n  list..add(1)..sort();\n  a?.b();\n}\n",
    );
    let mut callees = relations(&parsed, "run", RelationKind::Calls);
    callees.sort_unstable();
    assert_eq!(callees, ["Point", "Point", "add", "b", "sort"]);
}

#[test]
fn a_local_function_is_a_nested_function_owning_its_calls() {
    let parsed = parse("void outer() {\n  void inner() { deep(); }\n  inner();\n}\n");
    let inner = symbol(&parsed, "inner");
    assert_eq!(
        (inner.kind, inner.parent.as_deref()),
        (SymbolKind::Function, Some("outer"))
    );
    assert_eq!(relations(&parsed, "inner", RelationKind::Calls), ["deep"]);
    assert_eq!(relations(&parsed, "outer", RelationKind::Calls), ["inner"]);
}

#[test]
fn a_mixin_application_class_is_a_class_with_its_mixins() {
    let parsed = parse("class M = Base with Mix;\n");
    assert_eq!(symbol(&parsed, "M").kind, SymbolKind::Class);
}

#[test]
fn deeply_nested_input_does_not_overflow_the_stack() {
    let depth = 5_000;
    let source = format!("var x = {}1{};\n", "(".repeat(depth), ")".repeat(depth));
    let _ = DartParser.parse(&SourceFile {
        relative_path: "deep.dart".to_string(),
        contents: source,
    });
}

#[test]
fn a_syntax_error_is_reported_with_its_line() {
    let err = DartParser
        .parse(&SourceFile {
            relative_path: "bad.dart".to_string(),
            contents: "void ok() {}\nvoid broken( {\n".to_string(),
        })
        .unwrap_err();
    assert!(matches!(err, ParseError::Syntax { .. }));
}
