//! The exported functions of a file, for the frameworks that load some of
//! them by file convention (Next.js, Astro).

use mct_core::{SymbolKind, SymbolRecord};
use tree_sitter::Node;

/// A function or class a top-level `export` statement declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Export<'s> {
    /// `export default …`.
    pub(crate) default: bool,
    pub(crate) name: &'s str,
    /// 1-based line of the declared name.
    pub(crate) line: u32,
}

impl Export<'_> {
    /// The name a framework reads the export by: `default`, or its own.
    pub(crate) fn exported_as(&self) -> &str {
        if self.default {
            "default"
        } else {
            self.name
        }
    }

    /// The top-level symbol the export declares, among `symbols`. A default
    /// export may be a class (`class MyDocument extends Document`); a named
    /// one is always a function.
    pub(crate) fn symbol<'r>(&self, symbols: &'r [SymbolRecord]) -> Option<&'r SymbolRecord> {
        symbols.iter().find(|s| {
            s.parent.is_none()
                && (s.kind == SymbolKind::Function || (self.default && s.kind == SymbolKind::Class))
                && s.name == self.name
                && s.location.line == self.line
        })
    }
}

/// Each function or class the top-level `export` statements of `root` (a
/// `program`) declare. A re-export (`export { GET }`) declares nothing.
pub(crate) fn exports<'s>(root: Node, source: &'s str) -> Vec<Export<'s>> {
    let mut out = Vec::new();
    let mut cursor = root.walk();
    for statement in root.named_children(&mut cursor) {
        if statement.kind() != "export_statement" {
            continue;
        }
        let Some(declaration) = statement.child_by_field_name("declaration") else {
            continue;
        };
        let default = has_default_keyword(statement);
        out.extend(
            declared_names(declaration, source)
                .into_iter()
                .map(|(name, line)| Export {
                    default,
                    name,
                    line,
                }),
        );
    }
    out
}

fn has_default_keyword(statement: Node) -> bool {
    let mut cursor = statement.walk();
    let found = statement
        .children(&mut cursor)
        .any(|child| child.kind() == "default");
    found
}

/// `(name, 1-based line)` of each function or class a declaration
/// declares: a function or class declaration, or a `const` bound to an
/// arrow or function expression.
fn declared_names<'s>(declaration: Node, source: &'s str) -> Vec<(&'s str, u32)> {
    let name_of = |node: Node| {
        source
            .get(node.byte_range())
            .map(|name| (name, node.start_position().row as u32 + 1))
    };
    match declaration.kind() {
        "function_declaration" | "generator_function_declaration" | "class_declaration" => {
            declaration
                .child_by_field_name("name")
                .and_then(name_of)
                .into_iter()
                .collect()
        }
        "lexical_declaration" | "variable_declaration" => {
            let mut cursor = declaration.walk();
            let names = declaration
                .named_children(&mut cursor)
                .filter(|d| d.kind() == "variable_declarator")
                .filter(|d| {
                    d.child_by_field_name("value").is_some_and(|v| {
                        matches!(v.kind(), "arrow_function" | "function_expression")
                    })
                })
                .filter_map(|d| d.child_by_field_name("name"))
                .filter(|n| n.kind() == "identifier")
                .filter_map(name_of)
                .collect();
            names
        }
        _ => Vec::new(),
    }
}
