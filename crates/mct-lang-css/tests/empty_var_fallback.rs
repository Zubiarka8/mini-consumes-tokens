//! `var(--a,)` is valid CSS: "a bare comma, with nothing following it, must
//! be treated as valid in var(), indicating an empty fallback value" (CSS
//! Custom Properties Level 1). Tailwind 4 emits it (`.tabular-nums` in the
//! dashboard's committed `review.css`), but the pinned grammar rejects the
//! comma and the whole file was dropped. The parser reparses with that comma
//! replaced by a space, at the same offset, and keeps the tree only when it
//! is clean.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{LanguageParser, SourceFile, SymbolKind};
use mct_lang_css::CssParser;

fn parse(source: &str) -> Result<mct_core::ParsedFile, mct_core::ParseError> {
    CssParser.parse(&SourceFile {
        relative_path: "styles.css".to_string(),
        contents: source.to_string(),
    })
}

#[test]
fn an_empty_var_fallback_parses() {
    let parsed = parse(
        ".tabular-nums{font-variant-numeric:var(--tw-ordinal,) var(--tw-slashed-zero, ) VAR(--x,\n)}\n.next{color:red}\n",
    )
    .unwrap();
    for name in [".tabular-nums", ".next"] {
        assert!(
            parsed
                .symbols
                .iter()
                .any(|s| s.name == name && s.kind == SymbolKind::Rule),
            "{name} missing"
        );
    }
}

#[test]
fn a_comment_only_var_fallback_parses_at_the_same_offsets() {
    let parsed = parse(
        "a{color:var(--x,/* comment */)}\n.b{color:var(--y, /* c */ )}\n.c{color:var(--z,/*c*/red)}\n",
    )
    .unwrap();
    for (name, line) in [("a", 1), (".b", 2), (".c", 3)] {
        let rule = parsed
            .symbols
            .iter()
            .find(|s| s.name == name && s.kind == SymbolKind::Rule)
            .unwrap_or_else(|| panic!("{name} missing"));
        assert_eq!(rule.location.line, line, "{name}");
    }
}

#[test]
fn an_empty_argument_of_another_function_is_still_rejected() {
    assert!(parse(".a{color:rgb(1,)}\n").is_err());
    assert!(parse(".a{width:calc(1px,)}\n").is_err());
    assert!(parse(".a{color:var(--x,,)}\n").is_err());
    assert!(parse(".a{color:var(--x,)\n").is_err());
    assert!(parse(".a{color:var(--x,/* c */,)}\n").is_err());
    assert!(parse(".a{color:rgb(1,/* c */)}\n").is_err());
}
