//! Text a user sees, for exact-text search, through the shared prose
//! filter: each run of an element's own text, and the value of a UI text
//! attribute (`Text`, `Content`, `Header`, `ToolTip`, `Title`, …). A markup
//! extension (`{Binding Name}`) is no text. Character references read as
//! their character.

use mct_core::StringLiteral;
use mct_tree_sitter::{LiteralGrammar, StringStyle};
use tree_sitter::Node;

const GRAMMAR: LiteralGrammar = LiteralGrammar {
    strings: &["content", "AttValue"],
    fragments: &["CharData"],
    escapes: &["EntityRef", "CharRef"],
    holes: &["element", "Comment", "PI", "CDSect"],
    concatenations: &[],
    statements: &[],
    opaque: &["AttValue"],
    dollar_names: false,
};

/// Attributes whose value is text for a user.
const TEXT_ATTRIBUTES: &[&str] = &[
    "Text",
    "Content",
    "Header",
    "ToolTip",
    "Title",
    "PlaceholderText",
    "Description",
    "Label",
    "AutomationProperties.Name",
    "AutomationProperties.HelpText",
];

/// Every literal of the file under `root`, in source order.
pub(crate) fn collect(root: Node, source: &str) -> Vec<StringLiteral> {
    let markup = StringStyle {
        markup: true,
        ..StringStyle::default()
    };
    mct_tree_sitter::collect_literals(root, source, &GRAMMAR, |string| {
        if string.kind() == "content" {
            return Some(markup);
        }
        let value = string.utf8_text(source.as_bytes()).ok()?;
        let name = string
            .parent()
            .and_then(|attribute| attribute.named_child(0))
            .and_then(|name| name.utf8_text(source.as_bytes()).ok())?;
        let binding = value.get(1..).unwrap_or_default().starts_with('{');
        (TEXT_ATTRIBUTES.contains(&name) && !binding).then_some(markup)
    })
}
