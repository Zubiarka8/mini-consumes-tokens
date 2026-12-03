//! String literals worth an exact-text search: each string the shared prose
//! filter keeps, on the line its text starts on. Escapes are resolved, and
//! each piece of a concatenation (`"a" "b"`) is its own literal. An
//! `#include` path is no message and never passes the filter.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use mct_index::QueryScope;
use mct_lang_c::CParser;

const SOURCE: &str = r#"#include "db/client.h"

void connect(const char *url) {
    log_line("first line\nsecond \"quoted\" line");
    fail("Error de conexión con la BD: %s", url);
    puts("Usage: tool [options]\n"
         "Reads the whole input file");
}
"#;

#[test]
fn prose_strings_are_literals() {
    let parsed = mct_corpus::parse_source(&CParser, "src/db.c", "C", SOURCE);
    let literals: Vec<(&str, u32)> = parsed
        .literals
        .iter()
        .map(|l| (l.text.as_str(), l.line))
        .collect();
    assert_eq!(
        literals,
        [
            ("first line second \"quoted\" line", 4),
            ("Error de conexión con la BD: %s", 5),
            ("Usage: tool [options]", 6),
            ("Reads the whole input file", 7),
        ]
    );
}

#[test]
fn an_exact_phrase_finds_the_literal_and_its_function() {
    let root = std::env::temp_dir().join(format!("mct-c-literals-{}", std::process::id()));
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/db.c"), SOURCE).unwrap();
    let index = mct_corpus::open_fixture_indexed(&root, Arc::new(CParser));
    let hits: Vec<String> = index
        .search_literals("conexión con la BD", QueryScope::default())
        .unwrap()
        .into_iter()
        .map(|h| format!("{}:{} {:?}", h.relative_path, h.line, h.symbol))
        .collect();
    std::fs::remove_dir_all(root).unwrap();
    assert_eq!(hits, ["src/db.c:5 Some((\"connect\", \"function\"))"]);
}
