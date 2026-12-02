//! The local variables of a method or constructor: what its local variable
//! declarations, enhanced `for` loops, `catch` clauses and try-with-resources
//! bind, outside local or anonymous classes. A lambda has no symbol: its
//! locals are the method's, as its calls are. Java forbids a local that
//! shadows a parameter, so no name needs excluding.

use mct_tree_sitter::LocalGrammar;
use tree_sitter::Node;

pub(crate) const GRAMMAR: LocalGrammar = LocalGrammar { opens_scope, names };

fn opens_scope(node: Node) -> bool {
    matches!(
        node.kind(),
        "class_body"
            | "class_declaration"
            | "record_declaration"
            | "interface_declaration"
            | "enum_declaration"
    )
}

fn names<'t>(node: Node<'t>, _: &str, out: &mut Vec<Node<'t>>) {
    match node.kind() {
        "local_variable_declaration" => {
            let mut cursor = node.walk();
            for declarator in node.children_by_field_name("declarator", &mut cursor) {
                out.extend(declarator.child_by_field_name("name"));
            }
        }
        "enhanced_for_statement" | "resource" => out.extend(node.child_by_field_name("name")),
        "catch_formal_parameter" => out.extend(node.child_by_field_name("name")),
        _ => {}
    }
}
