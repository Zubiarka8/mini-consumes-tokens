//! `test("…", f)` and `it("…", f)` declare a test that owns its calls, so
//! the tests of a function are found through them.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use mct_core::{JoinKind, LanguageParser, SourceFile};
use mct_index::{QueryScope, TestEvidence};
use mct_lang_js_ts::JsTsParser;

/// The names of the tests `contents` declares.
fn declared(contents: &str) -> Vec<String> {
    let parsed = JsTsParser
        .parse(&SourceFile {
            relative_path: "a.test.ts".to_string(),
            contents: contents.to_string(),
        })
        .unwrap();
    parsed
        .join_points
        .iter()
        .filter(|p| p.kind == JoinKind::Test)
        .map(|p| parsed.symbols[p.symbol as usize].name.clone())
        .collect()
}

#[test]
fn a_titled_callback_of_a_runner_is_a_test() {
    assert_eq!(
        declared(
            "import { it } from 'vitest';\n\
             describe('sum', () => {\n  it('adds', () => {});\n  it.only(\"adds  two\", async function () {});\n});\n\
             test(`adds ${n}`, { timeout: 5 }, () => {});\n\
             test.each([[1, 2]])('adds %i', (a, b) => {});\n",
        ),
        ["it adds", "it adds two", "test adds ${n}", "test adds %i"]
    );
}

#[test]
fn other_calls_declare_no_test() {
    let none: Vec<String> = Vec::new();
    for source in [
        "test.describe('group', () => {});",
        "test.beforeEach(() => {});",
        "it('is pending');",
        "it(name, () => {});",
        "test('by name', check);",
        "it('wrapped', wrap(() => {}));",
        "pattern.test('x', () => {});",
        "function test(name, f) { f(); }\ntest('mine', () => {});",
    ] {
        assert_eq!(declared(source), none, "{source}");
    }
}

#[test]
fn the_tests_of_a_function_are_found_through_their_callbacks() {
    let root = std::env::temp_dir().join(format!("mct-lang-js-ts-tests-{}", std::process::id()));
    std::fs::create_dir_all(root.join("spec")).unwrap();
    std::fs::write(root.join("sum.js"), "export function add(a, b) {}\n").unwrap();
    // A test titled like the function is no candidate for its calls.
    std::fs::write(
        root.join("spec/sum.js"),
        "import { add } from '../sum.js';\ndescribe('sum', () => {\n  it('add', () => { add(1, 2); });\n});\n",
    )
    .unwrap();
    let index = mct_corpus::open_fixture_indexed(&root, Arc::new(JsTsParser));
    let page = index
        .affected_test_page("add", 1, (10, 0), QueryScope::default())
        .unwrap();
    let tests: Vec<_> = page
        .hits
        .iter()
        .map(|h| (h.from_symbol.as_str(), h.line, h.test.clone()))
        .collect();
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(
        tests,
        [(
            "it add",
            3,
            Some(TestEvidence::Declared("it()".to_string()))
        )]
    );
}
