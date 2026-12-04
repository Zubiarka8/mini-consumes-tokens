//! String literals for exact-text search: `"…"` and `'…'` strings and
//! heredocs. An `#{…}` interpolation ends a literal; `'…'` keeps its
//! backslashes as written.

use mct_core::StringLiteral;
use mct_tree_sitter::{LiteralGrammar, StringStyle};
use tree_sitter::Node;

const GRAMMAR: LiteralGrammar = LiteralGrammar {
    strings: &["string", "heredoc_body"],
    fragments: &["string_content", "heredoc_content"],
    escapes: &["escape_sequence"],
    holes: &["interpolation"],
    concatenations: &["chained_string"],
    statements: &[],
    opaque: &[],
    dollar_names: false,
};

pub(crate) fn collect(root: Node, source: &str) -> Vec<StringLiteral> {
    mct_tree_sitter::collect_literals(root, source, &GRAMMAR, |string| {
        let single_quoted = source
            .get(string.start_byte()..)
            .is_some_and(|text| text.starts_with('\''));
        Some(StringStyle {
            raw: single_quoted,
            ..StringStyle::default()
        })
    })
}
