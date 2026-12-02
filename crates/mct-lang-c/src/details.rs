//! Declaration details (ADR-034) read from a C function definition,
//! prototype or function-like macro: the header without the body,
//! parameters (`(void)` is none, `...` is variadic), the return type and
//! the storage-class modifiers. A type is everything a declaration writes but
//! the name, so `const char *name` has the type `const char *`. C has no
//! access control, so no visibility is recorded (`static` is linkage, kept as
//! a modifier).

use mct_core::{Modifier, Parameter, ParameterKind, SymbolDetail, SymbolId, TypeText};
use tree_sitter::Node;

/// A `function_definition`, or a `declaration` whose declarator declares a
/// function. `declarator` is that declarator (through `*` and `init`).
pub(crate) fn function_detail(
    node: Node,
    declarator: Node,
    symbol: SymbolId,
    source: &str,
) -> SymbolDetail {
    let Some(function) = function_declarator(declarator) else {
        return SymbolDetail {
            symbol,
            ..Default::default()
        };
    };
    let end = node
        .child_by_field_name("body")
        .map_or(declarator.end_byte(), |b| b.start_byte());
    let parameters = function.child_by_field_name("parameters");
    SymbolDetail {
        symbol,
        signature: header(node.start_byte(), end, source),
        parameters_known: parameters.is_some(),
        parameters: parameters.map_or_else(Vec::new, |p| parameter_list(p, source)),
        return_type: node.child_by_field_name("type").and_then(|ty| {
            let start = qualifiers_start(node, ty);
            let written = source.get(start..function.start_byte().max(start))?.trim();
            (!written.is_empty()).then(|| TypeText::syntax(written))
        }),
        modifiers: modifiers(node, source),
        ..Default::default()
    }
}

/// `#define NAME(a, b) …`: the parameters of a function-like macro. A macro
/// has no types and returns nothing.
pub(crate) fn macro_detail(node: Node, symbol: SymbolId, source: &str) -> SymbolDetail {
    let params = node.child_by_field_name("parameters");
    let end = params.map_or(node.end_byte(), |p| p.end_byte());
    let parameters = params.map_or_else(Vec::new, |list| {
        children(list)
            .into_iter()
            .filter_map(|c| match c.kind() {
                "identifier" => Some(Parameter {
                    name: Some(slice(c, source).to_string()),
                    type_text: None,
                    default: None,
                    kind: ParameterKind::Positional,
                }),
                "..." => Some(variadic()),
                _ => None,
            })
            .collect()
    });
    SymbolDetail {
        symbol,
        signature: header(node.start_byte(), end, source),
        parameters_known: true,
        parameters,
        ..Default::default()
    }
}

/// The `function_declarator` under pointer and parenthesized declarators.
fn function_declarator(mut node: Node) -> Option<Node> {
    loop {
        match node.kind() {
            "function_declarator" => return Some(node),
            "pointer_declarator" | "parenthesized_declarator" | "init_declarator" => {
                node = node
                    .child_by_field_name("declarator")
                    .or_else(|| node.named_child(0))?;
            }
            _ => return None,
        }
    }
}

/// Where a `const` written before the type starts, so it stays part of it.
fn qualifiers_start(node: Node, ty: Node) -> usize {
    children(node)
        .into_iter()
        .take_while(|c| c.id() != ty.id())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .take_while(|c| c.kind() == "type_qualifier")
        .last()
        .map_or(ty.start_byte(), |q| q.start_byte())
}

fn modifiers(node: Node, source: &str) -> Vec<Modifier> {
    children(node)
        .into_iter()
        .filter_map(|c| match (c.kind(), slice(c, source)) {
            ("storage_class_specifier", "static") => Some(Modifier::Static),
            ("storage_class_specifier", "extern") => Some(Modifier::Extern),
            ("storage_class_specifier", "inline") => Some(Modifier::Inline),
            _ => None,
        })
        .collect()
}

fn parameter_list(list: Node, source: &str) -> Vec<Parameter> {
    let declared: Vec<Node> = children(list)
        .into_iter()
        .filter(|c| {
            matches!(
                c.kind(),
                "parameter_declaration" | "variadic_parameter" | "..."
            )
        })
        .collect();
    // `f(void)` declares no parameters.
    if let [only] = declared.as_slice() {
        if only.kind() == "parameter_declaration" && slice(*only, source).trim() == "void" {
            return Vec::new();
        }
    }
    declared
        .into_iter()
        .map(|c| match c.kind() {
            "variadic_parameter" | "..." => variadic(),
            _ => parameter(c, source),
        })
        .collect()
}

fn variadic() -> Parameter {
    Parameter {
        name: None,
        type_text: None,
        default: None,
        kind: ParameterKind::Variadic,
    }
}

fn parameter(node: Node, source: &str) -> Parameter {
    let name = node
        .child_by_field_name("declarator")
        .and_then(declared_name);
    let type_text = match name {
        Some(n) => format!(
            "{}{}",
            source
                .get(node.start_byte()..n.start_byte())
                .unwrap_or_default(),
            source
                .get(n.end_byte()..node.end_byte())
                .unwrap_or_default()
        ),
        None => slice(node, source).to_string(),
    };
    let type_text = type_text.trim();
    Parameter {
        name: name.map(|n| slice(n, source).to_string()),
        type_text: (!type_text.is_empty()).then(|| TypeText::syntax(type_text)),
        default: None,
        kind: ParameterKind::Positional,
    }
}

/// The identifier a parameter declarator declares, through `*`, `[]` and
/// function-pointer declarators.
fn declared_name(declarator: Node) -> Option<Node> {
    match declarator.kind() {
        "identifier" => Some(declarator),
        _ => declarator
            .child_by_field_name("declarator")
            .and_then(declared_name),
    }
}

fn header(start: usize, end: usize, source: &str) -> Option<String> {
    let text = source.get(start..end.max(start))?.trim();
    (!text.is_empty()).then(|| text.to_string())
}

fn children(node: Node) -> Vec<Node> {
    let mut cursor = node.walk();
    node.children(&mut cursor).collect()
}

fn slice<'a>(node: Node, source: &'a str) -> &'a str {
    source.get(node.byte_range()).unwrap_or_default()
}
