//! The local variables of a `fun`: what its `val`/`var` declarations
//! (destructuring included), `for` loops and `catch` clauses bind, outside
//! local functions and classes. `val f = { … }` is a `function` with its
//! own locals. Any other lambda has no symbol: its locals, not its
//! parameters, are the function's, as its calls are.

use crate::named_lambda;
use mct_tree_sitter::LocalGrammar;
use tree_sitter::Node;

pub(crate) const GRAMMAR: LocalGrammar = LocalGrammar { opens_scope, names };

fn opens_scope(node: Node) -> bool {
    match node.kind() {
        "function_declaration" | "class_declaration" | "object_declaration" | "object_literal" => {
            true
        }
        "property_declaration" => named_lambda(node).is_some(),
        _ => false,
    }
}

fn names<'t>(node: Node<'t>, _: &str, out: &mut Vec<Node<'t>>) {
    let is_lambda_parameter = node
        .parent()
        .is_some_and(|p| p.kind() == "lambda_parameters");
    if matches!(node.kind(), "variable_declaration" | "catch_block") && !is_lambda_parameter {
        out.extend(node.named_child(0).filter(|n| n.kind() == "identifier"));
    }
}

/// A `fun`'s body: a block, or the expression after `=`.
pub(crate) fn body(function: Node) -> Option<Node> {
    let mut cursor = function.walk();
    let body = function
        .named_children(&mut cursor)
        .find(|c| c.kind() == "function_body");
    body
}
