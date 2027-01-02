//! A class or function of this file, or one a `from` import binds, is used
//! wherever its name is read: as the object of an attribute (`Color.RED`,
//! `Shape.make()`), raised, compared, subscripted, tested, as a default
//! value or as the class of a `match` pattern. Each use is a `references`
//! relation with the evidence a call gets. Keyword names, attribute names
//! and names something else binds are no use, and a builtin read this way
//! records nothing.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{ParsedFile, RelationKind, SymbolKind};
use mct_lang_python::PythonParser;

fn parse(source: &str) -> ParsedFile {
    mct_corpus::parse_source(&PythonParser, "app/run.py", "Python", source)
}

/// `(from, name, line)` of every relation of `kind`, in source order.
fn relations(parsed: &ParsedFile, kind: RelationKind) -> Vec<(String, String, u32)> {
    let mut found: Vec<_> = parsed
        .relations
        .iter()
        .filter(|r| r.kind == kind)
        .map(|r| {
            let from = parsed.symbols.iter().find(|s| s.id == r.from).unwrap();
            (from.name.clone(), r.to_name.clone(), r.location.line)
        })
        .collect();
    found.sort_by_key(|(_, _, line)| *line);
    found
}

fn row(from: &str, name: &str, line: u32) -> (String, String, u32) {
    (from.to_string(), name.to_string(), line)
}

const DEFINITIONS: &str = "from app.errors import Failure
class Color: pass
def rank(row): return row
";

/// The references of `body`, which starts on line 4.
fn references(body: &str) -> Vec<(String, String, u32)> {
    relations(
        &parse(&format!("{DEFINITIONS}{body}")),
        RelationKind::References,
    )
}

#[test]
fn a_name_read_in_any_expression_is_referenced() {
    let found = references(
        "def run(x, key=rank):
    y = Color.RED
    Color.make(x)
    if x is Color or not rank:
        raise Failure
    z = rank if x else Color
    for c in Color:
        yield rank
    w = [Color[c] for c in x]
    return f'{Color}'
",
    );
    assert_eq!(
        found,
        [
            row("run", "rank", 4),
            row("run", "Color", 5),
            row("run", "Color", 6),
            row("run", "Color", 7),
            row("run", "rank", 7),
            row("run", "Failure", 8),
            row("run", "rank", 9),
            row("run", "Color", 9),
            row("run", "Color", 10),
            row("run", "rank", 11),
            row("run", "Color", 12),
            row("run", "Color", 13),
        ]
    );
}

#[test]
fn a_use_an_enclosing_construct_records_is_not_recorded_twice() {
    let found = references("def run(x: Color):\n    x(rank, [Color], k=rank)\n    return Color\n");
    assert_eq!(
        found,
        [
            row("run", "Color", 4),
            row("run", "rank", 5),
            row("run", "Color", 5),
            row("run", "rank", 5),
            row("run", "Color", 6),
        ]
    );
}

#[test]
fn a_keyword_an_attribute_name_a_local_and_a_builtin_are_no_use() {
    let found = references(
        "def run(x, other):
    x(rank=1)
    x.Color
    rank(x)
    other.make
    str.join
    x is int
",
    );
    assert_eq!(found, []);
}

#[test]
fn a_match_pattern_uses_its_class_and_binds_only_its_captures() {
    let parsed = parse(&format!(
        "{DEFINITIONS}def run(x):
    match x:
        case Color(rank=r):
            pass
        case Color.RED | [first, *rest]:
            pass
        case {{'k': v, **kw}}:
            pass
        case Failure() as failed:
            pass
        case _:
            pass
    return Color
"
    ));
    assert_eq!(
        relations(&parsed, RelationKind::References),
        [
            row("run", "Color", 6),
            row("run", "Color", 8),
            row("run", "Failure", 12),
            row("run", "Color", 16),
        ]
    );
    assert_eq!(
        locals(&parsed, "run"),
        ["x", "r", "first", "rest", "v", "kw", "failed"]
    );
}

fn locals(parsed: &ParsedFile, function: &str) -> Vec<String> {
    parsed
        .symbols
        .iter()
        .filter(|s| s.kind == SymbolKind::Variable && s.parent.as_deref() == Some(function))
        .map(|s| s.name.clone())
        .collect()
}

#[test]
fn a_starred_and_a_tuple_alias_target_are_locals() {
    let parsed = parse(
        "def run(x):
    head, *tail = x
    with x() as (left, [right, *more]):
        pass
",
    );
    assert_eq!(
        locals(&parsed, "run"),
        ["x", "head", "tail", "left", "right", "more"]
    );
}

#[test]
fn a_generic_base_is_extended_and_its_arguments_and_metaclass_are_used() {
    let parsed = parse(
        "class Meta(type): pass
class Row: pass
class Base: pass
class Repo(Base[Row], pkg.Store[int], metaclass=Meta): pass
class Made(build(Row)): pass
",
    );
    assert_eq!(
        relations(&parsed, RelationKind::Extends),
        [
            row("Meta", "type", 1),
            row("Repo", "Base", 4),
            row("Repo", "Store", 4),
            row("Made", "build", 5),
        ]
    );
    let references = relations(&parsed, RelationKind::References);
    for expected in [
        row("Repo", "Row", 4),
        row("Repo", "Meta", 4),
        row("Made", "Row", 5),
    ] {
        assert!(references.contains(&expected), "{references:?}");
    }
}

#[test]
fn a_property_setters_parameter_belongs_to_the_property() {
    let parsed = parse(
        "class Account:
    @property
    def balance(self): return self._b
    @balance.setter
    def balance(self, value: int):
        checked = value
        self._b = checked
",
    );
    assert_eq!(locals(&parsed, "balance"), ["value", "checked"]);
}

#[test]
fn a_name_only_a_global_statement_binds_is_a_module_variable_once() {
    let parsed = parse(
        "def start():
    global engine, mode, unset
    engine = 1
    mode = 2
def stop():
    global engine
    engine = None
mode = 0
",
    );
    let module: Vec<(&str, SymbolKind, u32)> = parsed
        .symbols
        .iter()
        .filter(|s| s.parent.is_none() && s.kind == SymbolKind::Variable)
        .map(|s| (s.name.as_str(), s.kind, s.location.line))
        .collect();
    assert_eq!(
        module,
        [
            ("mode", SymbolKind::Variable, 8),
            ("engine", SymbolKind::Variable, 3),
        ]
    );
    assert_eq!(locals(&parsed, "start"), Vec::<String>::new());
}

#[test]
fn a_type_alias_uses_the_types_it_names() {
    let parsed = parse("class Row: pass\ntype Rows = list[Row]\n");
    assert!(relations(&parsed, RelationKind::References).contains(&row("Rows", "Row", 2)));
}

#[test]
fn the_object_of_a_dotted_base_decorator_or_return_type_is_used() {
    let parsed = parse(
        "from app.db import models, router
class Row(models.Model): pass
class Rows(models.Store[int]): pass
@router.get('/')
def index() -> models.Page: pass
",
    );
    let references = relations(&parsed, RelationKind::References);
    for expected in [
        row("Row", "models", 2),
        row("Rows", "models", 3),
        row("index", "router", 4),
        row("index", "models", 5),
    ] {
        let times = references.iter().filter(|r| **r == expected).count();
        assert_eq!(times, 1, "{expected:?} in {references:?}");
    }
}

/// `(name, line, top_level, external, path)` of every call.
fn calls(parsed: &ParsedFile) -> Vec<(&str, u32, bool, bool, bool)> {
    parsed
        .relations
        .iter()
        .enumerate()
        .filter(|(_, r)| r.kind == RelationKind::Calls)
        .map(|(i, r)| {
            let target = parsed.relation_targets.iter().find(|t| t.relation == i);
            (
                r.to_name.as_str(),
                r.location.line,
                target.is_some_and(|t| t.top_level),
                target.is_some_and(|t| t.external),
                target.is_some_and(|t| t.path.is_some()),
            )
        })
        .collect()
}

#[test]
fn a_bare_name_reaches_a_method_only_from_the_class_body() {
    let parsed = parse(
        "from app.io import read
class Store:
    def open(self, path):
        return open(path)
    def read(self):
        return read(self)
    def field(): pass
    size = field()
def run():
    len(field())
",
    );
    assert_eq!(
        calls(&parsed),
        [
            ("open", 4, true, true, false),
            ("read", 6, true, false, false),
            ("field", 8, false, false, true),
            ("len", 10, true, true, false),
            ("field", 10, true, false, true),
        ]
    );
    let read = parsed
        .relations
        .iter()
        .position(|r| r.to_name == "read" && r.location.line == 6);
    let target = parsed
        .relation_targets
        .iter()
        .find(|t| Some(t.relation) == read);
    assert_eq!(target.unwrap().module.as_deref(), Some("io"));
}

#[test]
fn a_nested_class_is_used_by_the_class_body_around_it() {
    let parsed = parse(
        "class Copy:
    class Status: pass
    status = field(default=Status.FREE)
",
    );
    assert_eq!(
        relations(&parsed, RelationKind::References),
        [row("Copy", "Status", 3)]
    );
}

#[test]
fn a_method_hides_a_module_function_only_in_a_class_body() {
    let parsed = parse(
        "__all__ = ['mean']
def mean(rows): pass
class Normal:
    def mean(self): pass
    def get(self): pass
    centre = property(get)
def run(rows):
    map(mean, rows)
",
    );
    assert_eq!(
        relations(&parsed, RelationKind::References),
        [
            row("run", "mean", 1),
            row("Normal", "get", 6),
            row("run", "mean", 8),
        ]
    );
}

#[test]
fn a_very_deep_base_expression_does_not_overflow_the_stack() {
    let source = format!("class A(b{}): pass\n", "[0]".repeat(20_000));
    parse(&source);
}
