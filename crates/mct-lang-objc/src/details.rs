//! Declaration details (ADR-034) read from an Objective-C method: its
//! header up to the body, one parameter per selector keyword (named after
//! the argument, typed by its `(Type)`), a trailing `, ...` as variadic, the
//! `(Type)` before the selector as the return type, and `+` as `static`.
//! A method without a written `(Type)` returns `id` by convention, which is
//! not recorded: nothing is inferred.

use mct_core::{Modifier, Parameter, ParameterKind, SymbolDetail, SymbolId, TypeText};
use tree_sitter::Node;

pub(crate) fn method_detail(node: Node, symbol: SymbolId, source: &str) -> SymbolDetail {
    let children = children(node);
    let end = children
        .iter()
        .find(|c| matches!(c.kind(), "compound_statement" | ";"))
        .map_or(node.end_byte(), |c| c.start_byte());
    let mut parameters = Vec::new();
    for child in &children {
        match child.kind() {
            "method_parameter" => {
                let parts = self::children(*child);
                parameters.push(Parameter {
                    name: parts
                        .iter()
                        .rfind(|p| p.kind() == "identifier")
                        .map(|n| slice(*n, source).to_string()),
                    type_text: parts.iter().find_map(|p| written_type(*p, source)),
                    default: None,
                    kind: ParameterKind::Positional,
                });
            }
            "..." => parameters.push(Parameter {
                name: None,
                type_text: None,
                default: None,
                kind: ParameterKind::Variadic,
            }),
            _ => {}
        }
    }
    let modifiers = match children.first().map(|c| c.kind()) {
        Some("+") => vec![Modifier::Static],
        _ => Vec::new(),
    };
    SymbolDetail {
        symbol,
        signature: source
            .get(node.start_byte()..end)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        parameters,
        parameters_known: true,
        return_type: children.iter().find_map(|c| written_type(*c, source)),
        modifiers,
        ..Default::default()
    }
}

/// The type inside a `method_type` node: `(NSString *)` is `NSString *`.
fn written_type(node: Node, source: &str) -> Option<TypeText> {
    if node.kind() != "method_type" {
        return None;
    }
    let text = slice(node, source)
        .trim()
        .trim_start_matches('(')
        .trim_end_matches(')')
        .trim();
    (!text.is_empty()).then(|| TypeText::syntax(text))
}

fn children(node: Node) -> Vec<Node> {
    let mut cursor = node.walk();
    node.children(&mut cursor).collect()
}

fn slice<'a>(node: Node, source: &'a str) -> &'a str {
    source.get(node.byte_range()).unwrap_or_default()
}
