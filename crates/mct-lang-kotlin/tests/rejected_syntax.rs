//! Valid Kotlin the pinned grammar rejects, which used to drop the whole
//! file. Every snippet compiles with kotlinc 2.5.0.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{LanguageParser, ParsedFile, RelationKind, SourceFile, SymbolKind, TokenSource};
use mct_lang_kotlin::{KotlinParser, KotlinTokenSource};

fn parse(source: &str) -> ParsedFile {
    KotlinParser
        .parse(&SourceFile {
            relative_path: "src/A.kt".to_string(),
            contents: source.to_string(),
        })
        .unwrap_or_else(|e| panic!("rejected: {e:?}\n{source}"))
}

fn has(file: &ParsedFile, kind: SymbolKind, name: &str) -> bool {
    file.symbols
        .iter()
        .any(|s| s.kind == kind && s.name == name)
}

fn calls(file: &ParsedFile) -> Vec<&str> {
    file.relations
        .iter()
        .filter(|r| r.kind == RelationKind::Calls)
        .map(|r| r.to_name.as_str())
        .collect()
}

#[test]
fn soft_keywords_are_names() {
    let file = parse(
        "class S(val source: Src) {\n  private var final = false\n  fun step(suspend: (Int) -> Boolean, open: Src) {\n    while (!final) { final = true }\n    if (suspend(1)) return\n    apply { open(source) }\n  }\n}\nfun open(s: Src) {}\n",
    );
    assert!(has(&file, SymbolKind::Field, "final"));
    assert!(has(&file, SymbolKind::Variable, "suspend"));
    assert!(has(&file, SymbolKind::Function, "open"));
    assert_eq!(calls(&file), ["suspend", "apply", "open"]);
}

#[test]
fn accessor_and_line_start_words_are_names() {
    let file = parse(
        "class S {\n  private var set: Int = 0\n  var n: Int = 0\n    private set // closed\n  fun f(bit: Int) {\n    val in1 = open()\n    in1.skip()\n    set = set or bit\n  }\n  fun g(bit: Int) = !(set and bit != 0)\n  fun h(final: Int) = !final\n}\n",
    );
    assert!(has(&file, SymbolKind::Variable, "in1"));
    assert_eq!(calls(&file), ["open", "skip", "or", "and"]);
}

#[test]
fn a_suspend_function_type_stays_a_modifier() {
    let file = parse("fun f(b: suspend (Int) -> Unit, final: Int) = !final\n");
    assert!(has(&file, SymbolKind::Variable, "b"));
}

#[test]
fn suspend_lambdas() {
    let file = parse("fun work() {}\nval job = suspend { work() }\n");
    assert!(has(&file, SymbolKind::Function, "job"));
    assert_eq!(calls(&file), ["work"]);
}

#[test]
fn empty_collection_literal_and_index_trailing_comma() {
    let file = parse(
        "annotation class Single(val binds: Array<String> = [])\nfun f(m: List<Int>) = m[\n  pick(),\n]\nfun pick() = 0\n",
    );
    assert!(has(&file, SymbolKind::Field, "binds"));
    assert_eq!(calls(&file), ["pick"]);
}

#[test]
fn nullable_callable_reference() {
    let file = parse("val r = String?::plus\n");
    assert!(file.relations.iter().any(|r| r.to_name == "plus"));
}

#[test]
fn constructor_modifiers_on_their_own_line() {
    let file = parse(
        "actual open class Bytes\ninternal actual constructor(\n  internal actual val data: ByteArray,\n) : Comparable<Bytes> {\n  fun size() = 1\n}\nclass Adapter\n  @RequiresApi(37)\n  internal constructor(val n: Int) : Socket {\n  fun go() {}\n}\n",
    );
    for (name, line) in [("Bytes", 1), ("Adapter", 7)] {
        let class = file.symbols.iter().find(|s| s.name == name).unwrap();
        assert_eq!(class.kind, SymbolKind::Class);
        assert_eq!(class.location.line, line);
    }
    for (method, class) in [("size", "Bytes"), ("go", "Adapter")] {
        let method = file.symbols.iter().find(|s| s.name == method).unwrap();
        assert_eq!(method.parent.as_deref(), Some(class));
    }
    assert!(has(&file, SymbolKind::Field, "data"));
}

#[test]
fn annotated_accessors() {
    let file = parse(
        "class M {\n  var x: Int = 1\n    @Synchronized get() = field\n\n    @Synchronized set(value) {\n      check(value)\n      field = value\n    }\n  fun after() {}\n}\n",
    );
    assert!(has(&file, SymbolKind::Method, "after"));
    assert_eq!(calls(&file), ["check"]);
}

#[test]
fn a_call_named_get_after_a_delegate() {
    let file = parse(
        "fun app() {\n  val service by inject<Service>()\n  get(\"/a\") { service.run() }\n}\n",
    );
    assert_eq!(calls(&file), ["inject", "get", "run"]);
}

#[test]
fn multi_dollar_strings() {
    let file = parse(
        "val a = $$\"run$default ${raw}\"\nval b = $$\"\"\"{\"$id\": \"$${name()}\"}\"\"\"\nfun name() = \"n\"\n",
    );
    assert_eq!(calls(&file), ["name"]);
}

#[test]
fn file_annotations_on_one_line() {
    let file = parse("@file:JvmMultifileClass @file:JvmName(\"FlowKt\")\npackage p\nfun f() {}\n");
    assert!(has(&file, SymbolKind::Module, "p"));
}

#[test]
fn when_guards_keep_their_calls() {
    let file = parse(
        "fun f(a: A) = when (a) {\n  is A.B if ok(a.n) -> 1\n  else if other() -> 2\n  else -> if (last()) 3 else 4\n}\n",
    );
    assert_eq!(calls(&file), ["ok", "other", "last"]);
}

#[test]
fn context_parameters_and_leading_references() {
    let file = parse(
        "context(log: Log)\nfun g() {}\nfun f() {\n  fun local() {}\n  ::local.start(1)\n}\n",
    );
    assert!(has(&file, SymbolKind::Function, "g"));
    assert_eq!(calls(&file), ["start"]);
}

#[test]
fn text_in_strings_and_comments_is_left_alone() {
    let source = "/* `a[ ]` /* nested if x -> */ */\nval s = \"a final = suspend { } text ${m[\"k\"]}\" // x[1,]\nvar final = 1\nval t = !final\n";
    let file = parse(source);
    assert!(file.literals.iter().any(|l| l.text.contains("suspend { }")));
}

#[test]
fn broken_files_stay_rejected() {
    for source in [
        "fun f( {\n",
        "class A { fun g() = \n  final. }\n",
        "val a = $$\"open\n",
        "val a = \"${\"${\n",
        "context(",
        "@file:A @file:B(",
        "@",
        "'",
        "`",
        "$$\"\"\"$$$",
    ] {
        let parsed = KotlinParser.parse(&SourceFile {
            relative_path: "src/A.kt".to_string(),
            contents: source.to_string(),
        });
        assert!(parsed.is_err(), "accepted {source:?}");
    }
}

#[test]
fn duplicate_analysis_reads_them_too() {
    let file = KotlinTokenSource
        .tokenize(
            "A.kt",
            "fun f(final: Int): Int { return if (final > 1) 2 else 3 }\nval x = !final\n",
        )
        .unwrap();
    assert_eq!(file.callables.iter().count(), 1);
}
