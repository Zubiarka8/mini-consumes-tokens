//! Literals worth an exact-text search: each `content: "…"`
//! string, the one CSS value a reader sees. Font names, imports and
//! attribute selectors are names, not text.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use mct_index::QueryScope;
use mct_lang_css::CssParser;

const SOURCE: &str = r#"@import "theme/base.css";

.empty-state::before {
  content: "Nothing to show here yet";
  font-family: "Open Sans", sans-serif;
}

a[title="Open the menu"]::after {
  CONTENT: "Opens in a \"new\" tab";
  content: "Press \41  to continue";
}
"#;

#[test]
fn visible_text_is_literals() {
    let parsed = mct_corpus::parse_source(&CssParser, "src/notes.css", "CSS", SOURCE);
    let literals: Vec<(&str, u32)> = parsed
        .literals
        .iter()
        .map(|l| (l.text.as_str(), l.line))
        .collect();
    assert_eq!(
        literals,
        [
            ("Nothing to show here yet", 4),
            ("Opens in a \"new\" tab", 9),
            ("Press A to continue", 10),
        ]
    );
}

#[test]
fn an_exact_phrase_finds_the_text() {
    let root = std::env::temp_dir().join(format!("mct-css-literals-{}", std::process::id()));
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/notes.css"), SOURCE).unwrap();
    let index = mct_corpus::open_fixture_indexed(&root, Arc::new(CssParser));
    let hits: Vec<String> = index
        .search_literals("Nothing to show here", QueryScope::default())
        .unwrap()
        .into_iter()
        .map(|h| format!("{}:{} {:?}", h.relative_path, h.line, h.symbol))
        .collect();
    std::fs::remove_dir_all(root).unwrap();
    assert_eq!(
        hits,
        ["src/notes.css:4 Some((\".empty-state::before\", \"rule\"))"]
    );
}
