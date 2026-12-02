//! The local variables of a `def`: names its body binds by assignment,
//! `for` target, `with … as` or walrus, outside nested `def`s, lambdas and
//! classes. A parameter, or a name a `global`/`nonlocal` statement hands to
//! another scope, is not a local of this function.

use crate::target_names;
use mct_tree_sitter::LocalGrammar;
use std::collections::HashSet;
use tree_sitter::Node;

pub(crate) const GRAMMAR: LocalGrammar = LocalGrammar { opens_scope, names };

fn opens_scope(node: Node) -> bool {
    matches!(
        node.kind(),
        "function_definition" | "lambda" | "class_definition"
    )
}

fn names<'t>(node: Node<'t>, _: &str, out: &mut Vec<Node<'t>>) {
    let target = match node.kind() {
        "assignment" | "for_statement" => node.child_by_field_name("left"),
        "as_pattern_target" => node.named_child(0),
        "named_expression" => node.child_by_field_name("name"),
        _ => None,
    };
    if let Some(target) = target {
        target_names(target, out, 0);
    }
}

/// The names that are not locals of `function` though its body binds them:
/// its parameters, and the names its own `global`/`nonlocal` statements
/// declare.
pub(crate) fn excluded<'s>(function: Node, source: &'s str) -> HashSet<&'s str> {
    let mut names = HashSet::new();
    if let Some(parameters) = function.child_by_field_name("parameters") {
        identifiers(parameters, source, &mut names, 0);
    }
    if let Some(body) = function.child_by_field_name("body") {
        scope_statements(body, source, &mut names, 0);
    }
    names
}

/// Every identifier under `node` except inside a type annotation or a
/// default value: the parameter names.
fn identifiers<'s>(node: Node, source: &'s str, out: &mut HashSet<&'s str>, depth: u32) {
    if depth >= mct_core::MAX_TRAVERSAL_DEPTH {
        return;
    }
    match node.kind() {
        "type" => {}
        "identifier" => out.extend(node.utf8_text(source.as_bytes())),
        "default_parameter" | "typed_default_parameter" => {
            if let Some(name) = node.child_by_field_name("name") {
                identifiers(name, source, out, depth + 1);
            }
        }
        _ => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                identifiers(child, source, out, depth + 1);
            }
        }
    }
}

fn scope_statements<'s>(node: Node, source: &'s str, out: &mut HashSet<&'s str>, depth: u32) {
    if depth >= mct_core::MAX_TRAVERSAL_DEPTH || opens_scope(node) {
        return;
    }
    if matches!(node.kind(), "global_statement" | "nonlocal_statement") {
        let mut cursor = node.walk();
        for name in node.named_children(&mut cursor) {
            out.extend(name.utf8_text(source.as_bytes()));
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        scope_statements(child, source, out, depth + 1);
    }
}
