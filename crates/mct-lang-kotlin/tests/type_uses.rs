//! Types, objects and constants used only through their name (`Factory.make()`,
//! `Color.RED`, `use(Idle)`), infix calls, calls the grammar hides and calls of
//! the enclosing class's own methods.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{ParsedFile, RelationKind, RelationTarget};
use mct_lang_kotlin::KotlinParser;

fn parse(source: &str) -> ParsedFile {
    mct_corpus::parse_source(&KotlinParser, "src/uses.kt", "Kotlin", source)
}

/// `(to_name, qualifier)` of every relation of `kind`.
fn relations(file: &ParsedFile, kind: RelationKind) -> Vec<(&str, Option<&str>)> {
    file.relations
        .iter()
        .enumerate()
        .filter(|(_, r)| r.kind == kind)
        .map(|(i, r)| {
            let target = target(file, i);
            (
                r.to_name.as_str(),
                target.and_then(|t| t.qualifier.as_deref()),
            )
        })
        .collect()
}

fn target(file: &ParsedFile, relation: usize) -> Option<&RelationTarget> {
    file.relation_targets
        .iter()
        .find(|t| t.relation == relation)
}

#[test]
fn a_qualifier_is_a_use_of_the_type() {
    let file = parse(
        "fun f(r: Any) {\n  Factory.make()\n  hint(Color.RED)\n  if (r is Outcome.Ok) hint(Outcome.Failed)\n}\n",
    );
    assert_eq!(
        relations(&file, RelationKind::References),
        [
            ("Factory", None),
            ("Color", None),
            ("RED", Some("Color")),
            ("Outcome", None),
            ("Ok", Some("Outcome")),
            ("Outcome", None),
            ("Failed", Some("Outcome")),
        ]
    );
}

#[test]
fn an_object_or_constant_as_a_value_is_a_use() {
    let file = parse(
        "fun f(Shadow: Int): Any {\n  g(Idle, LIMIT, Name = 1)\n  g(Shadow)\n  return Idle\n}\n",
    );
    assert_eq!(
        relations(&file, RelationKind::References),
        [("Idle", None), ("LIMIT", None), ("Idle", None)]
    );
}

#[test]
fn an_infix_call_reaches_a_member_only() {
    let file = parse("fun f(a: P, b: P) = a dist b\n");
    assert_eq!(relations(&file, RelationKind::Calls), [("dist", None)]);
    let call = file
        .relations
        .iter()
        .position(|r| r.to_name == "dist")
        .unwrap();
    assert!(target(&file, call).unwrap().member);
}

#[test]
fn an_object_expression_uses_its_supertypes() {
    let file = parse("fun f(): Any = object : Base(1), a.Shape<Row> { fun g() {} }\n");
    assert_eq!(relations(&file, RelationKind::Calls), [("Base", None)]);
    assert_eq!(
        relations(&file, RelationKind::References),
        [("Base", None), ("Shape", None)]
    );
}

#[test]
fn a_class_header_implements_and_calls() {
    let file = parse("class A(s: Shape) : Base(size(Unit1)), Shape by wrap(s), Row by s\n");
    assert_eq!(
        relations(&file, RelationKind::Implements),
        [("Shape", None), ("Row", None)]
    );
    assert_eq!(
        relations(&file, RelationKind::Calls),
        [("Base", None), ("size", None), ("wrap", None)]
    );
    assert!(relations(&file, RelationKind::References).contains(&("Unit1", None)));
}

#[test]
fn a_delegating_class_keeps_its_members() {
    let file = parse(
        "class A(s: S) : Base(), Row by s {\n  val x = 1\n  override fun f() { g() }\n  class B : Row by Impl.of(1) {\n    fun h() {}\n  }\n}\nval o = object : Row by s { override fun k() {} }\nclass C : Row by s { fun one() {} }\nval z by lazy { 1 }\n",
    );
    let parent = |name: &str| {
        let symbol = file.symbols.iter().find(|s| s.name == name);
        symbol.unwrap_or_else(|| panic!("{name}")).parent.clone()
    };
    for (member, class) in [("x", "A"), ("f", "A"), ("B", "A"), ("h", "B"), ("one", "C")] {
        assert_eq!(parent(member).as_deref(), Some(class), "{member}");
    }
    assert_eq!(parent("k"), None);
    assert_eq!(relations(&file, RelationKind::Implements).len(), 3);
    assert!(relations(&file, RelationKind::Calls).contains(&("g", None)));
}

#[test]
fn a_call_after_a_prefix_operator() {
    let file = parse(
        "fun f(k: K) {\n  if (!a(1)) return\n  -b { 1 }\n  !!k.c(1)\n  !Obj.d(1).e()\n  k!!.g()\n}\n",
    );
    assert_eq!(
        relations(&file, RelationKind::Calls),
        [
            ("a", None),
            ("b", None),
            ("c", Some("K")),
            ("e", None),
            ("d", Some("Obj")),
            ("g", None),
        ]
    );
    assert_eq!(
        relations(&file, RelationKind::References),
        [("K", None), ("Obj", None)]
    );
}

#[test]
fn a_generic_call_with_one_argument() {
    let file = parse(
        "fun f(k: K, n: Int) {\n  a<Row>(1)\n  b<Row> { 1 }\n  n + c<Row>(1)\n  !k.d<Row>(1)\n  e<Row>(1).g() ?: 2\n  Box<Row>(1)\n  val b = Box<Row>(1)\n  b.open()\n  n < LIMIT\n  (n < 1) == (n > (2))\n}\n",
    );
    let names: Vec<_> = relations(&file, RelationKind::Calls);
    assert_eq!(
        names,
        [
            ("a", None),
            ("b", None),
            ("c", None),
            ("d", Some("K")),
            ("g", None),
            ("e", None),
            ("Box", None),
            ("Box", None),
            ("open", Some("Box")),
        ]
    );
    let uses = relations(&file, RelationKind::References);
    assert_eq!(uses.iter().filter(|(n, _)| *n == "Row").count(), 7);
    assert_eq!(uses.iter().filter(|(n, _)| *n == "Box").count(), 0);
    assert_eq!(uses.iter().filter(|(n, _)| *n == "LIMIT").count(), 1);
}

#[test]
fn a_member_extension_has_another_receiver() {
    let file = parse(
        "class A {\n  fun name() = 1\n  fun File.a() = name()\n  fun File.b() = this.name()\n  val File.c: Int get() = name()\n  fun d() = name()\n}\n",
    );
    let own: Vec<bool> = relations(&file, RelationKind::Calls)
        .iter()
        .map(|(_, qualifier)| qualifier.is_some())
        .collect();
    assert_eq!(own, [false, false, false, true]);
}

#[test]
fn a_bare_call_with_other_arguments_is_another_function() {
    let file = parse(
        "class A {\n  fun one(x: Int, y: Int = 1) {}\n  fun many(vararg x: Int) {}\n  fun run() {\n    one()\n    one(1)\n    one(1) { 2 }\n    one(1, 2, 3)\n    many()\n    many(1, 2)\n  }\n}\n",
    );
    let own: Vec<bool> = relations(&file, RelationKind::Calls)
        .iter()
        .map(|(_, qualifier)| qualifier.is_some())
        .collect();
    assert_eq!(own, [false, true, true, false, true, true]);
}

#[test]
fn a_bare_call_reaches_the_enclosing_class() {
    let file = parse(
        "class A {\n  fun close() {}\n  fun run() {\n    close()\n    also { close() }\n    object : X { override fun go() { close() } }\n  }\n  fun shadow() {\n    fun close() {}\n    close()\n  }\n}\n",
    );
    let calls = relations(&file, RelationKind::Calls);
    assert_eq!(
        calls,
        [
            ("close", Some("A")),
            ("also", None),
            // A lambda's or an object's `this` may declare its own.
            ("close", None),
            ("close", None),
            ("close", None),
        ]
    );
    let first = file.relations.iter().position(|r| r.to_name == "close");
    assert_eq!(
        target(&file, first.unwrap()).unwrap().path.as_deref(),
        Some("src/uses.kt")
    );
}
