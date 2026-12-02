//! The local variables of a function: what its `let`, `const` and `var`
//! declarations and `for (const x of …)` loops bind, destructuring
//! included, outside nested functions and classes. A declarator bound to an
//! arrow function or function expression is a `function` symbol already.

use mct_core::MAX_TRAVERSAL_DEPTH;
use mct_tree_sitter::LocalGrammar;
use tree_sitter::Node;

pub(crate) const GRAMMAR: LocalGrammar = LocalGrammar { opens_scope, names };

fn opens_scope(node: Node) -> bool {
    matches!(
        node.kind(),
        "function_declaration"
            | "generator_function_declaration"
            | "function_expression"
            | "generator_function"
            | "arrow_function"
            | "method_definition"
            | "class_declaration"
            | "abstract_class_declaration"
            | "class"
    )
}

fn names<'t>(node: Node<'t>, _: &str, out: &mut Vec<Node<'t>>) {
    let pattern = match node.kind() {
        "variable_declarator" => node
            .child_by_field_name("name")
            .filter(|_| !is_function_value(node.child_by_field_name("value"))),
        // `for (const x of xs)`; a bare `for (x of xs)` declares nothing.
        "for_in_statement" => node
            .child_by_field_name("kind")
            .and(node.child_by_field_name("left")),
        _ => None,
    };
    if let Some(pattern) = pattern {
        pattern_names(pattern, out, 0);
    }
}

fn is_function_value(value: Option<Node>) -> bool {
    value.is_some_and(|v| matches!(v.kind(), "arrow_function" | "function_expression"))
}

/// The names a binding pattern binds: `x`, `{ a, b: c, ...rest }`,
/// `[d, , e = 1]`.
fn pattern_names<'t>(pattern: Node<'t>, out: &mut Vec<Node<'t>>, depth: u32) {
    if depth >= MAX_TRAVERSAL_DEPTH {
        return;
    }
    match pattern.kind() {
        "identifier" | "shorthand_property_identifier_pattern" => out.push(pattern),
        "pair_pattern" => {
            if let Some(value) = pattern.child_by_field_name("value") {
                pattern_names(value, out, depth + 1);
            }
        }
        "assignment_pattern" | "object_assignment_pattern" => {
            if let Some(left) = pattern.child_by_field_name("left") {
                pattern_names(left, out, depth + 1);
            }
        }
        "object_pattern" | "array_pattern" | "rest_pattern" => {
            let mut cursor = pattern.walk();
            for child in pattern.named_children(&mut cursor) {
                pattern_names(child, out, depth + 1);
            }
        }
        _ => {}
    }
}
