//! String literals for exact-text search: each single-line, multi-line
//! (`"""…"""`) or raw (`#"…"#`) string, through the shared prose filter.
//! An interpolation (`\(x)`) ends a literal. A raw string keeps its
//! backslashes.

use mct_core::StringLiteral;
use mct_tree_sitter::{LiteralGrammar, StringStyle};
use tree_sitter::Node;

const GRAMMAR: LiteralGrammar = LiteralGrammar {
    strings: &[
        "line_string_literal",
        "multi_line_string_literal",
        "raw_string_literal",
    ],
    fragments: &[
        "line_str_text",
        "multi_line_str_text",
        "raw_str_part",
        "raw_str_end_part",
    ],
    escapes: &["str_escaped_char"],
    holes: &["interpolated_expression", "raw_str_interpolation"],
    concatenations: &[],
    statements: &[],
    opaque: &[],
    dollar_names: false,
};

/// Every literal of the file under `root`, in source order.
pub(crate) fn collect(root: Node, source: &str) -> Vec<StringLiteral> {
    mct_tree_sitter::collect_literals(root, source, &GRAMMAR, |string| {
        let raw = string.kind() == "raw_string_literal";
        Some(StringStyle {
            raw,
            hash_delimited: raw,
            ..StringStyle::default()
        })
    })
}
