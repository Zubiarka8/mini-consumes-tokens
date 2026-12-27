#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{
    LanguageParser, ParseError, ParsedFile, RelationKind, SourceFile, SymbolKind, SymbolRecord,
};
use mct_lang_c::CParser;

fn parse(source: &str) -> ParsedFile {
    CParser
        .parse(&SourceFile {
            relative_path: "src/main.c".to_string(),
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

fn calls_from<'a>(parsed: &'a ParsedFile, owner: &str) -> Vec<&'a str> {
    let owner_id = symbol(parsed, owner).id;
    parsed
        .relations
        .iter()
        .filter(|r| r.from == owner_id && r.kind == RelationKind::Calls)
        .map(|r| r.to_name.as_str())
        .collect()
}

#[test]
fn registers_c_sources_only() {
    assert_eq!(CParser.language_id(), "c");
    assert_eq!(CParser.file_extensions(), &["c"]);
}

#[test]
fn extracts_functions_and_their_calls() {
    let parsed = parse(
        "int helper(int x) { return x + 1; }\n\
         static int run(void) {\n    int y = helper(2);\n    return helper(y) + printf(\"%d\", y);\n}\n",
    );
    assert_eq!(symbol(&parsed, "main").kind, SymbolKind::Module);
    assert_eq!(symbol(&parsed, "helper").kind, SymbolKind::Function);
    assert_eq!(symbol(&parsed, "run").kind, SymbolKind::Function);
    assert_eq!(calls_from(&parsed, "run"), ["helper", "helper", "printf"]);
    assert!(calls_from(&parsed, "helper").is_empty());
}

#[test]
fn a_pointer_returning_function_is_named_by_its_identifier() {
    let parsed =
        parse("char *dup(const char *s) { return 0; }\nint (*pick(int n))(int) { return 0; }\n");
    assert_eq!(symbol(&parsed, "dup").kind, SymbolKind::Function);
    assert_eq!(symbol(&parsed, "pick").kind, SymbolKind::Function);
}

#[test]
fn records_prototypes_variables_and_function_pointers() {
    let parsed = parse(
        "int add(int a, int b);\nextern int counter;\nstatic const char *name = \"x\";\nint (*callback)(int);\n",
    );
    assert_eq!(symbol(&parsed, "add").kind, SymbolKind::Function);
    assert_eq!(symbol(&parsed, "counter").kind, SymbolKind::Variable);
    assert_eq!(symbol(&parsed, "name").kind, SymbolKind::Variable);
    // A pointer to a function is a variable, not a prototype.
    assert_eq!(symbol(&parsed, "callback").kind, SymbolKind::Variable);
}

#[test]
fn locals_are_variables_of_their_function() {
    let parsed = parse("void f(void) { int local = g(); struct { int x; } s; }\n");
    let local = symbol(&parsed, "local");
    assert_eq!(local.kind, SymbolKind::Variable);
    assert_eq!(local.parent.as_deref(), Some("f"));
    assert_eq!(calls_from(&parsed, "f"), ["g"]);
}

#[test]
fn structs_unions_and_enums_have_members() {
    let parsed = parse(
        "struct point { int x, y; };\n\
         union value { int i; float f; };\n\
         enum color { RED, GREEN = 2 };\n",
    );
    assert_eq!(symbol(&parsed, "point").kind, SymbolKind::Struct);
    assert_eq!(symbol(&parsed, "value").kind, SymbolKind::Struct);
    assert_eq!(symbol(&parsed, "color").kind, SymbolKind::Enum);
    for field in ["x", "y"] {
        let s = symbol(&parsed, field);
        assert_eq!(
            (s.kind, s.parent.as_deref()),
            (SymbolKind::Field, Some("point"))
        );
    }
    let green = symbol(&parsed, "GREEN");
    assert_eq!(
        (green.kind, green.parent.as_deref()),
        (SymbolKind::Constant, Some("color"))
    );
}

#[test]
fn typedef_of_an_anonymous_struct_names_the_struct() {
    let parsed = parse(
        "typedef struct { int len; } buffer_t, *buffer_ptr;\ntypedef enum { A, B } mode_t2;\ntypedef unsigned long u64;\n",
    );
    let aliases: Vec<&str> = parsed
        .symbols
        .iter()
        .filter(|s| s.kind == SymbolKind::TypeAlias)
        .map(|s| s.name.as_str())
        .collect();
    assert_eq!(aliases, ["buffer_t", "buffer_ptr", "mode_t2", "u64"]);
    let structs: Vec<_> = parsed
        .symbols
        .iter()
        .filter(|s| s.kind == SymbolKind::Struct)
        .collect();
    assert_eq!(structs.len(), 1);
    assert_eq!(structs[0].name, "buffer_t");
    assert_eq!(symbol(&parsed, "len").parent.as_deref(), Some("buffer_t"));
    assert_eq!(symbol(&parsed, "A").parent.as_deref(), Some("mode_t2"));
}

#[test]
fn macros_and_includes() {
    let parsed = parse(
        "#include <stdio.h>\n#include \"util/list.h\"\n#define MAX 10\n#define SQUARE(x) ((x) * (x))\n",
    );
    assert_eq!(symbol(&parsed, "MAX").kind, SymbolKind::Constant);
    assert_eq!(symbol(&parsed, "SQUARE").kind, SymbolKind::Function);
    let imports: Vec<&str> = parsed
        .relations
        .iter()
        .filter(|r| r.kind == RelationKind::Imports)
        .map(|r| r.to_name.as_str())
        .collect();
    assert_eq!(imports, ["stdio.h", "util/list.h"]);
}

#[test]
fn declarations_inside_conditional_blocks_are_indexed() {
    let parsed = parse("#ifdef USE_X\nint x_impl(void) { return 1; }\n#else\nint y_impl(void) { return 2; }\n#endif\n");
    assert_eq!(symbol(&parsed, "x_impl").kind, SymbolKind::Function);
    assert_eq!(symbol(&parsed, "y_impl").kind, SymbolKind::Function);
}

#[test]
fn calls_through_struct_fields_record_the_field_name() {
    let parsed = parse("void go(struct ops *o) { o->run(1); o->inner.stop(); (*o->hook)(); }\n");
    assert_eq!(calls_from(&parsed, "go"), ["run", "stop"]);
}

#[test]
fn deeply_nested_input_does_not_overflow_the_stack() {
    let depth = 5000;
    let source = format!("int x = {}1{};\n", "(".repeat(depth), ")".repeat(depth));
    // Either a parse or a syntax error is fine; a crash is not.
    let _ = CParser.parse(&SourceFile {
        relative_path: "deep.c".to_string(),
        contents: source,
    });
}

#[test]
fn a_syntax_error_is_reported_with_its_line() {
    let err = CParser
        .parse(&SourceFile {
            relative_path: "bad.c".to_string(),
            contents: "int ok(void) { return 0; }\nint broken( { \n".to_string(),
        })
        .unwrap_err();
    match err {
        ParseError::Syntax { path, line, .. } => {
            assert_eq!(path, "bad.c");
            assert_eq!(line, 2);
        }
        other => panic!("expected a syntax error, got {other:?}"),
    }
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
fn functions_and_prototypes_record_parameters_and_return_types() {
    let parsed = parse(
        "static const char *name_of(const struct item *it, int n[]);\nvoid reset(void) {}\nint log_all(const char *fmt, ...) { return 0; }\n#define MAX(a, b) ((a) > (b) ? (a) : (b))\n",
    );
    let name_of = detail(&parsed, "name_of");
    let params: Vec<_> = name_of
        .parameters
        .iter()
        .map(|p| {
            (
                p.name.as_deref(),
                p.type_text.as_ref().map(|t| t.text.as_str()),
            )
        })
        .collect();
    assert_eq!(
        params,
        [
            (Some("it"), Some("const struct item *")),
            (Some("n"), Some("int []"))
        ]
    );
    assert_eq!(
        name_of.return_type.as_ref().map(|t| t.text.as_str()),
        Some("const char *")
    );
    assert_eq!(name_of.modifiers, [mct_core::Modifier::Static]);
    let reset = detail(&parsed, "reset");
    assert!(reset.parameters_known && reset.parameters.is_empty());
    assert_eq!(reset.signature.as_deref(), Some("void reset(void)"));
    let log_all = detail(&parsed, "log_all");
    assert_eq!(
        log_all.parameters.last().map(|p| p.kind),
        Some(mct_core::ParameterKind::Variadic)
    );
    let max: Vec<_> = detail(&parsed, "MAX")
        .parameters
        .iter()
        .map(|p| p.name.as_deref())
        .collect();
    assert_eq!(max, [Some("a"), Some("b")]);
}

#[test]
fn function_values_and_written_types_are_references_but_locals_are_not() {
    let parsed = parse(
        "typedef struct { int x; } point;\n\
         int on_event(int code) { return code; }\n\
         int (*handler)(int) = on_event;\n\
         int run(point p, int n) { int local = n; register_cb(on_event); return local + p.x; }\n",
    );
    let refs: Vec<&str> = parsed
        .relations
        .iter()
        .filter(|r| r.kind == RelationKind::References)
        .map(|r| r.to_name.as_str())
        .collect();
    assert_eq!(refs, ["on_event", "point", "on_event"]);
}

#[test]
fn annotation_and_loop_macros_do_not_drop_the_file() {
    let source = "static NORETURN void die_now(int code UNUSED)\n{\n\tfor_each_item (it, list) {\n\t\tuse_item(it);\n\t}\n}\n";
    let parsed = CParser
        .parse(&SourceFile {
            relative_path: "a.c".into(),
            contents: source.into(),
        })
        .unwrap();

    let die = parsed.symbols.iter().find(|s| s.name == "die_now").unwrap();
    assert_eq!(die.location.line, 1);
    for callee in ["for_each_item", "use_item"] {
        assert!(parsed.relations.iter().any(|r| r.to_name == callee));
    }
}

#[test]
fn a_brace_less_loop_macro_keeps_the_file() {
    let parsed = parse("void run(void)\n{\n\tfor_each_item(it, list)\n\t\tuse_item(it);\n}\n");

    let call = parsed.relations.iter().find(|r| r.to_name == "use_item");
    assert_eq!(call.unwrap().location.line, 4);
}

#[test]
fn names_spelled_like_annotations_keep_their_symbols_and_references() {
    let parsed = parse(
        "NORETURN void die(void);\nint IS_UNUSED;\nint UNUSED;\n\
         int run(int x MY_UNUSED) { take(0, IS_UNUSED); take(UNUSED); return (IS_UNUSED); }\n",
    );

    for name in ["die", "IS_UNUSED", "UNUSED", "run"] {
        symbol(&parsed, name);
    }
    for name in ["IS_UNUSED", "UNUSED"] {
        assert!(parsed.relations.iter().any(|r| r.to_name == name));
    }
}

#[test]
fn a_struct_type_argument_does_not_drop_the_file() {
    let parsed =
        parse("void run(void *p)\n{\n\tuse(container_of(p, const struct item, node));\n}\n");

    symbol(&parsed, "run");
    assert!(parsed.relations.iter().any(|r| r.to_name == "container_of"));
}

#[test]
fn a_type_spelled_like_an_annotation_survives_recovery() {
    let parsed = parse(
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
        let parsed = parse(&format!("{case}\nNORETURN void die(void);\n"));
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
        let file = SourceFile {
            relative_path: "a.c".into(),
            contents: format!("{case}\nNORETURN void die(void);\n"),
        };
        assert!(CParser.parse(&file).is_err(), "{case}");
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
        let parsed = parse(&format!("{case}\n"));
        assert!(parsed.symbols.iter().any(|s| s.name == name), "{case}");
    }
}

#[test]
fn an_else_after_a_loop_macro_keeps_its_calls() {
    let parsed = parse(
        "void run(int a)\n{\n\tif (a)\n\t\tfor_each_x(a, \")\")\n\t\t\tif (a)\n\t\t\t\tfirst(a);\n\t\t\telse\n\t\t\t\tsecond(a);\n\telse if (a) {\n\t\tthird(a);\n\t} else\n\t\tfourth(a);\n}\n",
    );

    for callee in ["for_each_x", "first", "second", "third", "fourth"] {
        assert!(
            parsed
                .relations
                .iter()
                .any(|r| r.to_name == callee && r.kind == RelationKind::Calls),
            "{callee}"
        );
    }
    for stray in ["else", "if", "fourth"] {
        assert!(parsed.symbols.iter().all(|s| s.name != stray), "{stray}");
    }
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
            let parsed = parse(source);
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
