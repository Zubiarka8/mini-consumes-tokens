//! Local variables of a function: the names its body binds, outside any
//! nested callable. Each language says which nodes bind which names
//! ([`LocalGrammar`]); the walk, the nesting rule and the one-symbol-per-name
//! rule are shared, so every parser indexes locals the same way.

use crate::{location, push_symbol};
use mct_core::{
    ParameterKind, SymbolDetail, SymbolId, SymbolKind, SymbolRecord, MAX_TRAVERSAL_DEPTH,
};
use std::collections::HashSet;
use tree_sitter::Node;

/// How one language writes local bindings.
pub struct LocalGrammar {
    /// Whether `node` opens its own scope (a nested function, a named
    /// lambda, a class): what it binds is not the enclosing function's.
    pub opens_scope: fn(node: Node) -> bool,
    /// Pushes onto `out` the name nodes `node` binds, if it is a binding
    /// (a declaration, an assignment that declares, a loop variable). Its
    /// children are walked anyway, so a binding nested in its initializer
    /// is found on its own.
    pub names: for<'t> fn(node: Node<'t>, source: &str, out: &mut Vec<Node<'t>>),
}

/// The name nodes `body` binds as locals, the first binding of each name
/// only, in source order. Nested [`LocalGrammar::opens_scope`] nodes are
/// skipped, and
/// so is `_`, which binds nothing.
pub fn collect_locals<'t>(body: Node<'t>, source: &str, grammar: &LocalGrammar) -> Vec<Node<'t>> {
    let mut found = Vec::new();
    walk(body, source, grammar, &mut found, 0);
    let mut seen = HashSet::new();
    found.retain(|name| {
        let text = name.utf8_text(source.as_bytes()).unwrap_or_default();
        !text.is_empty() && text != "_" && seen.insert(text.to_string())
    });
    found
}

/// Pushes one `Variable` per local of `body` (see [`collect_locals`]),
/// parented to the function symbol `function`, skipping the names in
/// `excluded` (parameters, or names a `global` statement rebinds) and the
/// locals pushed for `function` already (an anonymous callback's locals
/// join the function it runs in, which may bind the same name). Nothing is
/// pushed when `function` is not in `symbols`.
pub fn push_locals(
    symbols: &mut Vec<SymbolRecord>,
    next_id: &mut SymbolId,
    body: Node,
    source: &str,
    grammar: &LocalGrammar,
    function: SymbolId,
    excluded: &HashSet<&str>,
) {
    let Some(parent) = symbols
        .iter()
        .rev()
        .find(|s| s.id == function)
        .map(|s| s.name.clone())
    else {
        return;
    };
    for name in collect_locals(body, source, grammar) {
        let Ok(text) = name.utf8_text(source.as_bytes()) else {
            continue;
        };
        let known = symbols.iter().any(|s| {
            s.id > function
                && s.kind == SymbolKind::Variable
                && s.name == text
                && s.parent.as_deref() == Some(parent.as_str())
        });
        if !known && !excluded.contains(text) {
            push_symbol(
                symbols,
                next_id,
                text.to_string(),
                SymbolKind::Variable,
                location(name),
                Some(parent.clone()),
            );
        }
    }
}

/// Pushes one `Variable` per named parameter of `function`, parented to it,
/// at the name's node inside `list` (the parameter list as written). The
/// names come from the function's entry in `details`, so a parser need not
/// say again which nodes name a parameter: each is the next leaf of `list`,
/// in source order, whose text is the name (or `$name` or `${name}`, as
/// PowerShell writes it). A receiver (`self`, `this`, a Go receiver), an unnamed
/// slot and a destructuring pattern declare nothing. Call it before
/// [`push_locals`], so a local rebinding a parameter is not pushed twice.
pub fn push_parameters(
    symbols: &mut Vec<SymbolRecord>,
    next_id: &mut SymbolId,
    details: &[SymbolDetail],
    list: &[Node],
    source: &str,
    function: SymbolId,
) {
    let Some(detail) = details.iter().rev().find(|d| d.symbol == function) else {
        return;
    };
    let Some(parent) = symbols
        .iter()
        .rev()
        .find(|s| s.id == function)
        .map(|s| s.name.clone())
    else {
        return;
    };
    let mut leaves = Vec::new();
    for node in list {
        collect_leaves(*node, &mut leaves, 0);
    }
    let mut leaves = leaves.into_iter();
    for parameter in &detail.parameters {
        if parameter.kind == ParameterKind::Receiver {
            continue;
        }
        let Some(name) = parameter.name.as_deref() else {
            continue;
        };
        let found = leaves.by_ref().find(|leaf| {
            let text = leaf.utf8_text(source.as_bytes()).unwrap_or_default();
            let sigiled = text.strip_prefix('$').unwrap_or(text);
            let braced = sigiled.strip_prefix('{').and_then(|t| t.strip_suffix('}'));
            text == name || sigiled == name || braced == Some(name)
        });
        if let Some(leaf) = found {
            push_symbol(
                symbols,
                next_id,
                name.to_string(),
                SymbolKind::Variable,
                location(leaf),
                Some(parent.clone()),
            );
        }
    }
}

/// The named leaves under `node`, in source order.
fn collect_leaves<'t>(node: Node<'t>, out: &mut Vec<Node<'t>>, depth: u32) {
    if depth >= MAX_TRAVERSAL_DEPTH {
        return;
    }
    if node.named_child_count() == 0 {
        if node.is_named() {
            out.push(node);
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_leaves(child, out, depth + 1);
    }
}

fn walk<'t>(
    node: Node<'t>,
    source: &str,
    grammar: &LocalGrammar,
    out: &mut Vec<Node<'t>>,
    depth: u32,
) {
    if depth >= MAX_TRAVERSAL_DEPTH {
        return;
    }
    (grammar.names)(node, source, out);
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if !(grammar.opens_scope)(child) {
            walk(child, source, grammar, out, depth + 1);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    /// Bash test grammar: `variable_assignment` binds its `name`.
    fn names<'t>(node: Node<'t>, _: &str, out: &mut Vec<Node<'t>>) {
        if node.kind() == "variable_assignment" {
            out.extend(node.child_by_field_name("name"));
        }
    }

    const GRAMMAR: LocalGrammar = LocalGrammar {
        opens_scope: |node| node.kind() == "function_definition",
        names,
    };

    fn locals(source: &str) -> Vec<String> {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_bash::LANGUAGE.into())
            .expect("bash grammar");
        let tree = parser.parse(source, None).expect("parse");
        collect_locals(tree.root_node(), source, &GRAMMAR)
            .into_iter()
            .map(|n| {
                n.utf8_text(source.as_bytes())
                    .unwrap_or_default()
                    .to_string()
            })
            .collect()
    }

    #[test]
    fn parameters_are_variables_at_their_names_skipping_receivers() {
        let source = "f() { echo \"$a\" b a; }\n";
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_bash::LANGUAGE.into())
            .expect("bash grammar");
        let tree = parser.parse(source, None).expect("parse");
        let mut symbols = Vec::new();
        let mut next_id = 0;
        let root = tree.root_node();
        let function = push_symbol(
            &mut symbols,
            &mut next_id,
            "f".to_string(),
            SymbolKind::Function,
            location(root),
            None,
        );
        let parameter = |name: Option<&str>, kind| mct_core::Parameter {
            name: name.map(str::to_string),
            type_text: None,
            default: None,
            kind,
        };
        let parameters = [
            parameter(Some("this"), ParameterKind::Receiver),
            parameter(Some("a"), ParameterKind::Positional),
            parameter(None, ParameterKind::Positional),
            parameter(Some("b"), ParameterKind::Positional),
            parameter(Some("missing"), ParameterKind::Positional),
        ];
        let details = [SymbolDetail {
            symbol: function,
            parameters: parameters.to_vec(),
            ..Default::default()
        }];
        push_parameters(
            &mut symbols,
            &mut next_id,
            &details,
            &[root],
            source,
            function,
        );
        let rows: Vec<_> = symbols[1..]
            .iter()
            .map(|s| {
                (
                    s.name.as_str(),
                    s.kind,
                    s.parent.as_deref(),
                    s.location.column,
                )
            })
            .collect();
        // The `a` of `$a` is the first leaf named `a`; `b` is searched after it.
        assert_eq!(
            rows,
            [
                ("a", SymbolKind::Variable, Some("f"), 14),
                ("b", SymbolKind::Variable, Some("f"), 17),
            ]
        );
    }

    #[test]
    fn first_binding_of_each_name_outside_nested_scopes() {
        let source = "a=1\nb=2\na=3\n_=4\nif true; then c=5; fi\nf() { d=6; }\n";
        assert_eq!(locals(source), ["a", "b", "c"]);
    }
}
