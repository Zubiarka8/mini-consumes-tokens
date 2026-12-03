//! String literals worth an exact-text search: each C string (`"…"`) or
//! Objective-C string (`@"…"`) the shared prose filter keeps, on the line
//! its text starts on. Escapes are resolved. An `#import` path is no
//! message and never passes the filter.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use mct_index::QueryScope;
use mct_lang_objc::ObjcParser;

const SOURCE: &str = r#"#import "Client.h"

@implementation Db
- (void)connect:(NSString *)url {
    NSLog(@"Error de conexión con la BD: %@", url);
    const char *usage = "Usage: tool \"quoted\" path";
}
@end
"#;

#[test]
fn prose_strings_are_literals() {
    let parsed = mct_corpus::parse_source(&ObjcParser, "src/Db.m", "Objective-C", SOURCE);
    let literals: Vec<(&str, u32)> = parsed
        .literals
        .iter()
        .map(|l| (l.text.as_str(), l.line))
        .collect();
    assert_eq!(
        literals,
        [
            ("Error de conexión con la BD: %@", 5),
            ("Usage: tool \"quoted\" path", 6),
        ]
    );
}

#[test]
fn an_exact_phrase_finds_the_literal_and_its_function() {
    let root = std::env::temp_dir().join(format!("mct-objc-literals-{}", std::process::id()));
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/Db.m"), SOURCE).unwrap();
    let index = mct_corpus::open_fixture_indexed(&root, Arc::new(ObjcParser));
    let hits: Vec<String> = index
        .search_literals("conexión con la BD", QueryScope::default())
        .unwrap()
        .into_iter()
        .map(|h| format!("{}:{} {:?}", h.relative_path, h.line, h.symbol))
        .collect();
    std::fs::remove_dir_all(root).unwrap();
    assert_eq!(hits, ["src/Db.m:5 Some((\"connect:\", \"method\"))"]);
}
