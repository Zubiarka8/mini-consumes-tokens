//! The macro recovery must never cost a symbol or a relation: a name spelled
//! like a macro it masks indexes like any other name, and a masked macro
//! leaves what the same source without it gives.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{LanguageParser, SourceFile};
use mct_lang_c::CParser;

/// Everything indexed for `source`: symbols with kind, line and parent, and
/// relations with their owner and line. `None` when the file is rejected.
fn index(source: &str) -> Option<(Vec<String>, Vec<String>)> {
    let parsed = CParser
        .parse(&SourceFile {
            relative_path: "src/main.c".into(),
            contents: source.into(),
        })
        .ok()?;
    let name = |id| parsed.symbols.iter().find(|s| s.id == id).map(|s| &s.name);
    let symbols = parsed.symbols.iter().map(|s| {
        format!(
            "{} {:?} {} {:?} {:?}",
            s.name, s.kind, s.location.line, s.location.end_line, s.parent
        )
    });
    let relations = parsed.relations.iter().map(|r| {
        let (from, line) = (name(r.from), r.location.line);
        format!("{from:?} {:?} {} {line}", r.kind, r.to_name)
    });
    Some((symbols.collect(), relations.collect()))
}

/// Code that needs recovery: by the annotation masks alone, and by the
/// declaration masks, which run only when those are not enough.
const TRIGGERS: [&str; 2] = [
    "\nstatic void trigger(int a UNUSED) { }\n",
    "\nstruct trigger { int a GUARDED_BY(!m); };\n",
];

/// Every kind of name the declaration masks look for. `GUARDED_BY` is left
/// out because a trigger uses it; `PT_GUARDED_BY` follows the same rules.
const NAMES: [&str; 11] = [
    "PT_GUARDED_BY",
    "ASSERT_EXCLUSIVE_LOCK",
    "LOCK_RETURNED",
    "UNLOCK_FUNCTION",
    "LIFETIMEBOUND",
    "LOCKABLE",
    "NO_THREAD_SAFETY_ANALYSIS",
    "GRAPHICS_API",
    "LIB_EXPORT",
    "BOOST_AUTO_TEST_SUITE",
    "WITH_LOCK",
];

#[test]
fn a_name_spelled_like_a_macro_is_indexed_like_any_other() {
    let mut wrong = Vec::new();
    for (name, source) in [
        ("GRAPHICS_API", "struct GRAPHICS_API v = {0};"),
        (
            "GRAPHICS_API",
            "void f(void) { struct GRAPHICS_API v = {0}; use(v); }",
        ),
        ("LOCKABLE", "enum E { PLAIN, LOCKABLE };"),
        ("LOCKABLE", "enum E { LOCKABLE = 1, PLAIN };"),
        ("LOCKABLE", "struct LOCKABLE { int x; };"),
        (
            "LOCKABLE",
            "struct LOCKABLE { int x; };\nstruct LOCKABLE make(void);",
        ),
        ("LOCKABLE", "typedef struct X LOCKABLE;"),
        ("LOCKABLE", "typedef struct { int a; } LOCKABLE;"),
        (
            "LOCKABLE",
            "int f(int x) { if (x < LOCKABLE) return 1; return x | LOCKABLE; }",
        ),
        ("LOCKABLE", "void f(void) { g(1, LOCKABLE); }"),
        ("LOCKABLE", "int f(int x) { return x ? LOCKABLE : 0; }"),
        ("LOCKABLE", "my_t LOCKABLE;"),
        ("LOCKABLE", "Foo *LOCKABLE, *other;"),
        (
            "LOCKABLE",
            "void f(void) { int a[LOCKABLE]; LOCKABLE = 2; use(a, LOCKABLE); }",
        ),
        ("LIFETIMEBOUND", "my_t LIFETIMEBOUND;"),
        ("LIFETIMEBOUND", "void f(Foo LIFETIMEBOUND, int b);"),
        ("LIFETIMEBOUND", "void f(int a, const Foo LIFETIMEBOUND);"),
        (
            "LIFETIMEBOUND",
            "int f(int a) { return g(a, a * LIFETIMEBOUND); }",
        ),
        (
            "NO_THREAD_SAFETY_ANALYSIS",
            "void f(int x) { if (x) NO_THREAD_SAFETY_ANALYSIS = 1; }",
        ),
        ("GRAPHICS_API", "enum GRAPHICS_API api;"),
        (
            "GRAPHICS_API",
            "enum GRAPHICS_API { GL };\nenum GRAPHICS_API api;",
        ),
        (
            "GRAPHICS_API",
            "struct GRAPHICS_API *make(void) { return pick(); }",
        ),
        (
            "GRAPHICS_API",
            "void f(void) { GRAPHICS_API backend = pick(); use(backend); }",
        ),
        (
            "GRAPHICS_API",
            "typedef struct { int a; } GRAPHICS_API;\nGRAPHICS_API backend = {0};",
        ),
        ("GRAPHICS_API", "void use(GRAPHICS_API client);"),
        ("GRAPHICS_API", "GRAPHICS_API get(int a);"),
        ("GRAPHICS_API", "GRAPHICS_API a, b;"),
        ("GRAPHICS_API", "GRAPHICS_API a[2];"),
        (
            "GRAPHICS_API",
            "static GRAPHICS_API get(int a) { return pick(a); }",
        ),
        ("GRAPHICS_API", "const GRAPHICS_API get(int a);"),
        ("GRAPHICS_API", "extern GRAPHICS_API current;"),
        ("GRAPHICS_API", "GRAPHICS_API const current = 1;"),
        ("GRAPHICS_API", "struct S { GRAPHICS_API api; int b; };"),
        ("GRAPHICS_API", "typedef enum { GL } GRAPHICS_API;"),
        (
            "ASSERT_EXCLUSIVE_LOCK",
            "void f(int x) { if (x) ASSERT_EXCLUSIVE_LOCK(&m); }",
        ),
        (
            "ASSERT_EXCLUSIVE_LOCK",
            "void f(int x) { while (x) ASSERT_EXCLUSIVE_LOCK(&m); }",
        ),
        (
            "ASSERT_EXCLUSIVE_LOCK",
            "void f(int x) { for (;;) ASSERT_EXCLUSIVE_LOCK(&m); }",
        ),
        (
            "ASSERT_EXCLUSIVE_LOCK",
            "void f(int x) { if (x) a(); else ASSERT_EXCLUSIVE_LOCK(&m); }",
        ),
        (
            "ASSERT_EXCLUSIVE_LOCK",
            "void f(int x) { do ASSERT_EXCLUSIVE_LOCK(&m); while (x); }",
        ),
        (
            "ASSERT_EXCLUSIVE_LOCK",
            "void f(int x) { switch (x) { case 1: ASSERT_EXCLUSIVE_LOCK(&m); } }",
        ),
        (
            "ASSERT_EXCLUSIVE_LOCK",
            "void f(int x) { if (x) if (g(x)) ASSERT_EXCLUSIVE_LOCK(&m); }",
        ),
        (
            "LOCK_RETURNED",
            "void f(int x) { if (x) LOCK_RETURNED(helper()); }",
        ),
        (
            "LOCK_RETURNED",
            "int f(int x) { return LOCK_RETURNED(helper()); }",
        ),
        ("UNLOCK_FUNCTION", "static void UNLOCK_FUNCTION(int a);"),
        (
            "UNLOCK_FUNCTION",
            "Foo *UNLOCK_FUNCTION(void) { return pick(); }",
        ),
        ("UNLOCK_FUNCTION", "struct foo UNLOCK_FUNCTION(int a);"),
        ("PT_GUARDED_BY", "my_t PT_GUARDED_BY(int a);"),
        (
            "PT_GUARDED_BY",
            "void f(int x) { if (x) PT_GUARDED_BY(helper()); }",
        ),
        ("PT_GUARDED_BY", "int f(int x) { return PT_GUARDED_BY(x); }"),
        (
            "BOOST_AUTO_TEST_SUITE",
            "void f(void) {\n    BOOST_AUTO_TEST_SUITE(helper());\n}",
        ),
        (
            "BOOST_AUTO_TEST_SUITE",
            "void\nBOOST_AUTO_TEST_SUITE(int a) { g(a); }",
        ),
    ] {
        assert!(source.contains(name), "{source}");
        for spelled in NAMES {
            let plain = "q".repeat(spelled.len());
            for trigger in TRIGGERS {
                let with = |name_used: &str| source.replace(name, name_used) + trigger;
                let expected = index(&with(&plain)).expect(source);
                let expected = format!("{expected:#?}").replace(&plain, spelled);
                let source = with(spelled);
                let actual = index(&source).map(|a| format!("{a:#?}"));
                if actual.as_ref() != Some(&expected) {
                    wrong.push(format!("{source}{actual:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

#[test]
fn a_masked_macro_leaves_what_the_source_without_it_gives() {
    let mut wrong = Vec::new();
    for (annotated, plain) in [
        ("struct LIB_API v {};", "struct v {};"),
        (
            "struct LIB_API s { int a; };\nstruct LIB_API t;",
            "struct s { int a; };\nstruct t;",
        ),
        ("struct s { int n GUARDED_BY(m); int a[2] GUARDED_BY(m); void (*cb)(int) GUARDED_BY(m); };", "struct s { int n; int a[2]; void (*cb)(int); };"),
        ("int a GUARDED_BY(m), *b PT_GUARDED_BY(m) GUARDED_BY(n);", "int a, *b;"),
        ("void lock(struct mu *m) EXCLUSIVE_LOCK_FUNCTION(m);\nint get(void)\n    SHARED_LOCKS_REQUIRED(a, b)\n    LOCKS_EXCLUDED(c);", "void lock(struct mu *m);\nint get(void)\n    \n    ;"),
        ("LIB_API int one(int a);\nLIB_API const foo_t *two(void) { return pick(); }\nextern LIB_API Foo three;", "int one(int a);\nconst foo_t *two(void) { return pick(); }\nextern Foo three;"),
        ("LIB_API LIB_WARN_UNUSED_RESULT int check(int a);\nvoid LIB_API four(int a);\nstruct foo *LIB_API five(void);", "int check(int a);\nvoid four(int a);\nstruct foo *five(void);"),
        ("void f(void) NO_THREAD_SAFETY_ANALYSIS;\nint g(int x) { if (x) LOCK_RETURNED(h()); return x; }", "void f(void);\nint g(int x) { if (x) LOCK_RETURNED(h()); return x; }"),
    ] {
        let annotated = format!("{annotated}{}", TRIGGERS[1]);
        let plain = format!("{plain}{}", TRIGGERS[1]);
        let actual = index(&annotated);
        if actual != Some(index(&plain).expect(&plain)) {
            wrong.push(format!("{annotated}{actual:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

#[test]
fn a_function_spelled_like_an_annotation_is_reported_not_masked() {
    // `EXPORT` keeps the line from parsing under any name. Masking the
    // function would index a variable `Foo` in its place.
    let source = "EXPORT Foo PT_GUARDED_BY(Bar *a);";
    assert_eq!(index(&source.replace("PT_GUARDED_BY", "plain")), None);
    assert_eq!(index(source), None);
}

#[test]
fn a_macro_before_a_string_does_not_open_a_raw_string() {
    // Read as a raw string, the literal has no end and hides the rest.
    for prefix in ["STR", "MY_R", "xR", "CR", "R", "LR"] {
        for literal in ["\"(\"", "\"x(\"", "\"(\" \"x\""] {
            let source = |prefix: &str| {
                let code =
                    format!("const char *a = {prefix}{literal};\n#define NL {prefix}{literal}\n");
                format!("{code}int kept(void) {{ return use(a); }}{}", TRIGGERS[0])
            };
            let expected = index(&source("")).expect(literal);
            assert_eq!(index(&source(prefix)), Some(expected), "{prefix}{literal}");
        }
    }
}

#[test]
fn a_class_head_that_may_be_a_variable_is_reported_not_guessed() {
    for source in ["struct NAME api;"] {
        for name in ["GRAPHICS_API", "LIB_EXPORT", "LOCKABLE"] {
            // Parsed without the declaration masks, it reads like any other name.
            let with = |name: &str| source.replace("NAME", name) + TRIGGERS[0];
            let plain = "q".repeat(name.len());
            let expected = format!("{:#?}", index(&with(&plain))).replace(&plain, name);
            assert_eq!(format!("{:#?}", index(&with(name))), expected, "{source}");
            // Where they are needed, nothing tells a type from a macro.
            let source = source.replace("NAME", name) + TRIGGERS[1];
            assert_eq!(index(&source), None, "{source}");
        }
    }
}

#[test]
fn an_exported_class_is_a_class_whatever_its_body_holds() {
    for (source, plain) in [
        (
            "struct NAME s { int a; struct t *b; };",
            "struct s { int a; struct t *b; };",
        ),
        ("struct NAME v {};", "struct v {};"),
        (
            "typedef struct NAME s { int a; } s_t;",
            "typedef struct s { int a; } s_t;",
        ),
    ] {
        for name in ["LIB_API", "LIB_EXPORT", "LOCKABLE"] {
            for trigger in ["", TRIGGERS[0], TRIGGERS[1]] {
                let source = source.replace("NAME", name) + trigger;
                let expected = index(&format!("{plain}{trigger}")).expect(plain);
                assert_eq!(index(&source), Some(expected), "{source}");
            }
        }
    }
}

#[test]
fn a_class_behind_an_unknown_macro_is_reported_when_its_file_needs_recovery() {
    // Read as a function, it would index without its name and with no error.
    let source = format!("struct MYDLL s {{ int a; }};{}", TRIGGERS[1]);
    assert_eq!(index(&source), None);
}
