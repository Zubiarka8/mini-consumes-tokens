//! Visible text for exact-text search, through the shared prose filter:
//! each run of an element's own text (a child element ends it, so
//! `Click <b>here</b> now` is three runs), and the value of an attribute a
//! reader sees (`title`, `alt`, `placeholder`, `aria-label`). Character
//! references read as their character. Script and style bodies are code,
//! not text.

use mct_core::StringLiteral;
use mct_tree_sitter::{LiteralGrammar, StringStyle};
use tree_sitter::Node;

const GRAMMAR: LiteralGrammar = LiteralGrammar {
    strings: &["element", "quoted_attribute_value"],
    fragments: &["text", "attribute_value"],
    escapes: &["entity"],
    holes: &["element", "script_element", "style_element"],
    concatenations: &[],
    statements: &[],
    opaque: &[],
    dollar_names: false,
};

/// Attributes whose value is text for a reader, not a key or a URL.
const PROSE_ATTRIBUTES: &[&str] = &[
    "title",
    "alt",
    "placeholder",
    "aria-label",
    "aria-description",
    "label",
];

/// Every literal of the file under `root`, in source order.
pub(crate) fn collect(root: Node, source: &str) -> Vec<StringLiteral> {
    let markup = StringStyle {
        markup: true,
        ..StringStyle::default()
    };
    mct_tree_sitter::collect_literals(root, source, &GRAMMAR, |string| {
        if string.kind() == "element" {
            return Some(markup);
        }
        let name = string
            .parent()
            .and_then(|attribute| attribute.named_child(0))
            .and_then(|name| name.utf8_text(source.as_bytes()).ok())?;
        PROSE_ATTRIBUTES
            .iter()
            .any(|prose| prose.eq_ignore_ascii_case(name))
            .then_some(markup)
    })
}
