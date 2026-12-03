//! The local variables of a func, initializer, deinitializer or subscript:
//! what its `let`/`var` declarations (tuple patterns included), `for`
//! loops, `if let`/`guard let`/`while let` bindings and `catch let`
//! clauses bind. A closure or nested func has no symbol: its locals are the
//! enclosing one's, as its calls are. A local type's members are not.

use mct_core::MAX_TRAVERSAL_DEPTH;
use mct_tree_sitter::LocalGrammar;
use tree_sitter::Node;

pub(crate) const GRAMMAR: LocalGrammar = LocalGrammar { opens_scope, names };

fn opens_scope(node: Node) -> bool {
    matches!(node.kind(), "class_declaration" | "protocol_declaration")
}

fn names<'t>(node: Node<'t>, _: &str, out: &mut Vec<Node<'t>>) {
    let field = match node.kind() {
        "property_declaration" => "name",
        "for_statement" => "item",
        "catch_block" => "error",
        "if_statement" | "guard_statement" | "while_statement" => {
            let mut cursor = node.walk();
            out.extend(node.children_by_field_name("bound_identifier", &mut cursor));
            return;
        }
        _ => return,
    };
    let mut cursor = node.walk();
    for pattern in node.children_by_field_name(field, &mut cursor) {
        pattern_names(pattern, out, 0);
    }
}

/// The names a pattern binds: `x`, `(a, b)`, `let e`.
fn pattern_names<'t>(pattern: Node<'t>, out: &mut Vec<Node<'t>>, depth: u32) {
    if depth >= MAX_TRAVERSAL_DEPTH {
        return;
    }
    match pattern.kind() {
        "simple_identifier" => out.push(pattern),
        "pattern" => {
            if let Some(name) = pattern.child_by_field_name("bound_identifier") {
                out.push(name);
                return;
            }
            let mut cursor = pattern.walk();
            for child in pattern.named_children(&mut cursor) {
                pattern_names(child, out, depth + 1);
            }
        }
        _ => {}
    }
}
