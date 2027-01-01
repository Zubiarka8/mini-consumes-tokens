//! The local variables of a function: what its assignments (`$x = …`,
//! `[int]$x = …`, `$a, $b = …`) and `foreach` loops bind, named without
//! the `$` as file-level variables are. PowerShell names ignore case, so
//! `$Data` and `$data` are one local. Not locals: a parameter, an
//! assignment through another scope (`$script:x`, `$global:x`, `$env:x`,
//! `$using:x`), `$x.Name = …`/`$x[0] = …` (they change a value of `x`),
//! and automatic variables like `$null` and `$_`. A script block has no
//! symbol: its locals are the function's, as its commands are.

use crate::{find_descendant, is_member_or_element_target, text};
use mct_core::SymbolKind;
use mct_tree_sitter::{collect_locals, find_child, location, LocalGrammar};
use std::collections::HashSet;
use tree_sitter::Node;

const GRAMMAR: LocalGrammar = LocalGrammar {
    opens_scope: |node| matches!(node.kind(), "function_statement" | "class_statement"),
    names,
};

const AUTOMATIC: &[&str] = &["null", "_", "psitem", "this", "args", "input", "matches"];

fn names<'t>(node: Node<'t>, _: &str, out: &mut Vec<Node<'t>>) {
    match node.kind() {
        "assignment_expression" => {
            if let Some(target) = find_child(node, "left_assignment_expression") {
                variables(target, target, out, 0);
            }
        }
        "foreach_statement" => out.extend(find_child(node, "variable")),
        _ => {}
    }
}

/// Every variable `target` assigns itself (not through a member or index).
fn variables<'t>(target: Node<'t>, node: Node<'t>, out: &mut Vec<Node<'t>>, depth: u32) {
    if depth >= mct_core::MAX_TRAVERSAL_DEPTH {
        return;
    }
    if node.kind() == "variable" {
        if !is_member_or_element_target(target, node) {
            out.push(node);
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        variables(target, child, out, depth + 1);
    }
}

/// The local's name for the variable written `raw`, or `None` when the
/// write is not to a local of the function.
fn local_name(raw: &str) -> Option<&str> {
    let name = raw.starts_with('$').then(|| crate::bare_variable(raw))?;
    let name = match name.split_once(':') {
        Some((scope, rest)) => match scope.to_ascii_lowercase().as_str() {
            "local" | "private" => rest,
            _ => return None,
        },
        None => name,
    };
    let automatic = AUTOMATIC.contains(&name.to_ascii_lowercase().as_str());
    (!name.is_empty() && !automatic).then_some(name)
}

impl crate::Walker<'_> {
    /// Pushes the locals of `function`'s script `block` as variables of the
    /// function named `name`.
    pub(crate) fn push_locals(&mut self, function: Node, block: Node, name: &str) {
        let source = self.source;
        let mut seen: HashSet<String> = HashSet::new();
        if let Some(parameters) = parameter_list(function) {
            let mut cursor = parameters.walk();
            for parameter in parameters.named_children(&mut cursor) {
                let written = find_child(parameter, "variable").map(|v| text(v, source));
                seen.extend(written.and_then(local_name).map(str::to_ascii_lowercase));
            }
        }
        for node in collect_locals(block, source, &GRAMMAR) {
            let Some(local) = local_name(text(node, source)) else {
                continue;
            };
            if seen.insert(local.to_ascii_lowercase()) {
                self.push_symbol(
                    local.to_string(),
                    SymbolKind::Variable,
                    location(node),
                    Some(name.to_string()),
                );
            }
        }
    }
}

/// A function's parameters: its inline list, or its `param()` block's.
pub(crate) fn parameter_list(function: Node) -> Option<Node> {
    find_descendant(function, "parameter_list")
}
