//! The local variables of a function, method or named lambda: what its
//! declarations (structured bindings included), range-`for` loops and
//! `catch` clauses bind. In a body `std::lock_guard lock(m);` parses like a
//! prototype but declares an object, so it is a local too. A lambda bound
//! to a name is a `function` with its own locals, and a local class has
//! its own members; an anonymous lambda has no symbol, so its locals are
//! the function's, as its calls are.

use crate::named_lambda;
use mct_core::MAX_TRAVERSAL_DEPTH;
use mct_tree_sitter::LocalGrammar;
use tree_sitter::Node;

pub(crate) const GRAMMAR: LocalGrammar = LocalGrammar { opens_scope, names };

fn opens_scope(node: Node) -> bool {
    match node.kind() {
        "class_specifier" | "struct_specifier" | "union_specifier" => true,
        "lambda_expression" => {
            let declarator = node.parent().and_then(|p| match p.kind() {
                "initializer_list" => p.parent(),
                _ => Some(p),
            });
            declarator.is_some_and(|d| named_lambda(d).is_some())
        }
        _ => false,
    }
}

fn names<'t>(node: Node<'t>, _: &str, out: &mut Vec<Node<'t>>) {
    match node.kind() {
        "declaration" => {
            let mut cursor = node.walk();
            for declarator in node.children_by_field_name("declarator", &mut cursor) {
                if named_lambda(declarator).is_none() {
                    declared(declarator, out, 0);
                }
            }
        }
        "for_range_loop" => {
            if let Some(declarator) = node.child_by_field_name("declarator") {
                declared(declarator, out, 0);
            }
        }
        "catch_clause" => {
            let parameter = node
                .child_by_field_name("parameters")
                .and_then(|p| p.named_child(0))
                .and_then(|p| p.child_by_field_name("declarator"));
            if let Some(parameter) = parameter {
                declared(parameter, out, 0);
            }
        }
        _ => {}
    }
}

/// The names a declarator binds, through init, pointer, reference, array,
/// function and parenthesized wrappers; every name of a structured binding.
fn declared<'t>(declarator: Node<'t>, out: &mut Vec<Node<'t>>, depth: u32) {
    if depth >= MAX_TRAVERSAL_DEPTH {
        return;
    }
    match declarator.kind() {
        "identifier" => out.push(declarator),
        "structured_binding_declarator" => {
            let mut cursor = declarator.walk();
            out.extend(
                declarator
                    .named_children(&mut cursor)
                    .filter(|n| n.kind() == "identifier"),
            );
        }
        _ => {
            let inner = declarator
                .child_by_field_name("declarator")
                .or_else(|| declarator.named_child(0));
            if let Some(inner) = inner {
                declared(inner, out, depth + 1);
            }
        }
    }
}
