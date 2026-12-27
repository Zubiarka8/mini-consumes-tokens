// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content (see crates/mct-lang-cpp/src/ for that policy).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{RelationKind, SymbolKind};
use mct_lang_cpp::CppParser;

fn parse(relative_path: &str, src: &str) -> mct_core::ParsedFile {
    mct_corpus::parse_source(&CppParser, relative_path, "C++", src)
}

#[test]
fn extracts_function_and_call() {
    let parsed = parse(
        "calc.cpp",
        "int helper(int a, int b) {\n    return a + b;\n}\n\nint add(int a, int b) {\n    return helper(a, b);\n}\n",
    );
    let add = parsed.symbols.iter().find(|s| s.name == "add").unwrap();
    assert_eq!(add.kind, SymbolKind::Function);
    assert_eq!(add.parent, None);

    let calls: Vec<_> = parsed
        .relations
        .iter()
        .filter(|r| r.kind == RelationKind::Calls)
        .map(|r| r.to_name.as_str())
        .collect();
    assert!(calls.contains(&"helper"));
}

#[test]
fn header_declaration_and_source_definition_share_name_and_parent() {
    let header = parse(
        "Invoice.h",
        "class Invoice {\npublic:\n    double addItem(double price);\n};\n",
    );
    let decl = header.symbols.iter().find(|s| s.name == "addItem").unwrap();
    assert_eq!(decl.kind, SymbolKind::Method);
    assert_eq!(decl.parent.as_deref(), Some("Invoice"));

    let source = parse(
        "Invoice.cpp",
        "double Invoice::addItem(double price) {\n    return price;\n}\n",
    );
    let def = source.symbols.iter().find(|s| s.name == "addItem").unwrap();
    assert_eq!(def.kind, SymbolKind::Method);
    // Same name + same parent as the header declaration above — the two
    // rows a real multi-file index would produce correlate as the same
    // logical member, without needing to touch `mct-core`/`mct-index` to
    // add a cross-file symbol-identity concept. See lib.rs's module doc.
    assert_eq!(def.parent.as_deref(), Some("Invoice"));
}

#[test]
fn template_function_is_indexed_without_resolving_instantiations() {
    let parsed = parse(
        "util.h",
        "template <typename T>\nT maxValue(T a, T b) {\n    return a > b ? a : b;\n}\n",
    );
    // AST-only scope: the generic signature is indexed as a normal
    // Function symbol; no attempt is made to resolve `maxValue<int>` vs
    // `maxValue<double>` as distinct instantiations.
    let max_value = parsed
        .symbols
        .iter()
        .find(|s| s.name == "maxValue")
        .unwrap();
    assert_eq!(max_value.kind, SymbolKind::Function);
}

#[test]
fn operator_overload_is_a_normal_method_not_a_special_case() {
    let parsed = parse(
        "complex.h",
        "class Complex {\npublic:\n    Complex operator+(const Complex& other) const {\n        return Complex();\n    }\n};\n",
    );
    let op = parsed
        .symbols
        .iter()
        .find(|s| s.name == "operator+")
        .unwrap();
    assert_eq!(op.kind, SymbolKind::Method);
    assert_eq!(op.parent.as_deref(), Some("Complex"));
}

#[test]
fn extracts_inheritance_and_distinguishes_local_from_system_includes() {
    let parsed = parse(
        "shapes.h",
        "#include \"Shape.h\"\n#include <vector>\n\nclass Circle : public Shape {\npublic:\n    double area() { return 0.0; }\n};\n",
    );
    let extends: Vec<_> = parsed
        .relations
        .iter()
        .filter(|r| r.kind == RelationKind::Extends)
        .map(|r| r.to_name.as_str())
        .collect();
    assert!(extends.contains(&"Shape"));

    let imports: Vec<_> = parsed
        .relations
        .iter()
        .filter(|r| r.kind == RelationKind::Imports)
        .map(|r| r.to_name.as_str())
        .collect();
    // Local include keeps its repo-relative name; system include loses the
    // angle brackets but is never expected to resolve to a file in this
    // repo's index (see `Walker::visit`'s `preproc_include` arm).
    assert!(imports.contains(&"Shape.h"));
    assert!(imports.contains(&"vector"));
}

#[test]
fn syntax_error_is_reported_not_panicked() {
    mct_corpus::assert_syntax_error_reported(
        &CppParser,
        "broken.cpp",
        "class Broken {\n  void go( {\n",
    );
}

/// `(to_name, line)` of every `calls` relation in `parsed`, in source order.
fn calls(parsed: &mct_core::ParsedFile) -> Vec<(&str, u32)> {
    parsed
        .relations
        .iter()
        .filter(|r| r.kind == RelationKind::Calls)
        .map(|r| (r.to_name.as_str(), r.location.line))
        .collect()
}

#[test]
fn a_new_expression_calls_the_constructed_type() {
    // `new T(...)` runs a constructor of `T` exactly as `T(...)` does
    // ([expr.new]), so both give `calls T`; the template and namespace
    // qualifiers are not part of the name. A built-in type has no
    // constructor to call.
    let parsed = parse(
        "src/make.cpp",
        "namespace shop { class Cart {}; }\ntemplate <class T> class Box {};\nclass Widget {};\nvoid make() {\n  Widget a = Widget();\n  Widget* b = new Widget(1);\n  Widget* c = new Widget;\n  auto* d = new shop::Cart{};\n  auto* e = new Box<int>(make_size());\n  int* f = new int[4];\n}\n",
    );
    assert_eq!(
        calls(&parsed),
        [
            ("Widget", 5),
            ("Widget", 6),
            ("Widget", 7),
            ("Cart", 8),
            ("Box", 9),
            ("make_size", 9),
        ]
    );
}

#[test]
fn a_new_expression_of_a_std_type_is_external() {
    let parsed = parse(
        "src/make.cpp",
        "void make() { auto* s = new std::string(\"x\"); }\n",
    );
    let index = parsed
        .relations
        .iter()
        .position(|r| r.kind == RelationKind::Calls && r.to_name == "string")
        .unwrap();
    assert!(parsed
        .relation_targets
        .iter()
        .any(|t| t.relation == index && t.external));
}

#[test]
fn a_header_with_annotation_macros_is_indexed() {
    let parsed = mct_core::LanguageParser::parse(
        &CppParser,
        &mct_core::SourceFile {
            relative_path: "a.h".into(),
            contents: "NORETURN void die_now(int code UNUSED);\n".into(),
        },
    );

    assert!(parsed.unwrap().symbols.iter().any(|s| s.name == "die_now"));
}

#[test]
fn names_spelled_like_annotations_keep_their_symbols_and_references() {
    let parsed = parse(
        "a.h",
        "NORETURN void die(void);\nint IS_UNUSED(void);\nint run(int x UNUSED) { return IS_UNUSED(); }\n",
    );

    for name in ["die", "IS_UNUSED", "run"] {
        assert!(parsed.symbols.iter().any(|s| s.name == name), "{name}");
    }
    assert!(parsed.relations.iter().any(|r| r.to_name == "IS_UNUSED"));
}

#[test]
fn a_type_spelled_like_an_annotation_survives_recovery() {
    let parsed = parse(
        "a.h",
        "typedef int IS_UNUSED;\nNORETURN void die(void);\nIS_UNUSED counter;\n\
         IS_UNUSED get(const IS_UNUSED);\nMAYBE_UNUSED static int spare;\n\
         int run(void) { IS_UNUSED local = get(counter); return local; }\n",
    );

    for name in ["IS_UNUSED", "die", "counter", "spare", "run"] {
        assert!(parsed.symbols.iter().any(|s| s.name == name), "{name}");
    }
    assert!(parsed.relations.iter().any(|r| r.to_name == "get"));
}

#[test]
fn a_type_or_variable_spelled_like_an_annotation_keeps_its_uses() {
    // The last line cannot parse unmasked, so each case goes through recovery.
    for (case, name) in [
        ("NORETURN counter;", "counter"),
        ("typedef int NORETURN;\nNORETURN counter;", "counter"),
        ("static NORETURN counter;", "counter"),
        ("NORETURN __attribute__((used)) counter;", "counter"),
        ("NORETURN get(int);", "get"),
        ("int x; // about\nNORETURN counter;", "counter"),
        ("#define X int\nNORETURN counter;", "counter"),
        ("IS_UNUSED count_t;", "count_t"),
        ("IS_UNUSED static counter;", "counter"),
        ("Foo MAYBE_UNUSED;", "MAYBE_UNUSED"),
        ("static Foo MAYBE_UNUSED = 3;", "MAYBE_UNUSED"),
        ("struct foo MAYBE_UNUSED;", "MAYBE_UNUSED"),
        ("int f(Foo UNUSED) { return take(UNUSED); }", "UNUSED"),
        ("int f(int a, struct foo UNUSED) { return a; }", "UNUSED"),
    ] {
        let parsed = parse("a.h", &format!("{case}\nNORETURN void die(void);\n"));
        for name in [name, "die"] {
            assert!(parsed.symbols.iter().any(|s| s.name == name), "{case}");
        }
    }
}

#[test]
fn a_file_is_reported_when_an_annotation_name_may_be_a_type() {
    for case in [
        "__cdecl counter;",
        "__stdcall counter;",
        "EXPORT NORETURN get(int);",
    ] {
        let file = mct_core::SourceFile {
            relative_path: "a.h".into(),
            contents: format!("{case}\nNORETURN void die(void);\n"),
        };
        assert!(
            mct_core::LanguageParser::parse(&CppParser, &file).is_err(),
            "{case}"
        );
    }
}

#[test]
fn annotations_next_to_a_type_are_still_recovered() {
    for (case, name) in [
        ("void NORETURN die(void);", "die"),
        ("char *NORETURN die(void);", "die"),
        ("NORETURN Foo *die(void);", "die"),
        ("NORETURN const char *die(void);", "die"),
        (
            "NORETURN __attribute__((cold)) static void die(void);",
            "die",
        ),
        (
            "MAYBE_UNUSED static Foo *spare(void) { return 0; }",
            "spare",
        ),
        ("int a MAYBE_UNUSED = 1, spare MAYBE_UNUSED = 2;", "spare"),
        (
            "int f(char *const p UNUSED, int (*cb UNUSED)(int), Foo q UNUSED);",
            "f",
        ),
    ] {
        let parsed = parse("a.h", &format!("{case}\n"));
        assert!(parsed.symbols.iter().any(|s| s.name == name), "{case}");
    }
}

#[test]
fn an_else_after_a_loop_macro_keeps_its_calls() {
    let parsed = parse("a.h",
        "void run(int a)\n{\n\tif (a)\n\t\tfor_each_x(a, \")\")\n\t\t\tif (a)\n\t\t\t\tfirst(a);\n\t\t\telse\n\t\t\t\tsecond(a);\n\telse if (a) {\n\t\tthird(a);\n\t} else\n\t\tfourth(a);\n}\n",
    );

    for callee in ["for_each_x", "first", "second", "third", "fourth"] {
        assert!(
            parsed
                .relations
                .iter()
                .any(|r| r.to_name == callee && r.kind == mct_core::RelationKind::Calls),
            "{callee}"
        );
    }
    for stray in ["else", "if", "fourth"] {
        assert!(parsed.symbols.iter().all(|s| s.name != stray), "{stray}");
    }
}

#[test]
fn a_function_named_like_a_loop_macro_keeps_its_body() {
    let parsed = parse(
        "a.h",
        "namespace n {\n  void\n  for_each(int f) {\n    call_it(f);\n  }\n}\nNORETURN void die(void);\n",
    );

    let owner = parsed
        .symbols
        .iter()
        .find(|s| s.name == "for_each")
        .unwrap();
    let call = parsed.relations.iter().find(|r| r.to_name == "call_it");
    assert_eq!(call.unwrap().from, owner.id);
}

#[test]
fn every_declarator_next_to_an_annotation_is_kept() {
    // Each source must index exactly like the same code without its macros.
    for (annotated, plain) in [
        (
            "int a MAYBE_UNUSED = 1, b MAYBE_UNUSED = 2;\nint run(void) { return take(a, b); }",
            "int a = 1, b = 2;\nint run(void) { return take(a, b); }",
        ),
        (
            "int run(void) { Foo *a MAYBE_UNUSED = one(), *b MAYBE_UNUSED = two(a); return take(b); }",
            "int run(void) { Foo *a = one(), *b = two(a); return take(b); }",
        ),
        (
            "int run(Foo *a UNUSED, Bar *b UNUSED) { return take(a, b); }",
            "int run(Foo *a, Bar *b) { return take(a, b); }",
        ),
        ("void NORETURN a(Foo *), b(Bar *);", "void a(Foo *), b(Bar *);"),
        ("MAYBE_UNUSED static Foo *a, b;", "static Foo *a, b;"),
    ] {
        let names = |source: &str| {
            let parsed = parse("z.h", source);
            let symbols: Vec<_> = parsed.symbols.iter().map(|s| (s.name.clone(), s.kind)).collect();
            let relations: Vec<_> =
                parsed.relations.iter().map(|r| (r.to_name.clone(), r.kind)).collect();
            (symbols, relations)
        };
        let kept = names(annotated);
        for name in ["a", "b"] {
            assert!(kept.0.iter().any(|(n, _)| n == name), "{name}: {annotated}");
        }
        assert_eq!(kept, names(plain), "{annotated}");
    }
}

#[test]
fn thread_safety_export_suite_and_lock_macros_do_not_drop_the_file() {
    // Each source must index like the same code without its macros, on the same lines.
    for (annotated, plain) in [
        (
            "class A {\n    int n GUARDED_BY(::cs){0};\n    void f() const\n        EXCLUSIVE_LOCKS_REQUIRED(!m, cs);\n};\n",
            "class A {\n    int n{0};\n    void f() const\n        ;\n};\n",
        ),
        (
            "struct S { bool Insert(int a) LOCKS_EXCLUDED(mu_) { return put(a); } };",
            "struct S { bool Insert(int a) { return put(a); } };",
        ),
        (
            "class LOCKABLE M { int m; };\nstruct A { A(LIFETIMEBOUND const int& s) : v{s} {} int v; };",
            "class M { int m; };\nstruct A { A(const int& s) : v{s} {} int v; };",
        ),
        (
            "class LEVELDB_EXPORT Cache {};\nLEVELDB_EXPORT Cache* NewCache(int n);\nSECP256K1_API SECP256K1_WARN_UNUSED_RESULT int check(int a);",
            "class Cache {};\nCache* NewCache(int n);\nint check(int a);",
        ),
        (
            "BOOST_FIXTURE_TEST_SUITE(s, B)\nint helper() { return one(); }\nBOOST_AUTO_TEST_SUITE_END()\n",
            "\nint helper() { return one(); }\n\n",
        ),
        (
            "void f() { auto p = WITH_LOCK(cs, return find(g(), 1)); use(p); }",
            "void f() { auto p = WITH_LOCK(cs, find(g(), 1)); use(p); }",
        ),
    ] {
        let names = |source: &str| {
            let parsed = parse("z.cpp", source);
            let symbols: Vec<_> = parsed
                .symbols
                .iter()
                .map(|s| (s.name.clone(), s.kind, s.location.line))
                .collect();
            let relations: Vec<_> = parsed
                .relations
                .iter()
                .map(|r| (r.to_name.clone(), r.kind))
                .collect();
            (symbols, relations)
        };
        assert_eq!(names(annotated), names(plain), "{annotated}");
    }
}

#[test]
fn a_value_spelled_like_an_export_macro_keeps_its_symbol() {
    let parsed = parse(
        "z.cpp",
        "int LIBRARY_API;\nint LOCKABLE = 1;\nint run() { return WITH_LOCK(cs, return LOCKABLE + LIBRARY_API); }\n",
    );
    for name in ["LIBRARY_API", "LOCKABLE"] {
        assert!(parsed.symbols.iter().any(|s| s.name == name), "{name}");
    }
}
