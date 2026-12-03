//! The local variables of a C function or an Objective-C method: what its
//! declarations bind (a local prototype like `int f(int);` declares a
//! function, not a variable), plus Objective-C's `for (id x in xs)` and
//! `@catch (NSException *e)`. A block has no symbol: its locals are the
//! function's, as its calls are.

use crate::{declarator_name, is_prototype};
use mct_tree_sitter::LocalGrammar;
use tree_sitter::Node;

pub(crate) const GRAMMAR: LocalGrammar = LocalGrammar {
    opens_scope: |_| false,
    names,
};

fn names<'t>(node: Node<'t>, _: &str, out: &mut Vec<Node<'t>>) {
    match node.kind() {
        "declaration" => {
            let mut cursor = node.walk();
            for declarator in node.children_by_field_name("declarator", &mut cursor) {
                if !is_prototype(declarator) {
                    out.extend(declarator_name(declarator));
                }
            }
        }
        // Objective-C fast enumeration: `type` then the loop variable.
        "for_statement" if node.child_by_field_name("initializer").is_none() => {
            if node.child_by_field_name("type").is_some() {
                let mut cursor = node.walk();
                let variable = node
                    .named_children(&mut cursor)
                    .find(|c| c.kind() == "identifier");
                out.extend(variable);
            }
        }
        "catch_clause" => {
            let mut cursor = node.walk();
            let declared = node
                .named_children(&mut cursor)
                .find(|c| c.kind() == "type_name")
                .and_then(|t| t.named_child(1))
                .and_then(declarator_name);
            out.extend(declared);
        }
        _ => {}
    }
}
