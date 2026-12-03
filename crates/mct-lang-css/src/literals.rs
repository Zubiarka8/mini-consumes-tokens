//! Generated text for exact-text search: each `content: "…"` string, the
//! one CSS value a reader sees, through the shared prose filter. Other
//! strings (`font-family`, `@import`, attribute selectors) are names.

use mct_core::StringLiteral;
use mct_tree_sitter::{LiteralGrammar, StringStyle};
use tree_sitter::Node;

const GRAMMAR: LiteralGrammar = LiteralGrammar {
    strings: &["string_value"],
    fragments: &["string_content"],
    escapes: &["escape_sequence"],
    holes: &[],
    concatenations: &[],
    statements: &[],
    opaque: &[],
    dollar_names: false,
};

/// Every literal of the file under `root`, in source order.
pub(crate) fn collect(root: Node, source: &str) -> Vec<StringLiteral> {
    mct_tree_sitter::collect_literals(root, source, &GRAMMAR, |string| {
        let declaration = string.parent()?;
        let property = declaration
            .named_child(0)
            .filter(|p| p.kind() == "property_name")?
            .utf8_text(source.as_bytes())
            .ok()?;
        (declaration.kind() == "declaration" && property.eq_ignore_ascii_case("content")).then_some(
            StringStyle {
                css_escapes: true,
                ..StringStyle::default()
            },
        )
    })
}
