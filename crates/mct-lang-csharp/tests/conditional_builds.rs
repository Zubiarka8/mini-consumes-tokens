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

/// Whether `condition` (`A`, `!A`, joined by `&&` or else `||`, or `A != B`) holds.
fn holds(condition: &str, defined: &[&str]) -> bool {
    if let Some((left, right)) = condition.split_once("!=") {
        return holds(left, defined) != holds(right, defined);
    }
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

/// The symbols and relations of the builds of `source` with every set of
/// `names` defined. A build that is no valid code is none.
#[track_caller]
fn builds(source: &str, names: &[&str]) -> (Vec<String>, Vec<String>) {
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
    (
        symbols.into_iter().collect(),
        relations.into_iter().collect(),
    )
}

/// Checks `source` against its builds.
#[track_caller]
fn assert_builds(source: &str, names: &[&str]) {
    let found = rows(&parse(source).unwrap());
    assert_eq!(found, builds(source, names), "\n{source}");
}

/// The same for the relations alone: a declaration that only invalid builds
/// have is still a symbol.
#[track_caller]
fn assert_calls(source: &str, names: &[&str]) {
    let (_, found) = rows(&parse(source).unwrap());
    assert_eq!(found, builds(source, names).1, "\n{source}");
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

/// A branch that closes a block and opens another ends no method, though it
/// goes as far out as one that closes a block and the method.
#[test]
fn a_block_closed_and_opened_again_leaves_the_method_open() {
    let conditions = ["A", "!A", "B", "!A && !B", "A || !D"];
    for first in conditions {
        for second in conditions {
            for third in conditions {
                for (block, otherwise) in [("while (q) {", ""), ("if (q) {", "#else\n")] {
                    let source = format!(
                        "class K {{
void F() {{
if (p) {{
#if {first}
{otherwise}}}
}}
void G() {{
{block}
#endif
a();
#if {second}
}}
if (p) {{
#endif
b();
#if {third}
}}
void H() {{
#endif
c();
}}
}}
}}
"
                    );
                    // A method and its block, or a method alone: both balance
                    // in some of the builds.
                    assert_builds(&source, &["A", "B", "D"]);
                }
            }
        }
    }
}

#[test]
fn lambdas_and_expression_bodies_split_by_a_condition_keep_their_code() {
    assert_builds(
        "class C {
#if X
int P
#else
int Q
#endif
{ get; } = Make(new A { B = 1 },
#if Y
y(),
#endif
#if !X
n(),
#endif
0);
}
",
        &["X", "Y"],
    );
    assert_builds(
        "class C {
#if X
int F() => new A { B = 1 }
#else
int G() => new A { B = 2 }
#endif
.Go(
#if Y
y(),
#endif
#if !X
n(),
#endif
0);
Action h = () => {
#if X
a();
};
Action i = () => {
#endif
#if X && Y
b();
#endif
#if !X
c();
#endif
d();
};
}
",
        &["X", "Y"],
    );
}

#[test]
fn a_name_split_from_its_modifiers_has_only_its_own_calls() {
    for (first, second) in [("F", "G"), ("int F", "long G"), ("F", "F<T>")] {
        assert_builds(
            &format!(
                "class C {{
public static
#if A
{first}
#else
{second}
#endif
(int p) {{
#if !A
x();
#endif
#if A && B
y();
#endif
z();
}} }}
"
            )
            .replace("static\n#if A\nF", "static void\n#if A\nF"),
            &["A", "B"],
        );
    }
}

#[test]
fn a_method_with_a_conditional_attribute_stays_open_too() {
    let parsed = parse(
        "class K {
#if !C
[T]
#endif
void M(int p) {
a();
#if !A
b();
}
#if C
[T]
#endif
void M(long p) {
c();
#endif
d();
} }
",
    )
    .unwrap();
    // A build without the attribute starts the same method on another line.
    let (symbols, relations) = rows(&parsed);
    assert_eq!(symbols, ["File", "K@1", "M@11", "M@3", "p@13", "p@5"]);
    let calls: Vec<_> = relations.iter().filter(|r| r.contains("Calls")).collect();
    assert_eq!(
        calls,
        [
            "14:1 M@11 Calls c",
            "16:1 M@11 Calls d",
            "16:1 M@3 Calls d",
            "6:1 M@3 Calls a",
            "8:1 M@3 Calls b",
        ]
    );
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

#[test]
fn a_long_file_of_unrelated_conditions_is_read() {
    let mut source = "class C {\n".to_string();
    for n in 0..500 {
        source += &format!("void F{n}() {{\n#if A{n}\n}}\nvoid G{n}() {{\n#endif\nz();\n}}\n");
    }
    source += "}\n";
    let parsed = parse(&source).unwrap();
    assert_eq!(parsed.relations.len(), 1000);
}

#[test]
fn many_split_headers_share_the_builds_they_need() {
    let mut source = "class C {\n".to_string();
    for n in 0..100 {
        source += &format!("#if A{n}\nvoid F{n}(int a)\n#else\nvoid F{n}(long a)\n#endif\n{{\n");
        for n in 0..4 {
            source += &format!("#if B{n}\nx();\n#else\ny();\n#endif\n");
        }
        source += "}\n";
    }
    source += "}\n";
    let parsed = parse(&source).unwrap();
    // Two overloads, each with both calls of the four `#if`s.
    assert_eq!(parsed.relations.len(), 100 * 2 * 8);
}

/// `X` and `Y` together leave a bracket open: no build has both, but each has
/// its own calls.
#[test]
fn builds_that_exclude_each_other_are_read_apart() {
    let parsed = parse(
        "class C {
#if A
void F(int a)
#else
void F(long a)
#endif
{
#if X
x();
#endif
#if Y
y();
#endif
f(
#if X
1
#endif
#if Y
2
#endif
);
} }
",
    )
    .unwrap();
    let (_, relations) = rows(&parsed);
    assert_eq!(
        relations,
        [
            "12:1 F@3 Calls y",
            "12:1 F@5 Calls y",
            "14:1 F@3 Calls f",
            "14:1 F@5 Calls f",
            "9:1 F@3 Calls x",
            "9:1 F@5 Calls x",
        ]
    );
}

/// Only a build with `B` other than `C` has valid brackets in `P`, so the
/// symbols that decide on the owner of `c` are not enough to read it.
#[test]
fn an_owner_is_read_in_a_build_that_the_rest_of_the_file_allows() {
    let owner = "void F() {\n#if A\n}\nvoid G() {\n#endif\nc();\n}\n";
    let three = "void F() {\n#if A\n}\nvoid G() {\n#endif\n#if H\n}\nvoid J() {\n#endif\nc();\n}\n";
    let pair = |name: &str, open: &str, close: &str| {
        format!(
            "void {name}() {{\n#if {open}\nif (p) {{\n#endif\nz();\n#if {close}\n}}\n#endif\n}}\n"
        )
    };
    let differ = pair("P", "B", "!C");
    let agree = pair("P", "B", "C");
    for body in [
        format!("{owner}{differ}"),
        format!("{owner}{agree}"),
        format!("{differ}{owner}"),
        format!("{three}{differ}"),
        format!("{differ}{three}"),
        // The owner and the brackets share a symbol.
        format!("{owner}{}", pair("P", "A", "!C")),
        format!("{owner}{}", pair("P", "A || B", "C")),
    ] {
        assert_builds(&format!("class K {{\n{body}}}\n"), &["A", "B", "C", "H"]);
    }
}

/// `P` has a value only where `B` is not `C`, and no bracket tells.
#[test]
fn an_owner_is_read_in_a_build_that_another_reading_shows_to_be_valid() {
    assert_builds(
        "class K {
void F() {
#if A
}
void G() {
#endif
c();
}
void P() { x =
#if B
a() +
#else
b()
#endif
#if !C
d()
#else
#endif
; }
}
",
        &["A", "B", "C"],
    );
}

/// `x` has a value only with `A`, so no valid build has `c` in `F`. With few
/// symbols every build is tried; with more it is not known, and it is said.
#[test]
fn an_owner_that_no_reading_shows_is_ruled_out_or_reported() {
    let source = |others: usize| {
        let others: String = (0..others)
            .map(|n| format!("#if B{n}\nb();\n#endif\n"))
            .collect();
        format!(
            "class K {{\nvoid F() {{\n#if A\n}}\nvoid G() {{\n#endif\nc();\n}}\n\
             void P() {{ x =\n#if A\n1\n#endif\n;\n{others}}}\n}}\n"
        )
    };
    let (_, relations) = rows(&parse(&source(0)).unwrap());
    assert_eq!(relations, ["7:1 G@5 Calls c"]);
    let error = parse(&source(20)).unwrap_err().to_string();
    assert!(error.contains("no #if build found that reads"), "{error}");
}

fn switched_by(condition: &str) -> String {
    format!("class K {{\nvoid F() {{\n#if {condition}\n}}\nvoid G() {{\n#endif\nc();\n}}\n}}\n")
}

/// Every value of the symbols is too many to try: 3 to the power of 40.
#[test]
fn a_long_condition_costs_no_more_than_its_length() {
    for (inner, outer) in [("&&", "||"), ("||", "&&"), ("!=", "||"), ("==", "&&")] {
        let part = |n: usize| format!("(A{n} {inner} B{n})");
        let parts: Vec<_> = (0..40).map(part).collect();
        let condition = parts.join(&format!(" {outer} "));
        // Alone, and asked for again whole, in part and by its opposite.
        let one = switched_by(&condition);
        let again = one.replace(
            "c();\n}\n",
            &format!(
                "c();\n#if {condition}\nd();\n#endif\n#if !({condition})\ne();\n#endif\n\
                 #if {}\nf();\n#endif\n}}\n",
                parts[3]
            ),
        );
        // One true part is enough for `||`, which has only `G` then.
        let part = if outer == "||" { 1 } else { 2 };
        for (source, calls) in [(one, 2), (again, 2 + 1 + 1 + part)] {
            let parsed = parse(&source).unwrap();
            assert_eq!(parsed.relations.len(), calls, "{inner} {outer} {source}");
        }
    }
}

/// Each symbol is also asked for alone, so all their values count.
#[test]
fn a_condition_with_too_many_builds_is_refused_on_its_line() {
    let parts: Vec<_> = (0..40).map(|n| format!("(A{n} && B{n})")).collect();
    let alone: String = (0..40)
        .map(|n| format!("#if A{n}\nx();\n#endif\n#if B{n}\ny();\n#endif\n"))
        .collect();
    let source = switched_by(&parts.join(" || ")).replace("c();\n", &format!("c();\n{alone}"));
    let error = parse(&source).unwrap_err().to_string();
    assert!(error.contains("#if conditions too complex"), "{error}");
    assert!(error.contains("line 3"), "{error}");
}

/// The conditions allow `A` with `D`, but then `P` never ends: `d` is called
/// in `H` only where the file is no valid code.
#[test]
fn a_caller_that_only_invalid_builds_have_is_none() {
    let owner = "void F() {\n#if A\n}\nvoid G() {\n#endif\nc();\n#if D && A\n}\nvoid H() {\n#endif\nd();\n}\n";
    let other = "void F() {\n#if A && D\n}\nvoid G() {\n#endif\nd();\n}\n";
    let block = |open: &str, close: &str| {
        format!(
            "void P() {{\n#if {open}\nif (p) {{\n#endif\nz();\n#if {close}\n}}\n#endif\nz();\n}}\n"
        )
    };
    // The brackets are right here: only reading the build tells.
    let value =
        "void P() { x =\n#if A\na() +\n#else\nb()\n#endif\n#if A && !D\nd()\n#else\n#endif\n; }\n";
    for body in [
        format!("{owner}{}", block("A", "!D && A")),
        format!("{}{owner}", block("A", "!D && A")),
        format!("{other}{}", block("A", "!D && A")),
        format!("{owner}{value}"),
        format!("{value}{owner}"),
        format!("{value}{other}"),
    ] {
        assert_calls(&format!("class K {{\n{body}}}\n"), &["A", "D"]);
    }
}

/// The first reading has `c7` in the first `M`, next to a branch that no build
/// has with it (`heads.py`, file 155): another has to be made.
#[test]
fn a_reading_with_branches_of_no_build_does_not_stand_for_one() {
    assert_builds(
        "class K {
  static void
#if B != C
  P1
#else
  Q1
#endif
(D1 p) {
    c1();
#if B != C
    c2();
  }
  void M(D2 p) {
    c3();
#endif
    c4();
#if B != A
#if C || !B
    c5();
#else
  }
  public void M(D3 p) {
    c6();
#endif
#else
#if B || !A
    if (p) {
#else
    {
#endif
    c7();
    }
#endif
    c8();
#if C != B
    c9();
  }
  void W9() {
    c10();
  }
  void M(D4 p) {
    c11();
#endif
    c12();
  }
}
",
        &["A", "B", "C"],
    );
}

/// With many symbols not every build is tried: what is not known is kept.
#[test]
fn a_caller_that_is_not_ruled_out_is_kept() {
    let others: String = (0..20)
        .map(|n| format!("#if B{n}\nb();\n#endif\n"))
        .collect();
    let source = format!(
        "class K {{\nvoid F() {{\n#if A\n}}\nvoid G() {{\n#endif\n#if D\n}}\nvoid H() {{\n#endif\nd();\n}}\n\
         void P() {{ x =\n#if A || D\n1\n#else\n2\n#endif\n;\n{others}}}\n}}\n"
    );
    let (_, relations) = rows(&parse(&source).unwrap());
    let callers = relations.iter().filter(|r| r.ends_with("Calls d")).count();
    assert_eq!(callers, 3);
}
