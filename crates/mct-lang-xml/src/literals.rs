//! Element text for exact-text search, through the shared prose filter:
//! each run of an element's own text (a child element, comment or
//! processing instruction ends it) and each CDATA section. Character
//! references in element text read as their character. Attribute values
//! are data, not text.

use mct_core::StringLiteral;
use mct_tree_sitter::{LiteralGrammar, StringStyle};
use tree_sitter::Node;

const GRAMMAR: LiteralGrammar = LiteralGrammar {
    strings: &["content", "CDSect"],
    fragments: &["CharData", "CData"],
    escapes: &["EntityRef", "CharRef"],
    holes: &["element", "Comment", "PI", "CDSect"],
    concatenations: &[],
    statements: &[],
    opaque: &[],
    dollar_names: false,
};

/// Every literal of the file under `root`, in source order.
pub(crate) fn collect(root: Node, source: &str) -> Vec<StringLiteral> {
    mct_tree_sitter::collect_literals(root, source, &GRAMMAR, |string| {
        let cdata = string.kind() == "CDSect";
        Some(StringStyle {
            raw: cdata,
            markup: !cdata,
            ..StringStyle::default()
        })
    })
}
