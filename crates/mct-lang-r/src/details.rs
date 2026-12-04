//! Declaration details (ADR-034) of an R function or method: the header
//! as written up to the end of its parameter list, and the parameters with
//! their defaults. `...` is `Variadic`; every other parameter is
//! `Positional`. R writes no parameter or return types and has no
//! visibility keyword, so those stay empty.

use mct_core::{Parameter, ParameterKind, SymbolDetail, SymbolId};
use tree_sitter::Node;

/// The details of `function`, a `function_definition` bound at `start`
/// (the assignment or list entry that names it).
pub(crate) fn function_detail(
    start: Node,
    function: Node,
    symbol: SymbolId,
    source: &str,
) -> SymbolDetail {
    let parameters = function.child_by_field_name("parameters");
    let end = parameters.map_or(function.end_byte(), |p| p.end_byte());
    SymbolDetail {
        symbol,
        signature: source
            .get(start.start_byte()..end.max(start.start_byte()))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        parameters_known: parameters.is_some(),
        parameters: parameters.map(|p| list(p, source)).unwrap_or_default(),
        ..Default::default()
    }
}

fn list(parameters: Node, source: &str) -> Vec<Parameter> {
    let mut cursor = parameters.walk();
    let found = parameters
        .named_children(&mut cursor)
        .filter(|child| child.kind() == "parameter")
        .map(|parameter| {
            let name = parameter.child_by_field_name("name");
            let kind = if name.is_some_and(|n| n.kind() == "dots") {
                ParameterKind::Variadic
            } else {
                ParameterKind::Positional
            };
            Parameter {
                name: name.map(|n| text(n, source).trim_matches('`').to_string()),
                type_text: None,
                default: parameter
                    .child_by_field_name("default")
                    .map(|d| text(d, source).to_string()),
                kind,
            }
        })
        .collect();
    found
}

fn text<'s>(node: Node, source: &'s str) -> &'s str {
    node.utf8_text(source.as_bytes()).unwrap_or_default()
}
