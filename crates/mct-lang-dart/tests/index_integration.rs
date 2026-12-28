//! Runs the real `mct-index` pipeline (LanguageRegistry -> reindex ->
//! find_symbol / find_calls / find_callers / find_references) over a small
//! multi-file Dart project, with only `DartParser` registered.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content (see crates/mct-lang-dart/src/ for that policy).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::sync::Arc;

use mct_index::Index;
use mct_lang_dart::DartParser;

fn open_indexed() -> Index {
    mct_corpus::open_indexed(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/shop"),
        Arc::new(DartParser),
        3,
        "main.dart, lib/cart.dart and lib/logger.dart should parse cleanly",
    )
}

#[test]
fn find_symbol_locates_classes_and_methods_across_files() {
    let index = open_indexed();

    // The class and its unnamed constructor, a method of the same name.
    let cart = index.find_symbol("Cart").unwrap();
    let mut found: Vec<_> = cart
        .iter()
        .map(|s| {
            (
                s.relative_path.as_str(),
                s.kind.as_str(),
                s.parent.as_deref(),
            )
        })
        .collect();
    found.sort();
    assert_eq!(
        found,
        [
            ("lib/cart.dart", "class", None),
            ("lib/cart.dart", "method", Some("Cart")),
        ]
    );
    assert!(cart.iter().all(|s| s.language == "dart"));

    let log = index.find_symbol("log").unwrap();
    assert_eq!(log.len(), 1, "{log:?}");
    assert_eq!(log[0].relative_path, "lib/logger.dart");
    assert_eq!(log[0].kind, "method");
    assert_eq!(log[0].parent.as_deref(), Some("Logger"));
}

#[test]
fn find_callers_reaches_call_sites_in_other_files() {
    let index = open_indexed();

    let mut callers: Vec<_> = index
        .find_callers("log")
        .unwrap()
        .into_iter()
        .map(|r| (r.relative_path, r.from_symbol))
        .collect();
    callers.sort();
    assert_eq!(
        callers,
        [
            ("lib/cart.dart".to_string(), "add".to_string()),
            ("lib/cart.dart".to_string(), "remove".to_string()),
            ("lib/logger.dart".to_string(), "warn".to_string()),
        ]
    );
}

#[test]
fn find_calls_lists_what_a_function_calls() {
    let index = open_indexed();

    let calls: Vec<_> = index
        .find_calls("checkout")
        .unwrap()
        .into_iter()
        .map(|r| r.to_name)
        .collect();
    assert!(calls.contains(&"Cart".to_string()), "got: {calls:?}");
    assert!(calls.contains(&"add".to_string()), "got: {calls:?}");
}

#[test]
fn import_is_a_reference_to_the_module() {
    let index = open_indexed();

    let imports: Vec<_> = index
        .find_references("cart")
        .unwrap()
        .into_iter()
        .filter(|r| r.kind == "imports")
        .map(|r| r.relative_path)
        .collect();
    assert_eq!(imports, ["main.dart"]);
}

/// Indexes `files` in a temporary project.
fn index_of(files: &[(&str, &str)]) -> (tempfile::TempDir, Index) {
    let dir = tempfile::tempdir().unwrap();
    for (path, text) in files {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let index =
        mct_corpus::open_indexed(dir.path(), Arc::new(DartParser), files.len(), "all parse");
    (dir, index)
}

fn page(index: &Index, name: &str, direction: mct_index::RelationDirection) -> Vec<String> {
    let scope = mct_index::QueryScope::default();
    let page = index
        .relation_page(name, direction, 1, (50, 0), scope)
        .unwrap();
    let mut found: Vec<String> = page
        .hits
        .into_iter()
        .map(|h| format!("{} {:?}", h.from_symbol, h.resolution))
        .collect();
    found.sort();
    found
}

const SHAPES: &str = "\
class Circle { Circle(int r); Circle.unit() { same(1); } static void draw() {} }
class Square { Square.unit(); }
void tearOff(int x) {}
T same<T>(T x) => x;
";

#[test]
fn a_qualified_name_finds_the_calls_of_that_type_only() {
    use mct_index::RelationDirection::{Callers, Calls, References};
    let (_dir, index) = index_of(&[
        ("lib/shapes.dart", SHAPES),
        (
            "lib/main.dart",
            "import 'shapes.dart';\nvoid a() { Circle.unit(); }\nvoid b() { const Square.unit(); }\n\
             void c() { Circle.draw(); }\nvoid d() { Circle(1); }\nvoid e() { same<int>(1); [1].forEach(tearOff); }\n\
             void f(Circle c) {}\n",
        ),
    ]);
    assert_eq!(page(&index, "Circle.unit", Callers), ["a Resolved"]);
    assert_eq!(page(&index, "Square.unit", Callers), ["b Resolved"]);
    assert_eq!(page(&index, "unit", Callers), ["a Resolved", "b Resolved"]);
    assert_eq!(page(&index, "Circle.draw", Callers), ["c Resolved"]);
    assert_eq!(page(&index, "Circle", Callers), ["d Resolved"]);
    assert_eq!(
        page(&index, "same", Callers),
        ["e Resolved", "unit Resolved"]
    );
    assert_eq!(page(&index, "tearOff", References), ["e Resolved"]);
    assert_eq!(
        page(&index, "Circle", References),
        ["a Resolved", "c Resolved", "d Resolved", "f Resolved"]
    );
    assert!(page(&index, "Circle.nothing", Callers).is_empty());
    assert_eq!(page(&index, "Circle.unit", Calls), ["unit Resolved"]);
    assert!(page(&index, "Square.unit", Calls).is_empty());
    let unit = index.find_symbol("Circle.unit").unwrap();
    assert_eq!((unit.len(), unit[0].line), (1, 1));
    assert!(index.find_symbol("Circle.nothing").unwrap().is_empty());
}

#[test]
fn dead_code_counts_generic_calls_tear_offs_and_types() {
    let (_dir, index) = index_of(&[
        ("lib/shapes.dart", SHAPES),
        ("lib/unused.dart", "class Lonely {}\nvoid alone() {}\n"),
        (
            "lib/main.dart",
            "void main() { same<int>(1); [1].forEach(tearOff); Circle? c; Square.unit; }\n",
        ),
    ]);
    let mut dead: Vec<String> = mct_index::find_dead_code_candidates(&index, None, None)
        .unwrap()
        .into_iter()
        .map(|s| s.name)
        .collect();
    dead.sort();
    assert_eq!(dead, ["Lonely", "alone"]);
}
