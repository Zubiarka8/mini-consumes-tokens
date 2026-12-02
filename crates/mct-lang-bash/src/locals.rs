//! The local variables of a shell function: the names its `local`,
//! `declare` and `typeset` commands declare, unless `-g` makes them global.
//! A plain assignment, a `for` variable or a `read` target inside a
//! function sets a global, as do `export` and `readonly`, so none of those
//! is a local.

use mct_tree_sitter::LocalGrammar;
use tree_sitter::Node;

pub(crate) const GRAMMAR: LocalGrammar = LocalGrammar {
    opens_scope: |node| node.kind() == "function_definition",
    names,
};

fn names<'t>(node: Node<'t>, source: &str, out: &mut Vec<Node<'t>>) {
    if node.kind() != "declaration_command" {
        return;
    }
    let text = |n: Node| n.utf8_text(source.as_bytes()).unwrap_or_default();
    let keyword = node.child(0).map(text);
    if !matches!(keyword, Some("local" | "declare" | "typeset")) {
        return;
    }
    let mut cursor = node.walk();
    let parts: Vec<Node<'t>> = node.named_children(&mut cursor).collect();
    let global = parts.iter().any(|p| {
        let flag = text(*p);
        p.kind() == "word" && flag.starts_with('-') && flag.contains('g')
    });
    if global {
        return;
    }
    for part in parts {
        match part.kind() {
            "variable_name" => out.push(part),
            "variable_assignment" => out.extend(part.child_by_field_name("name")),
            _ => {}
        }
    }
}
