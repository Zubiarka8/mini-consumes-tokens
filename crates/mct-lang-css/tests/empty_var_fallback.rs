//! `var(--a,)` is valid CSS: "a bare comma, with nothing following it, must
//! be treated as valid in var(), indicating an empty fallback value" (CSS
//! Custom Properties Level 1). Tailwind 4 emits it (`.tabular-nums` in the
//! dashboard's committed `review.css`), but the pinned grammar rejects the
//! comma and the whole file was dropped. The parser masks such a value
//! (`src/repair.rs`) and parses again.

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
fn an_invalid_value_costs_its_declaration_not_the_file() {
    // CSS drops a declaration it cannot read and keeps the rest of the sheet.
    for value in [
        "rgb(1,)",
        "calc(1px,)",
        "var(--x,,)",
        "var(--x,/* c */,)",
        "rgb(1,/* c */)",
    ] {
        let parsed = parse(&format!(".a{{color:{value}}}\n.next{{}}\n")).unwrap();
        assert!(
            parsed.symbols.iter().any(|s| s.name == ".next"),
            "{value}: .next missing"
        );
    }
    assert!(parse(".a{color:var(--x,)\n").is_err());
}
