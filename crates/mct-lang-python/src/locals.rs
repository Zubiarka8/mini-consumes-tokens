//! The local variables of a `def`: names its body binds by assignment,
//! `for` target, `with … as`, walrus or `match` capture, outside nested `def`s, lambdas and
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
        _ => pattern_capture(node),
    };
    if let Some(target) = target {
        target_names(target, out, 0);
    }
}

/// The name a `match` pattern node binds: `x` of `case x:`, `*x`, `**x` and
/// `case … as x:`. A class (`Point()`), a dotted value (`Color.RED`) and a
/// keyword (`x=`) bind nothing.
pub(crate) fn pattern_capture(node: Node) -> Option<Node> {
    match node.kind() {
        "dotted_name" if node.named_child_count() == 1 => node
            .parent()
            .filter(|p| p.kind() != "class_pattern" && p.kind().ends_with("_pattern"))
            .and_then(|_| node.named_child(0)),
        "splat_pattern" => node.named_child(0),
        "as_pattern" => node
            .named_child(1)
            .filter(|alias| alias.kind() == "identifier"),
        _ => None,
    }
}

/// What the statements directly in one scope declare, outside nested
/// scopes: its `global` and `nonlocal` names, and its `def`s and `class`es.
#[derive(Default)]
pub(crate) struct Declared<'s> {
    pub(crate) globals: HashSet<&'s str>,
    nonlocals: HashSet<&'s str>,
    pub(crate) functions: HashSet<&'s str>,
    pub(crate) classes: HashSet<&'s str>,
}

impl<'s> Declared<'s> {
    pub(crate) fn of(body: Node, source: &'s str) -> Self {
        let mut declared = Self::default();
        declared.collect(body, source, 0);
        declared
    }

    fn collect(&mut self, node: Node, source: &'s str, depth: u32) {
        if depth >= mct_core::MAX_TRAVERSAL_DEPTH {
            return;
        }
        let names = match node.kind() {
            "global_statement" => &mut self.globals,
            "nonlocal_statement" => &mut self.nonlocals,
            "function_definition" | "class_definition" => {
                let names = if node.kind() == "class_definition" {
                    &mut self.classes
                } else {
                    &mut self.functions
                };
                if let Some(name) = node.child_by_field_name("name") {
                    names.extend(name.utf8_text(source.as_bytes()));
                }
                return;
            }
            "lambda" => return,
            _ => {
                let mut cursor = node.walk();
                for child in node.named_children(&mut cursor) {
                    self.collect(child, source, depth + 1);
                }
                return;
            }
        };
        let mut cursor = node.walk();
        for name in node.named_children(&mut cursor) {
            names.extend(name.utf8_text(source.as_bytes()));
        }
    }
}

/// The names that are not locals of `function` though its body binds them:
/// its parameters, and the names its own `global`/`nonlocal` statements
/// declare.
pub(crate) fn excluded<'s>(
    function: Node,
    declared: &Declared<'s>,
    source: &'s str,
) -> HashSet<&'s str> {
    let mut names = &declared.globals | &declared.nonlocals;
    if let Some(parameters) = function.child_by_field_name("parameters") {
        identifiers(parameters, source, &mut names, 0);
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
