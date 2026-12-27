//! Files whose `#if` branches put one body in several declarations, against
//! what each build of them holds: the source with the branches of one set of
//! defined symbols, parsed on its own. The index has to have every symbol and
//! relation of some build, and no relation that none has.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{LanguageParser, ParseError, ParsedFile, SourceFile};
use mct_lang_csharp::CSharpParser;
use std::collections::BTreeSet;

fn parse(source: &str) -> Result<ParsedFile, ParseError> {
    CSharpParser.parse(&SourceFile {
        relative_path: "File.cs".to_string(),
        contents: source.to_string(),
    })
}

/// Symbols as `name@line` and relations as `line name@line -> target`; a
/// relation in the list twice is there twice.
fn rows(parsed: &ParsedFile) -> (Vec<String>, Vec<String>) {
    let name = |id| {
        let symbol = parsed.symbols.iter().find(|s| s.id == id).unwrap();
        // The file's own module starts at its first code.
        match symbol.name.as_str() {
            "File" => "File".to_string(),
            name => format!("{name}@{}", symbol.location.line),
        }
    };
    let mut symbols: Vec<_> = parsed.symbols.iter().map(|s| name(s.id)).collect();
    let relations = parsed.relations.iter();
    let relations = relations.map(|r| {
        let (line, column) = (r.location.line, r.location.column);
        format!(
            "{line}:{column} {} {:?} {}",
            name(r.from),
            r.kind,
            r.to_name
        )
    });
    let mut relations: Vec<_> = relations.collect();
    symbols.sort_unstable();
    relations.sort_unstable();
    (symbols, relations)
}

/// Whether `condition` (`A`, `!A`, joined by `&&` or else `||`) holds.
fn holds(condition: &str, defined: &[&str]) -> bool {
    let one = |term: &str| match term.trim().strip_prefix('!') {
        Some(name) => !defined.contains(&name),
        None => defined.contains(&term.trim()),
    };
    if condition.contains("||") {
        condition.split("||").any(one)
    } else {
        condition.split("&&").all(one)
    }
}

/// `source` as the compiler sees it when `defined` are.
fn build(source: &str, defined: &[&str]) -> String {
    // For each open `#if`: whether this branch is on, and whether one was.
    let mut open: Vec<(bool, bool)> = Vec::new();
    let mut out = String::new();
    for line in source.lines() {
        if let Some(condition) = line.strip_prefix("#if ") {
            let on = holds(condition, defined);
            open.push((on, on));
        } else if let Some(condition) = line.strip_prefix("#elif ") {
            let (on, was) = open.last_mut().unwrap();
            *on = !*was && holds(condition, defined);
            *was |= *on;
        } else if line == "#else" {
            let (on, was) = open.last_mut().unwrap();
            *on = !*was;
        } else if line == "#endif" {
            open.pop();
        } else if open.iter().all(|(on, _)| *on) {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

/// Checks `source` against its builds with every set of `names` defined. A
/// build that is no valid code is none.
#[track_caller]
fn assert_builds(source: &str, names: &[&str]) {
    let (mut symbols, mut relations) = (BTreeSet::new(), BTreeSet::new());
    let mut builds = 0;
    for set in 0..1 << names.len() {
        let defined = names.iter().enumerate();
        let defined = defined.filter(|(bit, _)| set & (1 << bit) != 0);
        let defined: Vec<_> = defined.map(|(_, name)| *name).collect();
        if let Ok(parsed) = parse(&build(source, &defined)) {
            let (s, r) = rows(&parsed);
            symbols.extend(s);
            relations.extend(r);
            builds += 1;
        }
    }
    assert!(builds > 1, "no two builds of\n{source}");
    let found = rows(&parse(source).unwrap());
    let expected = (
        symbols.into_iter().collect::<Vec<_>>(),
        relations.into_iter().collect::<Vec<_>>(),
    );
    assert_eq!(found, expected, "\n{source}");
}

#[test]
fn a_call_is_not_of_the_overload_its_condition_excludes() {
    assert_builds(
        "class T {
#if !C
T(int a, Dep d)
#else
T(int a)
#endif
{
Base();
#if !C
d.Use();
#endif
#if C
Only();
#else
new Other<Row>();
#endif
} }
",
        &["C"],
    );
}

#[test]
fn opposite_conditions_pair_the_right_branches() {
    // The n-th branches of these two never meet.
    assert_builds(
        "class T {
#if X
void F() {
#else
void F(int y) {
#endif
s(
#if !X
w()
#else
z()
#endif
); } }
",
        &["X"],
    );
}

#[test]
fn unrelated_conditions_give_a_call_to_every_overload() {
    assert_builds(
        "class T {
void F() {
#if X
x();
#else
}
void F(int y) {
#endif
s();
#if Y
w(); }
#else
z(); }
#endif
void G() { g(); } }
",
        &["X", "Y"],
    );
    assert_builds(
        "class T {
#if A
void F() {
#elif B
void F(int y) {
#else
void F(long y) {
#endif
s(
#if A || B
1, ab()
#elif D
2, d()
#else
3, n()
#endif
);
#if B && D
bd();
#endif
#if !B
nb();
#endif
} }
",
        &["A", "B", "D"],
    );
}

#[test]
fn a_branch_without_an_else_leaves_the_code_in_the_first() {
    for otherwise in ["", "#else\n", "#else\n// nothing\n"] {
        let source = format!(
            "class T {{
void F() {{
a();
#if X
b();
}}
void F(int y) {{
c();
{otherwise}#endif
d();
#if !X
e();
#endif
}} }}
"
        );
        assert_builds(&source, &["X"]);
    }
}

#[test]
fn a_lone_branch_that_ends_a_declaration_leaves_the_code_after_it_in_both() {
    // The end of one declaration and the start of the next one.
    for (first, second) in [
        ("void F(int p) {", "} void F(long p) {"),
        ("void F() {", "} void G() {"),
        ("void F() {", "} void G() {} void H() {"),
        ("C(int p) {", "} C(long p) {"),
        ("int P { get {", "} } int Q { get {"),
        ("int this[int i] { get {", "} } int this[string s] { get {"),
        (
            "public static C operator +(C a, C b) {",
            "} public static C operator -(C a, C b) {",
        ),
        ("void F() { if (a()) {", "} } void G() { {"),
    ] {
        let end = "}".repeat(first.matches('{').count());
        for otherwise in ["", "#else\n", "#elif Y\nonly();\n"] {
            for after in ["", "#if Y\ny();\n#endif\n", "#if !X\nn();\n#endif\n"] {
                assert_builds(
                    &format!(
                        "class C {{\n{first}\na();\n#if X\n{second}\n{otherwise}#endif\nd(new Row());\n{after}{end}\n}}\n"
                    ),
                    &["X", "Y"],
                );
            }
        }
    }
}

#[test]
fn lone_branches_in_a_row_leave_the_code_in_every_declaration() {
    assert_builds(
        "class C {
void F(int p) {
a();
#if X
}
void F(long p) {
#endif
b();
#if Y
}
void F(byte p) {
#endif
c();
}
#if X && Y
void G() {
#if Z
g();
}
void H() {
#endif
h();
}
#endif
}
",
        &["X", "Y", "Z"],
    );
}

/// Whether a method stays open after three `#if`s takes one build of all
/// three, not of each two, whatever the conditions have in common.
#[test]
fn a_method_left_open_by_three_conditions_keeps_the_code_after_them() {
    let conditions = ["X", "!X", "Y", "!Y", "Z", "!Z", "X && Y", "X || !Z"];
    for first in conditions {
        for second in conditions {
            for third in conditions {
                let source = format!(
                    "class C {{
void F(int p) {{
a();
#if {first}
}}
void F(long p) {{
#endif
b();
#if {second}
}}
void F(byte p) {{
#else
if (p) {{ o(); }}
#endif
c();
#if {third}
}}
void F(char p) {{
#endif
d();
}} }}
"
                );
                assert_builds(&source, &["X", "Y", "Z"]);
            }
        }
    }
}

#[test]
fn a_method_ended_by_a_nested_else_goes_on_without_the_outer_condition() {
    assert_builds(
        "class C {
void F() {
a();
#if A
#if !B
b();
#else
}
void G(int p) {
c();
#endif
#endif
d();
#if !B
e();
}
void H(long p) {
#endif
f();
} }
",
        &["A", "B"],
    );
}

#[test]
fn a_lone_branch_that_moves_a_type_leaves_the_members_in_both() {
    let parsed = parse(
        "class A {
void F() {
a();
#if X
} }
class B {
void G() {
#endif
d();
} }
",
    )
    .unwrap();
    let (_, relations) = rows(&parsed);
    assert_eq!(
        relations,
        ["3:1 F@2 Calls a", "9:1 F@2 Calls d", "9:1 G@7 Calls d"]
    );
}

/// A limit: a method whose parameters are split is one symbol, with the
/// signature of the first branch, though its builds have two.
#[test]
fn a_split_parameter_list_is_one_method_with_the_calls_of_every_build() {
    let source = "class C {
void F(int a,
#if X
string b
#else
long c
#endif
) {
s();
#if X
x();
#else
y();
#endif
} }
";
    assert_builds(source, &["X"]);
    let parsed = parse(source).unwrap();
    let mut methods = parsed.symbols.iter().filter(|s| s.name == "F");
    let method = methods.next().unwrap();
    assert!(methods.next().is_none());
    let mut details = parsed.symbol_details.iter();
    let detail = details.find(|d| d.symbol == method.id).unwrap();
    let signature = detail.signature.as_deref().unwrap();
    assert!(signature.contains("string b"), "{signature}");
    assert!(!signature.contains("long c"), "{signature}");
}

#[test]
fn a_nested_condition_counts_with_those_around_it() {
    assert_builds(
        "class T {
#if X
#if Y
void F() {
#else
void F(int y) {
#endif
#else
void F(long y) {
#endif
s();
#if Y
y();
#if !X
yn();
#endif
#endif
} }
",
        &["X", "Y"],
    );
}

#[test]
fn indexers_and_other_members_follow_the_same_rules() {
    assert_builds(
        "class T {
#if X
int this[int i] {
#else
int this[string s] {
#endif
get {
#if X
return N();
#else
return S();
#endif
} }
#if X
public static T operator +(T a, int b) {
#else
public static T operator +(T a, long b) {
#endif
#if !X
l();
#endif
return a; }
}
",
        &["X"],
    );
    // An indexer closed in the branch that opens the next one.
    assert_builds(
        "class T {
int this[int i] { get {
a();
#if X
b();
#else
return 1; } }
int this[string s] { get {
c();
#endif
return D(); } }
}
",
        &["X"],
    );
}

#[test]
fn names_and_types_split_by_a_condition_follow_the_same_rules() {
    assert_builds(
        "class T {
#if X
void One() {
#else
void Two() {
#endif
s();
#if X
Only();
#endif
} }
",
        &["X"],
    );
    let types = "#if X
class A
#else
class B
#endif
: Base
#if X
, IOnly
#endif
{
}
";
    assert_builds(types, &["X"]);
}

#[test]
fn a_method_in_other_words_calls_once_and_only_what_it_can() {
    // One method, so every call is its own whatever the condition.
    for (first, second) in [
        ("void F(System.String x)", "void F(string x)"),
        ("void F(Int32 x)", "void F(int x)"),
        ("void F(List<int>? x)", "void F(List<int> x)"),
        ("void F(T? x)", "void F(T x)"),
        ("void F((int a, int b) t)", "void F((int, int) t)"),
        ("void F(string d = \"in\")", "void F(string d = \"x\")"),
        (
            "void F([A(\"ref, out\")] int x, int y = 1)",
            "void F(int x, int y)",
        ),
        ("void F(/* in */ int x)", "void F(int x)"),
        ("void F<A>(A x, List<A> y)", "void F<B>(B x, List<B> y)"),
        ("void F(params int[] x)", "void F(int[] x)"),
        ("void F(ref int x)", "void F(out int x)"),
        ("int this[int i = 1]", "int this[System.Int32 j]"),
    ] {
        let accessor = if first.starts_with("int") {
            "get { "
        } else {
            ""
        };
        let close = if accessor.is_empty() { "" } else { " }" };
        let source = format!(
            "class T {{
#if X
{first}
#else
{second}
#endif
{{ {accessor}s();
#if !X
n();
#endif
return 1; }}{close}
}}
"
        );
        let parsed = parse(&source).unwrap();
        let (symbols, relations) = rows(&parsed);
        let methods = symbols
            .iter()
            .filter(|s| s.ends_with("@3") || s.ends_with("@5"));
        let named = |s: &&String| s.starts_with("F@") || s.starts_with("this");
        assert_eq!(methods.filter(named).count(), 1, "{symbols:?}\n{source}");
        for call in ["Calls s", "Calls n"] {
            let calls = relations.iter().filter(|r| r.ends_with(call)).count();
            assert_eq!(calls, 1, "{call} in {relations:?}\n{source}");
        }
    }
}

#[test]
fn overloads_the_compiler_tells_apart_stay_two() {
    for (first, second) in [
        ("int x", "int? x"),
        ("int x", "ref int x"),
        ("int x, ref int y", "ref int x, int y"),
        ("int x = 1", "long x = 1"),
        ("(int a, int b) x", "(int a, long b) x"),
        ("Unknown x", "Unknown? x"),
        ("My.Int32 x", "int x"),
    ] {
        let source = format!(
            "class T {{
#if X
void F({first}) {{
#else
void F({second}) {{
#endif
s();
#if X
x();
#endif
}} }}
"
        );
        assert_builds(&source, &["X"]);
    }
}

#[test]
fn code_of_no_build_is_kept_where_it_is_written() {
    let source = "class T {
#if X
void F() {
#else
void F(int y) {
#endif
#if false
dead();
#endif
s(); } }
";
    let (_, relations) = rows(&parse(source).unwrap());
    let calls = |name: &str| relations.iter().filter(|r| r.ends_with(name)).count();
    assert_eq!((calls("Calls dead"), calls("Calls s")), (2, 2));
}

#[test]
fn a_call_without_a_possible_owner_fails_the_file_on_its_line() {
    // Only `!X` has the call, and no build without `X` is valid code.
    let source = "class T {
#if X
void F() {
#else
void F(int y) { }
#endif
s(
#if X
1
#else
only()
#endif
); } }
";
    let error = parse(source).unwrap_err().to_string();
    assert!(error.contains("line 11"), "{error}");
}

#[test]
fn many_conditions_on_owners_stay_within_the_limit() {
    // 40 headers and 40 calls would be 1,600 readings.
    let branches = |name: &str, line: &dyn Fn(usize) -> String| {
        let mut out = String::new();
        for i in 0..40 {
            let word = if i == 0 { "#if" } else { "#elif" };
            out += &format!("{word} {name}{i}\n{}\n", line(i));
        }
        out + "#else\n" + &line(40) + "\n#endif\n"
    };
    let headers = branches("H", &|i| format!("void F(T{i} a) {{"));
    let calls = branches("C", &|i| format!("c{i}()"));
    let source = format!("class T {{\n{headers}s(\n{calls}); }} }}\n");
    let started = std::time::Instant::now();
    let error = parse(&source).unwrap_err().to_string();
    assert!(error.contains("too many #if branches"), "{error}");
    assert!(started.elapsed().as_secs() < 30);
}

#[test]
fn hostile_nesting_is_refused_instead_of_read_for_minutes() {
    let mut source = "class C {\nvoid F() {\n".to_string();
    for n in 0..1000 {
        source += &format!("#if A{n}\n}}\nvoid F{n}() {{\n");
    }
    source += &"#endif\n".repeat(1000);
    source += "z();\n} }\n";
    assert!(parse(&source).is_err());
}
