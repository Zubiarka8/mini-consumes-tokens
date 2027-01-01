//! A bare name reaches a `def` or `class` of this file only from the scope
//! that holds it or one inside that scope. A class body is a scope only for
//! the code directly in it: its methods, lambdas and comprehensions skip it,
//! while a method's defaults and annotations, decorators and base lists are
//! read in it.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{RelationKind, RelationTarget, SymbolKind};
use mct_lang_python::PythonParser;

/// `(kind, name, line, evidence)` of every relation but imports. The
/// evidence is `file` for a name pinned to this file, `in X` for one pinned
/// to the members of `X`, `builtin`, `none` when only a variable could
/// match, and empty when nothing is proven.
fn uses(source: &str) -> Vec<(RelationKind, String, u32, String)> {
    let parsed = mct_corpus::parse_source(&PythonParser, "app/run.py", "Python", source);
    parsed
        .relations
        .iter()
        .enumerate()
        .filter(|(_, r)| r.kind != RelationKind::Imports)
        .map(|(i, r)| {
            let target = parsed.relation_targets.iter().find(|t| t.relation == i);
            (r.kind, r.to_name.clone(), r.location.line, evidence(target))
        })
        .collect()
}

fn evidence(target: Option<&RelationTarget>) -> String {
    match target {
        Some(t) if t.external => "builtin".to_string(),
        Some(t) if t.kind == Some(SymbolKind::Variable) => "none".to_string(),
        Some(t) => match (&t.qualifier, &t.path) {
            (Some(owner), _) => format!("in {owner}"),
            (None, Some(_)) => "file".to_string(),
            _ => String::new(),
        },
        None => String::new(),
    }
}

fn row(
    kind: RelationKind,
    name: &str,
    line: u32,
    how: &str,
) -> (RelationKind, String, u32, String) {
    (kind, name.to_string(), line, how.to_string())
}

use RelationKind::{Calls, Extends, References};

#[test]
fn a_nested_function_is_reached_only_from_inside_its_function() {
    let found = uses(
        "def outer():
    def helper(): pass
    helper.member
    def inner():
        return helper()
    return helper
def unrelated():
    helper()
    return helper.member
helper.member
",
    );
    assert_eq!(
        found,
        [
            row(References, "helper", 3, "in outer"),
            row(Calls, "helper", 5, "in outer"),
            row(References, "helper", 6, "in outer"),
            row(Calls, "helper", 8, "none"),
        ]
    );
}

#[test]
fn a_nested_class_is_reached_from_its_class_body_and_not_from_a_sibling() {
    let found = uses(
        "class A:
    class Inner: pass
    size = Inner.member
    def run(self, x: Inner, y=Inner.member):
        return Inner.member
class B:
    size = Inner.member
    class Deep(Inner): pass
class C:
    class Inner: pass
    size = Inner.member
",
    );
    assert_eq!(
        found,
        [
            row(References, "Inner", 3, "in A"),
            row(References, "Inner", 4, "in A"),
            row(References, "Inner", 4, "in A"),
            row(Extends, "Inner", 8, "none"),
            row(References, "Inner", 11, "in C"),
        ]
    );
}

#[test]
fn a_class_in_a_function_and_a_later_module_definition_are_reached() {
    let found = uses(
        "def build():
    class Row: pass
    class Rows(Row):
        def add(self): return Row.member
    return late.member
def other(): return Row.member
def late(): pass
",
    );
    assert_eq!(
        found,
        [
            row(Extends, "Row", 3, "file"),
            row(References, "Row", 4, "file"),
            row(References, "late", 5, "file"),
        ]
    );
}

#[test]
fn a_lambda_and_a_comprehension_skip_the_class_body_around_them() {
    let found = uses(
        "class A:
    class Inner: pass
    make = lambda self, x=Inner.member: Inner.member
    rows = [Inner.member for _ in Inner.member]
    both = (Inner.member, [x for y in Inner.member for x in Inner.member])
",
    );
    assert_eq!(
        found,
        [
            row(References, "Inner", 3, "in A"),
            row(References, "Inner", 4, "in A"),
            row(References, "Inner", 5, "in A"),
            row(References, "Inner", 5, "in A"),
        ]
    );
}

#[test]
fn a_nested_definition_hides_a_builtin_only_in_its_scope() {
    let found = uses(
        "def wrap(path):
    def open(p): pass
    return open(path)
def read(path):
    return open(path)
",
    );
    assert_eq!(
        found,
        [
            row(Calls, "open", 3, "in wrap"),
            row(Calls, "open", 5, "builtin"),
        ]
    );
}

#[test]
fn a_method_called_on_an_inaccessible_class_is_not_that_classs() {
    let found = uses(
        "class Outer:
    class Helper:
        def run(): pass
    def use(self, helper: Helper):
        helper.run()
def unrelated():
    Helper.run()
",
    );
    assert_eq!(
        found,
        [
            row(References, "Helper", 4, "in Outer"),
            row(Calls, "run", 5, "in Helper"),
            row(Calls, "run", 7, ""),
        ]
    );
}
