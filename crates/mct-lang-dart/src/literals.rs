//! String literals for exact-text search: single-, double- and
//! triple-quoted strings. A `$name` or `${…}` interpolation ends a literal;
//! a raw `r'…'` string keeps its backslashes.

use mct_core::StringLiteral;
use mct_tree_sitter::{LiteralGrammar, StringStyle};
use tree_sitter::Node;

const GRAMMAR: LiteralGrammar = LiteralGrammar {
    strings: &[
        "string_literal_single_quotes",
        "string_literal_double_quotes",
        "string_literal_single_quotes_multiple",
        "string_literal_double_quotes_multiple",
        "raw_string_literal_single_quotes",
        "raw_string_literal_double_quotes",
        "raw_string_literal_single_quotes_multiple",
        "raw_string_literal_double_quotes_multiple",
    ],
    fragments: &[
        "template_chars_single",
        "template_chars_double",
        "template_chars_single_single",
        "template_chars_double_single",
        "template_chars_raw_slash",
    ],
    escapes: &["escape_sequence"],
    holes: &["template_substitution"],
    // `'a' 'b'` is one `string_literal` holding both parts.
    concatenations: &["string_literal"],
    statements: &[],
    opaque: &[],
    dollar_names: false,
};

pub(crate) fn collect(root: Node, source: &str) -> Vec<StringLiteral> {
    mct_tree_sitter::collect_literals(root, source, &GRAMMAR, |string| {
        Some(StringStyle {
            raw: string.kind().starts_with("raw_"),
            ..StringStyle::default()
        })
    })
}
