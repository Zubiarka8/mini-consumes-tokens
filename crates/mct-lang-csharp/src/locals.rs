//! The local variables of a method, constructor, accessor-less member or
//! local function: what its local declarations (tuple deconstruction
//! included), `foreach` and `for` loops, `using`, `catch`, `is` patterns
//! and `out var` arguments bind. A local function, a lambda bound to a
//! name (a `function` already) and a local type have their own; an
//! anonymous lambda has no symbol, so its locals are the method's, as its
//! calls are.

use mct_tree_sitter::LocalGrammar;
use tree_sitter::Node;

pub(crate) const GRAMMAR: LocalGrammar = LocalGrammar { opens_scope, names };

fn opens_scope(node: Node) -> bool {
    match node.kind() {
        "local_function_statement"
        | "class_declaration"
        | "struct_declaration"
        | "record_declaration"
        | "interface_declaration"
        | "enum_declaration" => true,
        "lambda_expression" | "anonymous_method_expression" => node
            .parent()
            .is_some_and(|p| p.kind() == "variable_declarator"),
        _ => false,
    }
}

fn names<'t>(node: Node<'t>, _: &str, out: &mut Vec<Node<'t>>) {
    match node.kind() {
        "variable_declarator" if crate::bound_lambda(node).is_none() => {
            match node.child_by_field_name("name") {
                Some(name) => out.push(name),
                None => {
                    let mut cursor = node.walk();
                    let tuple = node
                        .named_children(&mut cursor)
                        .find(|c| c.kind() == "tuple_pattern");
                    if let Some(tuple) = tuple {
                        let mut cursor = tuple.walk();
                        out.extend(tuple.children_by_field_name("name", &mut cursor));
                    }
                }
            }
        }
        "foreach_statement" => out.extend(
            node.child_by_field_name("left")
                .filter(|n| n.kind() == "identifier"),
        ),
        "catch_declaration" | "declaration_pattern" | "declaration_expression" => {
            out.extend(node.child_by_field_name("name"))
        }
        _ => {}
    }
}
