//! Declaration details (ADR-034) of a Ruby `def`: its header as written up
//! to the end of the parameter list, and its parameters. Ruby writes no
//! types, so no parameter has a type and no method a return type; a default
//! value is kept as written.
//!
//! Parameter kinds: a plain or optional name is `Positional`, `*rest` is
//! `Variadic`, `name:` and `name: value` are `KeywordOnly`, `**opts` is
//! `KeywordVariadic` and `&block` is `Positional` (the block is passed like
//! an argument). A bare `*`, `**` or `...` and a destructuring `(a, b)` have
//! no name.

use mct_core::{Parameter, ParameterKind, SymbolDetail, SymbolId};
use tree_sitter::Node;

/// The details of a `method` or `singleton_method` node.
pub(crate) fn method_detail(node: Node, symbol: SymbolId, source: &str) -> SymbolDetail {
    let parameters = node.child_by_field_name("parameters");
    let header_end = parameters
        .or_else(|| node.child_by_field_name("name"))
        .map_or(node.end_byte(), |n| n.end_byte());
    let signature = source
        .get(node.start_byte()..header_end)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let mut list = Vec::new();
    if let Some(parameters) = parameters {
        let mut cursor = parameters.walk();
        for p in parameters.named_children(&mut cursor) {
            if let Some(parameter) = parameter(p, source) {
                list.push(parameter);
            }
        }
    }
    SymbolDetail {
        symbol,
        signature,
        // A `def` without parentheses or parameters declares none.
        parameters_known: true,
        parameters: list,
        ..Default::default()
    }
}

/// The details of `name = ->(x) { … }` (or `lambda { |x| … }`): the header
/// runs from the name to the end of the parameter list, or to the end of
/// the assignment's first line when the closure takes none.
pub(crate) fn closure_detail(
    assignment: Node,
    parameters: Option<Node>,
    symbol: SymbolId,
    source: &str,
) -> SymbolDetail {
    let start = assignment.start_byte();
    let end = parameters.map_or_else(
        || {
            let rest = source.get(start..assignment.end_byte()).unwrap_or_default();
            start + rest.find('\n').unwrap_or(rest.len())
        },
        |p| p.end_byte(),
    );
    let mut list = Vec::new();
    if let Some(parameters) = parameters {
        let mut cursor = parameters.walk();
        for p in parameters.named_children(&mut cursor) {
            if let Some(parameter) = parameter(p, source) {
                list.push(parameter);
            }
        }
    }
    SymbolDetail {
        symbol,
        signature: source
            .get(start..end)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        parameters_known: true,
        parameters: list,
        ..Default::default()
    }
}

fn parameter(node: Node, source: &str) -> Option<Parameter> {
    let text = |n: Node| n.utf8_text(source.as_bytes()).ok().map(str::to_string);
    let name = node.child_by_field_name("name").and_then(text);
    let default = node.child_by_field_name("value").and_then(text);
    let (name, kind) = match node.kind() {
        "identifier" => (text(node), ParameterKind::Positional),
        "optional_parameter" | "block_parameter" => (name, ParameterKind::Positional),
        "splat_parameter" => (name, ParameterKind::Variadic),
        "keyword_parameter" => (name, ParameterKind::KeywordOnly),
        "hash_splat_parameter" => (name, ParameterKind::KeywordVariadic),
        "forward_parameter" => (None, ParameterKind::Variadic),
        "destructured_parameter" => (None, ParameterKind::Positional),
        _ => return None,
    };
    Some(Parameter {
        name,
        type_text: None,
        default,
        kind,
    })
}
