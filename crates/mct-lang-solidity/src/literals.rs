//! String literals for exact-text search: `"…"`, `'…'` and `unicode"…"`
//! text. Each part of `"a" "b"` is read on its own. An import path is not a
//! message, so it is skipped.

use mct_core::StringLiteral;
use mct_tree_sitter::{LiteralGrammar, StringStyle};
use tree_sitter::Node;

const GRAMMAR: LiteralGrammar = LiteralGrammar {
    strings: &["string", "unicode_string_literal"],
    fragments: &[],
    escapes: &[],
    holes: &[],
    concatenations: &["string_literal"],
    statements: &[],
    // The grammar lexes a string as one leaf, quotes included.
    opaque: &["string", "unicode_string_literal"],
    dollar_names: false,
};

pub(crate) fn collect(root: Node, source: &str) -> Vec<StringLiteral> {
    mct_tree_sitter::collect_literals(root, source, &GRAMMAR, |string| {
        let in_import = string
            .parent()
            .is_some_and(|parent| parent.kind() == "import_directive");
        (!in_import).then(StringStyle::default)
    })
}
