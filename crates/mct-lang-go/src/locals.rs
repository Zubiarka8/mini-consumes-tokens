//! The local variables of a func or method: what its `:=` and `var`
//! declarations, `range` and `select` clauses that declare (`:=`, not `=`)
//! and type-switch aliases bind. A function literal has no symbol: its
//! locals are the function's, as its calls are. A `:=` that names a
//! parameter or named result reuses it, so those are excluded.

use mct_tree_sitter::LocalGrammar;
use std::collections::HashSet;
use tree_sitter::Node;

pub(crate) const GRAMMAR: LocalGrammar = LocalGrammar {
    opens_scope: |_| false,
    names,
};

fn names<'t>(node: Node<'t>, _: &str, out: &mut Vec<Node<'t>>) {
    let declares = || {
        let mut cursor = node.walk();
        let found = node.children(&mut cursor).any(|c| c.kind() == ":=");
        found
    };
    let left = match node.kind() {
        "short_var_declaration" | "type_switch_statement" => node
            .child_by_field_name("left")
            .or_else(|| node.child_by_field_name("alias")),
        "range_clause" | "receive_statement" if declares() => node.child_by_field_name("left"),
        "var_spec" => {
            let mut cursor = node.walk();
            out.extend(node.children_by_field_name("name", &mut cursor));
            None
        }
        _ => None,
    };
    if let Some(left) = left {
        let mut cursor = left.walk();
        out.extend(
            left.named_children(&mut cursor)
                .filter(|n| n.kind() == "identifier"),
        );
    }
}

/// The parameter and named result names of `function`.
pub(crate) fn parameters<'s>(function: Node, source: &'s str) -> HashSet<&'s str> {
    let mut names = HashSet::new();
    for field in ["receiver", "parameters", "result"] {
        let Some(list) = function.child_by_field_name(field) else {
            continue;
        };
        let mut cursor = list.walk();
        for parameter in list.named_children(&mut cursor) {
            let mut inner = parameter.walk();
            for name in parameter.children_by_field_name("name", &mut inner) {
                names.extend(name.utf8_text(source.as_bytes()));
            }
        }
    }
    names
}
