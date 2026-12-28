//! Calls and references by every spelling Dart has for a name, and what the
//! file proves about their target.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{LanguageParser, ParsedFile, RelationKind, RelationTarget, SourceFile};
use mct_lang_dart::DartParser;

fn parse(source: &str) -> ParsedFile {
    DartParser
        .parse(&SourceFile {
            relative_path: "lib/a.dart".to_string(),
            contents: source.to_string(),
        })
        .unwrap()
}

/// The names `from` relates to, in source order, each `Type.name` when the
/// relation is qualified.
fn names(parsed: &ParsedFile, from: &str, kind: RelationKind) -> Vec<String> {
    parsed
        .relations
        .iter()
        .enumerate()
        .filter(|(_, r)| r.kind == kind)
        .filter(|(_, r)| {
            parsed
                .symbols
                .iter()
                .any(|s| s.id == r.from && s.name == from)
        })
        .map(|(at, r)| match target(parsed, at).qualifier {
            Some(owner) => format!("{owner}.{}", r.to_name),
            None => r.to_name.clone(),
        })
        .collect()
}

fn target(parsed: &ParsedFile, relation: usize) -> RelationTarget {
    let mut found = parsed
        .relation_targets
        .iter()
        .filter(|t| t.relation == relation);
    let target = found.next().cloned().unwrap_or_default();
    assert!(
        found.next().is_none(),
        "two targets for relation {relation}"
    );
    target
}

fn target_of(parsed: &ParsedFile, name: &str) -> RelationTarget {
    let at = parsed.relations.iter().position(|r| r.to_name == name);
    target(
        parsed,
        at.unwrap_or_else(|| panic!("no relation to {name}")),
    )
}

fn calls(body: &str) -> Vec<String> {
    names(
        &parse(&format!("void main() {{ {body} }}")),
        "main",
        RelationKind::Calls,
    )
}

fn references(source: &str, from: &str) -> Vec<String> {
    names(&parse(source), from, RelationKind::References)
}

#[test]
fn calls_with_type_arguments_are_calls() {
    for (body, expected) in [
        ("gen<int>();", "gen"),
        ("gen<List<int>>();", "gen"),
        ("P<int>();", "P"),
        ("P<int>.named();", "P.named"),
        ("obj.gen<String>();", "gen"),
        ("obj?.gen<String>();", "gen"),
        ("obj..gen<int>();", "gen"),
        ("P.make<int>();", "P.make"),
        ("new P<int>();", "P"),
        ("const P<int>.named();", "P.named"),
    ] {
        assert_eq!(calls(body), [expected], "{body}");
    }
}

#[test]
fn a_constructor_or_static_call_keeps_its_type() {
    for (body, expected) in [
        ("P.named();", "P.named"),
        ("const P.named();", "P.named"),
        ("new P.named();", "P.named"),
        ("P.new();", "P"),
        ("new u.P.named();", "P.named"),
    ] {
        assert_eq!(calls(body), [expected], "{body}");
    }
    // A value may be spelled like these: nothing is claimed.
    for body in ["p.named();", "TABLE.named();", "var P = 1; P.named();"] {
        assert_eq!(calls(body), ["named"], "{body}");
    }
}

#[test]
fn constructors_that_delegate_call_the_other_one() {
    let source =
        "class A { A.x() : this.y(); A.y(); factory A.z() = B<int>.other; factory A.w() = B; }\n\
                  enum E { a.of(1), b(2); const E.of(int i); }";
    let parsed = parse(source);
    assert_eq!(names(&parsed, "x", RelationKind::Calls), ["A.y"]);
    assert_eq!(names(&parsed, "z", RelationKind::Calls), ["B.other"]);
    assert_eq!(names(&parsed, "w", RelationKind::Calls), ["B"]);
    assert_eq!(names(&parsed, "E", RelationKind::Calls), ["E.of"]);
}

#[test]
fn initializers_of_top_level_variables_are_their_own_relations() {
    let parsed = parse("final Theme theme = build<int>(dark);\n");
    assert_eq!(names(&parsed, "theme", RelationKind::Calls), ["build"]);
    assert_eq!(
        names(&parsed, "theme", RelationKind::References),
        ["Theme", "dark"]
    );
}

#[test]
fn a_written_type_is_a_reference_wherever_it_is() {
    let source = "\
class C<T extends Bound> extends Base<Arg> { final Field<T> f; }
Ret<Inner> run<R>(Par p, {R? r, Opt o = kOpt}) {
  Local l = p as Cast; if (l is! Test) {} try {} on Err catch (e) {}
  final x = <Lit>[]; switch (l) { case Obj(:var a): }
}
typedef F<A> = Out Function(In i, A a);
extension X on Y<Z> {}
extension type W(Rep r) {}
";
    assert_eq!(references(source, "C"), ["Bound", "Arg", "Field"]);
    assert_eq!(
        references(source, "run"),
        ["Ret", "Inner", "Par", "Opt", "kOpt", "Local", "Cast", "Test", "Err", "Lit", "Obj"]
    );
    assert_eq!(references(source, "F"), ["Out", "In"]);
    assert_eq!(references(source, "X"), ["Z"]);
    assert_eq!(references(source, "W"), ["Rep"]);
}

#[test]
fn tear_offs_and_constants_are_references_but_locals_are_not() {
    let source = "\
void main(int param) {
  final (a, b) = pair; var local = 1;
  list(target, cb: named, param, local, a, b);
  final f = P.make; final g = C.k; final h = P.new; x = target;
  for (final e in items) { list(e); }
  try {} catch (err, st) { list(err, st); }
  xs.map((q) => q); void inner() {} list(inner);
  switch (o) { case Color.red: case kMax: }
  lbl: for (;;) { break lbl; }
  '$shown ${other}'; obj.field;
}";
    assert_eq!(
        references(source, "main"),
        [
            "pair",
            "target",
            "named",
            "P.make",
            "P",
            "C.k",
            "C",
            "P",
            "x",
            "target",
            "items",
            "xs",
            "o",
            "Color.red",
            "Color",
            "kMax",
            "shown",
            "other",
            "obj"
        ]
    );
}

#[test]
fn a_member_of_the_enclosing_type_is_qualified_by_it() {
    let source = "class A { void on() {} void go() { use(on); this.on(); on(); refresh(); A.s(); } static void s() {} A.on2(); }\n";
    let parsed = parse(source);
    assert_eq!(
        names(&parsed, "go", RelationKind::References),
        ["A.on", "A"]
    );
    // `use` and `refresh` may be inherited: nothing is claimed.
    assert_eq!(
        names(&parsed, "go", RelationKind::Calls),
        ["use", "A.on", "A.on", "refresh", "A.s"]
    );
    assert_eq!(target_of(&parsed, "refresh"), RelationTarget::default());
}

#[test]
fn a_named_constructor_is_not_reached_by_its_bare_name() {
    let parsed = parse("class A { A.build(); void go() { build(); } }\nvoid build() {}\n");
    let target = target_of(&parsed, "build");
    assert_eq!((target.qualifier, target.top_level), (None, true));
    assert_eq!(target.path.as_deref(), Some("lib/a.dart"));
}

#[test]
fn imports_say_which_names_are_the_sdks() {
    let source = "\
import 'dart:math' as math; import 'dart:math' show max; import 'dart:ui' as ui;
import 'dart:io' as mixed; import 'x.dart' as mixed; import 'y.dart' show min;
class B extends ui.Paint {}
void main() { math.pow(1, 2); max(1, 2); ui.lerp(); mixed.open(); min(1, 2); }
";
    let parsed = parse(source);
    for (name, external) in [
        ("pow", true),
        ("max", true),
        ("lerp", false),
        ("open", false),
        ("min", false),
    ] {
        let target = target_of(&parsed, name);
        assert_eq!(
            (target.external, target.top_level),
            (external, true),
            "{name}"
        );
    }
    assert_eq!(names(&parsed, "B", RelationKind::Extends), ["Paint"]);

    // The prefix itself names no symbol.
    let read = "import 'dart:ui' as ui;\nvoid main() { use(ui.window); }\n";
    assert_eq!(references(read, "main"), ["window"]);

    // Another file of the library may declare the name.
    let parted = parse("import 'dart:math' show max; part 'b.dart';\nvoid main() { max(1, 2); }\n");
    assert!(!target_of(&parted, "max").external);
    // So may this one.
    let own =
        parse("import 'dart:math' show max;\nint max(int a) => a;\nvoid main() { max(1); }\n");
    assert!(!target_of(&own, "max").external);
}

#[test]
fn annotations_reference_their_constant_or_class() {
    let source = "@Json(name: kName) @u.meta class A { @override @Json.key() void f() {} }\n";
    let mut found = references(source, "f");
    found.sort();
    assert_eq!(found, ["Json", "Json.key"]);
}

#[test]
fn a_name_bound_in_another_block_claims_nothing() {
    let parsed = parse("void main() { test(1); { final test = 2; } }\nvoid test(int a) {}\n");
    assert_eq!(target_of(&parsed, "test"), RelationTarget::default());
}

#[test]
fn an_unnamed_extension_keeps_its_parameters_and_members_apart() {
    let parsed = parse("extension<T> on List<T> { void go(int p) { use(p); helper(); } }\n");
    let found: Vec<&str> = parsed
        .relations
        .iter()
        .filter(|r| r.kind == RelationKind::References)
        .map(|r| r.to_name.as_str())
        .collect();
    assert_eq!(found, ["List"]);
    assert!(!target_of(&parsed, "helper").top_level);
}

#[test]
fn a_typedef_of_the_file_is_the_type_it_names() {
    let head = "typedef Near = Box<int>;\ntypedef Far = Near;\ntypedef Fn = void Function();\ntypedef A = B;\ntypedef B = A;\n";
    for (body, expected) in [
        ("Near.of();", "Box.of"),
        ("Far.of();", "Box.of"),
        ("const Near.of();", "Box.of"),
        ("Fn.of();", "of"),
        ("A.of();", "of"),
    ] {
        let parsed = parse(&format!("{head}void main() {{ {body} }}\n"));
        assert_eq!(
            names(&parsed, "main", RelationKind::Calls),
            [expected],
            "{body}"
        );
    }
}

#[test]
fn a_type_behind_an_import_prefix_is_not_the_one_of_the_file() {
    let head = "import 'box.dart' as bx;\nclass Box {}\nclass Arg {}\n";
    for body in [
        "bx.Box<Arg>.of();",
        "bx.Box.of();",
        "const bx.Box<Arg>.of();",
        "new bx.Box<Arg>.of();",
    ] {
        let parsed = parse(&format!("{head}void main() {{ {body} }}\n"));
        assert_eq!(names(&parsed, "main", RelationKind::Calls), ["Box.of"]);
        let target = target_of(&parsed, "of");
        assert_eq!(target.path, None, "{body}");
        let references = names(&parsed, "main", RelationKind::References);
        assert!(references.contains(&"Box".to_string()), "{body}");
        assert_eq!(
            references.contains(&"Arg".to_string()),
            body.contains("Arg"),
            "{body}"
        );
    }
}
