//! String literals for exact-text search: `"…"` and `'…'` text, and raw
//! `r"(…)"` strings with their backslashes kept. A package or file named
//! by `library`, `require` or `source` is not a message, so it is skipped.

use mct_core::StringLiteral;
use mct_tree_sitter::{LiteralGrammar, StringStyle};
use tree_sitter::Node;

const GRAMMAR: LiteralGrammar = LiteralGrammar {
    strings: &["string"],
    fragments: &["string_content"],
    escapes: &["escape_sequence"],
    holes: &[],
    concatenations: &[],
    statements: &[],
    opaque: &[],
    dollar_names: false,
};

/// Calls whose string argument names a package or a file.
const LOADERS: &[&str] = &[
    "library",
    "require",
    "requireNamespace",
    "loadNamespace",
    "source",
    "sys.source",
];

pub(crate) fn collect(root: Node, source: &str) -> Vec<StringLiteral> {
    mct_tree_sitter::collect_literals(root, source, &GRAMMAR, |string| {
        if loader_argument(string, source) {
            return None;
        }
        let raw = string
            .utf8_text(source.as_bytes())
            .is_ok_and(|text| text.starts_with(['r', 'R']));
        Some(StringStyle {
            raw,
            ..StringStyle::default()
        })
    })
}

/// `string` is an argument of `library(…)`, `source(…)` or the like.
fn loader_argument(string: Node, source: &str) -> bool {
    let call = string
        .parent()
        .filter(|p| p.kind() == "argument")
        .and_then(|argument| argument.parent())
        .and_then(|arguments| arguments.parent())
        .filter(|call| call.kind() == "call");
    call.and_then(|call| call.child_by_field_name("function"))
        .and_then(|function| function.utf8_text(source.as_bytes()).ok())
        .is_some_and(|name| LOADERS.contains(&name))
}
