//! Literals worth an exact-text search: each run of an element's
//! own text and each CDATA section, with character references decoded.
//! Attribute values are data, not text.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use mct_index::QueryScope;
use mct_lang_xml::XmlParser;

const SOURCE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<messages>
  <message key="db.unreachable" level="error">Unable to reach the database &lt;primary&gt;</message>
  <!-- a comment is not text -->
  <message key="help"><![CDATA[Run the tool with --help for usage]]></message>
  <version>1.2.3</version>
</messages>
"#;

#[test]
fn visible_text_is_literals() {
    let parsed = mct_corpus::parse_source(&XmlParser, "src/messages.xml", "XML", SOURCE);
    let literals: Vec<(&str, u32)> = parsed
        .literals
        .iter()
        .map(|l| (l.text.as_str(), l.line))
        .collect();
    assert_eq!(
        literals,
        [
            ("Unable to reach the database <primary>", 3),
            ("Run the tool with --help for usage", 5),
        ]
    );
}

#[test]
fn an_exact_phrase_finds_the_text() {
    let root = std::env::temp_dir().join(format!("mct-xml-literals-{}", std::process::id()));
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/messages.xml"), SOURCE).unwrap();
    let index = mct_corpus::open_fixture_indexed(&root, Arc::new(XmlParser));
    let hits: Vec<String> = index
        .search_literals("reach the database <primary>", QueryScope::default())
        .unwrap()
        .into_iter()
        .map(|h| format!("{}:{} {:?}", h.relative_path, h.line, h.symbol))
        .collect();
    std::fs::remove_dir_all(root).unwrap();
    assert_eq!(
        hits,
        ["src/messages.xml:3 Some((\"messages\", \"module\"))"]
    );
}
