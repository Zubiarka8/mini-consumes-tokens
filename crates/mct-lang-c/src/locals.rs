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
        // Objective-C fast enumeration: `type`, then the loop variable's
        // declarator (`*line` in `NSString *line`), then the collection.
        "for_statement" if node.child_by_field_name("initializer").is_none() => {
            if let Some(ty) = node.child_by_field_name("type") {
                let mut cursor = node.walk();
                let variable = node
                    .named_children(&mut cursor)
                    .find(|c| c.start_byte() >= ty.end_byte());
                out.extend(variable.and_then(declarator_name));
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

/// Where a function or Objective-C method writes its parameters: a C
/// function's outermost `function_declarator` list (not a function-pointer
/// parameter's own), or a method's `method_parameter`s.
pub(crate) fn parameter_lists(scope: Node) -> Vec<Node> {
    let mut declarator = scope.child_by_field_name("declarator");
    while let Some(node) = declarator {
        if node.kind() == "function_declarator" {
            return node.child_by_field_name("parameters").into_iter().collect();
        }
        declarator = node.child_by_field_name("declarator");
    }
    let mut cursor = scope.walk();
    let parameters = scope
        .named_children(&mut cursor)
        .filter(|c| c.kind() == "method_parameter")
        .collect();
    parameters
}
