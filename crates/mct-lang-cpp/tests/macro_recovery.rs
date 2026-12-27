//! The macro recovery must never cost a symbol or a relation: a name spelled
//! like a macro it masks indexes like any other name, and a masked macro
//! leaves what the same source without it gives.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{LanguageParser, SourceFile};
use mct_lang_cpp::CppParser;

/// Everything indexed for `source`: symbols with kind, line and parent, and
/// relations with their owner and line. `None` when the file is rejected.
fn index(source: &str) -> Option<(Vec<String>, Vec<String>)> {
    let parsed = CppParser
        .parse(&SourceFile {
            relative_path: "src/main.cpp".into(),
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
        (
            "GRAPHICS_API",
            "void f() { struct GRAPHICS_API v{}; use(v); }",
        ),
        (
            "GRAPHICS_API",
            "void f() { static class GRAPHICS_API v{g()}; use(v); }",
        ),
        ("PT_GUARDED_BY", "struct S { Foo PT_GUARDED_BY(T) const; };"),
        (
            "PT_GUARDED_BY",
            "struct S : B { Foo PT_GUARDED_BY(T) override; };",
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
        ("LOCKABLE", "std::size_t LOCKABLE;"),
        ("LOCKABLE", "class LOCKABLE { int x; };"),
        ("LOCKABLE", "class LOCKABLE;"),
        (
            "LOCKABLE",
            "template<class T = LOCKABLE> struct W : LOCKABLE {};",
        ),
        ("LOCKABLE", "LOCKABLE::LOCKABLE(int a) { g(a); }"),
        ("LOCKABLE", "enum class E { LOCKABLE };"),
        ("LOCKABLE", "namespace LOCKABLE { int a; }"),
        ("LOCKABLE", "using LOCKABLE = int;"),
        ("LOCKABLE", "template<class LOCKABLE> void f(LOCKABLE a);"),
        (
            "GRAPHICS_API",
            "GRAPHICS_API Foo::get(int a) { return pick(a); }",
        ),
        ("GRAPHICS_API", "enum class GRAPHICS_API { GL };"),
        ("GRAPHICS_API", "enum class GRAPHICS_API : int { GL };"),
        (
            "GRAPHICS_API",
            "class A { GRAPHICS_API get() const; GRAPHICS_API api{pick()}; };",
        ),
        ("GRAPHICS_API", "GRAPHICS_API operator*(Foo a, Foo b);"),
        ("GRAPHICS_API", "constexpr GRAPHICS_API get(int a);"),
        ("GRAPHICS_API", "thread_local GRAPHICS_API current;"),
        ("GRAPHICS_API", "std::vector<GRAPHICS_API> all;"),
        (
            "GRAPHICS_API",
            "void f() { for (GRAPHICS_API api : all()) use(api); }",
        ),
        (
            "GRAPHICS_API",
            "void f() { auto a = static_cast<GRAPHICS_API>(g()); }",
        ),
        ("WITH_LOCK", "void f() { WITH_LOCK(cs, return); }"),
        ("WITH_LOCK", "void f() { WITH_LOCK(cs, go()); }"),
        ("LIFETIMEBOUND", "void f() { g(LIFETIMEBOUND and h()); }"),
        ("LIFETIMEBOUND", "void f(std::string LIFETIMEBOUND);"),
        (
            "ASSERT_EXCLUSIVE_LOCK",
            "void f() { if constexpr (a()) ASSERT_EXCLUSIVE_LOCK(m); }",
        ),
        (
            "ASSERT_EXCLUSIVE_LOCK",
            "void f() { try { a(); } catch (int) { ASSERT_EXCLUSIVE_LOCK(m); } }",
        ),
        (
            "ASSERT_EXCLUSIVE_LOCK",
            "struct S { void f() { if (a) ASSERT_EXCLUSIVE_LOCK(m); } };",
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
        // Each empty class is one because the file proves the name a macro.
        (
            "class LOCKABLE M {};\nclass LOCKABLE N { int a; };",
            "class M {};\nclass N { int a; };",
        ),
        (
            "class LIB_EXPORT M;\nstruct LIB_EXPORT E {};\nLIB_EXPORT int f(int a);",
            "class M;\nstruct E {};\nint f(int a);",
        ),
        (
            "class LIB_EXPORT LOCKABLE M {};\nclass LIB_EXPORT F final {};\nstruct SCOPED_LOCKABLE B : F {};",
            "class M {};\nclass F final {};\nstruct B : F {};",
        ),
        (
            "class LIB_EXPORT M { public: M() {} };\nclass LIB_EXPORT N { void f() { g(); } };",
            "class M { public: M() {} };\nclass N { void f() { g(); } };",
        ),
        (
            "auto a = u8R\"( \" ( )\";\nauto b = LR\"x( )\" ( )x\";\nint n GUARDED_BY(m);",
            "auto a = u8R\"( \" ( )\";\nauto b = LR\"x( )\" ( )x\";\nint n;",
        ),
        (
            "struct S { Clock::duration GUARDED_BY(::m) spent{}; int64_t GUARDED_BY(m) total = 0; };",
            "struct S { Clock::duration spent{}; int64_t total = 0; };",
        ),
        (
            "struct S { const Foo& a() const& noexcept LIFETIMEBOUND { return g(); } Foo* operator->() LIFETIMEBOUND; Foo a_; };",
            "struct S { const Foo& a() const& noexcept { return g(); } Foo* operator->(); Foo a_; };",
        ),
        (
            "template <typename T, typename R = decltype(std::declval<T>()())>\nclass Q { int n GUARDED_BY(m); explicit Q(int a) EXCLUSIVE_LOCK_FUNCTION(m) : n(a) {} };",
            "template <typename T, typename R = decltype(std::declval<T>()())>\nclass Q { int n; explicit Q(int a) : n(a) {} };",
        ),
        (
            "BOOST_AUTO_TEST_SUITE(s)\nauto text{R\"( !\"#'(){ )\"};\nauto tagged = R\"x( )\" \"( )x\";\nint helper() { return one(); }\nBOOST_AUTO_TEST_SUITE_END()",
            "\nauto text{R\"( !\"#'(){ )\"};\nauto tagged = R\"x( )\" \"( )x\";\nint helper() { return one(); }\n",
        ),
        ("struct s { int n GUARDED_BY(m); int a[2] GUARDED_BY(m); void (*cb)(int) GUARDED_BY(m); };", "struct s { int n; int a[2]; void (*cb)(int); };"),
        ("int a GUARDED_BY(m), *b PT_GUARDED_BY(m) GUARDED_BY(n);", "int a, *b;"),
        ("void lock(struct mu *m) EXCLUSIVE_LOCK_FUNCTION(m);\nint get(void)\n    SHARED_LOCKS_REQUIRED(a, b)\n    LOCKS_EXCLUDED(c);", "void lock(struct mu *m);\nint get(void)\n    \n    ;"),
        ("LIB_API int one(int a);\nLIB_API const foo_t *two(void) { return pick(); }\nextern LIB_API Foo three;", "int one(int a);\nconst foo_t *two(void) { return pick(); }\nextern Foo three;"),
        ("LIB_API LIB_WARN_UNUSED_RESULT int check(int a);\nvoid LIB_API four(int a);\nstruct foo *LIB_API five(void);", "int check(int a);\nvoid four(int a);\nstruct foo *five(void);"),
        ("void f(void) NO_THREAD_SAFETY_ANALYSIS;\nint g(int x) { if (x) LOCK_RETURNED(h()); return x; }", "void f(void);\nint g(int x) { if (x) LOCK_RETURNED(h()); return x; }"),
        ("struct S { S(int a) LOCKS_EXCLUDED(m) : v(a) {} ~S() UNLOCK_FUNCTION(); bool operator()(int a) const EXCLUSIVE_LOCKS_REQUIRED(m) { return g(a); } int v; };", "struct S { S(int a) : v(a) {} ~S(); bool operator()(int a) const { return g(a); } int v; };"),
        ("A::A(int a) EXCLUSIVE_LOCKS_REQUIRED(m) { g(a); }\nnamespace n { std::vector<int> all() EXCLUSIVE_LOCKS_REQUIRED(m) { return g(); } }", "A::A(int a) { g(a); }\nnamespace n { std::vector<int> all() { return g(); } }"),
        ("void f() { run([&](int a) EXCLUSIVE_LOCKS_REQUIRED(m) { g(a); }); if (x) ASSERT_EXCLUSIVE_LOCK(m); }", "void f() { run([&](int a) { g(a); }); if (x) ASSERT_EXCLUSIVE_LOCK(m); }"),
        ("class SCOPED_LOCKABLE G { int a; };\nclass LIB_EXPORT LOCKABLE H final : public B { int b; };\nenum class LIB_EXPORT E : int { ONE };", "class G { int a; };\nclass H final : public B { int b; };\nenum class E : int { ONE };"),
        ("const Foo& f(const Foo& a LIFETIMEBOUND, LIFETIMEBOUND const Bar& b);\nstruct S { const Foo& get() const LIFETIMEBOUND { return a; } Foo a; };", "const Foo& f(const Foo& a, const Bar& b);\nstruct S { const Foo& get() const { return a; } Foo a; };"),
        ("LIB_EXPORT std::unique_ptr<Foo> make(int a);\ntemplate <class T> LIB_EXPORT Foo* one(T a) { return g(a); }", "std::unique_ptr<Foo> make(int a);\ntemplate <class T> Foo* one(T a) { return g(a); }"),
        ("BOOST_AUTO_TEST_SUITE(s)\nint helper() { return one(); }\nBOOST_AUTO_TEST_SUITE_END()", "\nint helper() { return one(); }\n"),
        ("int f() { return WITH_LOCK(m, return g(h())); }", "int f() { return WITH_LOCK(m, g(h())); }"),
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
    for prefix in ["STR", "MY_R", "xR", "CR", "u9R", "ñR"] {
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
    for source in [
        "struct NAME api;",
        "struct NAME v{};",
        "struct NAME v{[] { return g(); }};",
        "struct S { struct NAME v{}; int b; };",
        "namespace n { struct NAME v{}; }",
        "class NAME v;",
        "class NAME m{};",
        "struct NAME item{1};",
    ] {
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
            "class NAME Foo { void f() { x(); } };",
            "class Foo { void f() { x(); } };",
        ),
        (
            "struct NAME Opts { Opts() : n(1) {} int get() const { return n; } };",
            "struct Opts { Opts() : n(1) {} int get() const { return n; } };",
        ),
        (
            "struct NAME Opts { Opts() : n{1} {} ~Opts() {} };",
            "struct Opts { Opts() : n{1} {} ~Opts() {} };",
        ),
        (
            "class NAME Mutex { void Lock() { m.lock(); } void Unlock() { m.unlock(); } };",
            "class Mutex { void Lock() { m.lock(); } void Unlock() { m.unlock(); } };",
        ),
        (
            "class NAME Outer { template <class T> T id(T v) { return v; } };",
            "class Outer { template <class T> T id(T v) { return v; } };",
        ),
        (
            "class NAME Base { virtual ~Base() {} bool operator==(int a) const { return a; } };",
            "class Base { virtual ~Base() {} bool operator==(int a) const { return a; } };",
        ),
        (
            "class NAME Foo { auto f() -> int { return x(); } };",
            "class Foo { auto f() -> int { return x(); } };",
        ),
        (
            "class NAME A { void f() { g(); } };\nclass NAME B {};\nA* make() { return new A(); }",
            "class A { void f() { g(); } };\nclass B {};\nA* make() { return new A(); }",
        ),
        (
            "namespace n { class NAME Foo { void f() { x(); } }; }",
            "namespace n { class Foo { void f() { x(); } }; }",
        ),
        (
            "class NAME Out { class NAME In { void f() { g(); } }; void h() { f(); } };",
            "class Out { class In { void f() { g(); } }; void h() { f(); } };",
        ),
        (
            "class NAME Foo { int n; void f() { x(); } };",
            "class Foo { int n; void f() { x(); } };",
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
    let source = format!("class MYDLL Foo {{ void f() {{ x(); }} }};{}", TRIGGERS[1]);
    assert_eq!(index(&source), None);
}
