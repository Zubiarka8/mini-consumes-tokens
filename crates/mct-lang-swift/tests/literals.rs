//! String literals worth an exact-text search: each single-line, multi-line
//! (`"""…"""`) or raw (`#"…"#`) string the shared prose filter keeps, on the
//! line its text starts on. An interpolation (`\\(x)`) ends a literal, and a raw
//! string keeps its backslashes.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use mct_index::QueryScope;
use mct_lang_swift::SwiftParser;

const SOURCE: &str = r##"import Foundation

func connect(url: String) {
    print("Error de conexión con la BD: \(url), retry later")
    let usage = """
        Usage: tool [options]
        Reads the whole input file
        """
    let pattern = #"Matches C:\path\to\file exactly"#
    let tagged = #"Raw tagged value \#(url) and its \d suffix"#
    let quotes = #"Keep the last two quotes """#
}
"##;

#[test]
fn prose_strings_are_literals() {
    let parsed = mct_corpus::parse_source(&SwiftParser, "src/Db.swift", "Swift", SOURCE);
    let literals: Vec<(&str, u32)> = parsed
        .literals
        .iter()
        .map(|l| (l.text.as_str(), l.line))
        .collect();
    assert_eq!(
        literals,
        [
            ("Error de conexión con la BD:", 4),
            (", retry later", 4),
            ("Usage: tool [options] Reads the whole input file", 6),
            ("Matches C:\\path\\to\\file exactly", 9),
            ("Raw tagged value", 10),
            ("and its \\d suffix", 10),
            (r#"Keep the last two quotes """#, 11),
        ]
    );
}

#[test]
fn an_exact_phrase_finds_the_literal_and_its_function() {
    let root = std::env::temp_dir().join(format!("mct-swift-literals-{}", std::process::id()));
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/Db.swift"), SOURCE).unwrap();
    let index = mct_corpus::open_fixture_indexed(&root, Arc::new(SwiftParser));
    let hits: Vec<String> = index
        .search_literals("conexión con la BD", QueryScope::default())
        .unwrap()
        .into_iter()
        .map(|h| format!("{}:{} {:?}", h.relative_path, h.line, h.symbol))
        .collect();
    std::fs::remove_dir_all(root).unwrap();
    assert_eq!(hits, ["src/Db.swift:4 Some((\"connect\", \"function\"))"]);
}
