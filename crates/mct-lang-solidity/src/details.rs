//! Declaration details (ADR-034) of a Solidity function, modifier,
//! constructor, `fallback`/`receive`, event or error: the header as written
//! up to its body, the parameters with their type (and data location), the
//! return type from `returns (…)`, and the visibility keyword.
//!
//! Every parameter is `Positional`: Solidity has no defaults, named or
//! variadic parameters.

use mct_core::{Parameter, ParameterKind, SymbolDetail, SymbolId, TypeText, Visibility};
use tree_sitter::Node;

/// Kinds that hold one parameter of the declaration itself.
const PARAMETER_KINDS: &[&str] = &["parameter", "event_parameter", "error_parameter"];

/// The parameter nodes of a declaration, in order: not those of its
/// `returns (…)` list.
pub(crate) fn parameter_nodes<'t>(node: Node<'t>) -> Vec<Node<'t>> {
    let mut cursor = node.walk();
    let found = node
        .named_children(&mut cursor)
        .filter(|c| PARAMETER_KINDS.contains(&c.kind()))
        .collect();
    found
}

/// The details of the callable `node`.
pub(crate) fn callable_detail(node: Node, symbol: SymbolId, source: &str) -> SymbolDetail {
    let parameters = parameter_nodes(node);
    let end = node
        .child_by_field_name("body")
        .map_or(node.end_byte(), |body| body.start_byte());
    SymbolDetail {
        symbol,
        signature: header(source, node.start_byte(), end),
        parameters_known: true,
        parameters: parameters.iter().map(|p| parameter(*p, source)).collect(),
        return_type: node
            .child_by_field_name("return_type")
            .and_then(|r| return_type(r, source)),
        visibility: visibility(node, source),
        ..Default::default()
    }
}

fn parameter(node: Node, source: &str) -> Parameter {
    // `string memory s`: the data location belongs to the type.
    let type_text = node.child_by_field_name("type").map(|ty| {
        let location = node
            .child_by_field_name("location")
            .map(|l| format!(" {}", text(l, source)))
            .unwrap_or_default();
        TypeText::syntax(format!("{}{location}", text(ty, source)))
    });
    Parameter {
        name: node
            .child_by_field_name("name")
            .map(|n| text(n, source).to_string()),
        type_text,
        default: None,
        kind: ParameterKind::Positional,
    }
}

/// `returns (uint256)` is `uint256`; `returns (uint256 a, bool)` keeps the
/// list as written, `(uint256 a, bool)`.
fn return_type(node: Node, source: &str) -> Option<TypeText> {
    let parameters = parameter_nodes(node);
    let written = match parameters.as_slice() {
        [] => return None,
        [only] if only.child_by_field_name("name").is_none() => {
            parameter(*only, source).type_text?.text
        }
        many => {
            let parts: Vec<&str> = many.iter().map(|p| text(*p, source)).collect();
            format!("({})", parts.join(", "))
        }
    };
    Some(TypeText::syntax(written))
}

/// The `visibility` keyword as written. Without one, a function,
/// modifier or constructor is `public` (Solidity before 0.5 defaulted to
/// it; later versions require the keyword on functions), while an event or
/// error has none.
fn visibility(node: Node, source: &str) -> Option<Visibility> {
    let mut cursor = node.walk();
    let written = node
        .named_children(&mut cursor)
        .find(|c| c.kind() == "visibility")
        .map(|v| text(v, source));
    let found = match written {
        Some("private") => Visibility::Private,
        Some("internal") => Visibility::Internal,
        Some(_) => Visibility::Public,
        None if matches!(node.kind(), "event_definition" | "error_declaration") => return None,
        None => Visibility::Public,
    };
    Some(found)
}

fn header(source: &str, start: usize, end: usize) -> Option<String> {
    source
        .get(start..end.max(start))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn text<'s>(node: Node, source: &'s str) -> &'s str {
    node.utf8_text(source.as_bytes()).unwrap_or_default()
}
