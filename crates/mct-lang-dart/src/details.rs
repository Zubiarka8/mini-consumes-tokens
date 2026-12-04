//! Declaration details (ADR-034) of a Dart function, method, constructor,
//! getter, setter or operator: the header as written up to the end of the
//! parameter list, the parameters with their type and default, the return
//! type, the type parameters and the visibility (a name starting with `_`
//! is library-private).
//!
//! Parameter kinds: a required or `[optional]` positional parameter is
//! `Positional`; a `{named}` one, `required` or not, is `KeywordOnly`.
//! `this.x` and `super.x` take the name `x` and have no written type.

use mct_core::{
    Parameter, ParameterKind, Provenance, SymbolDetail, SymbolId, TypeText, Visibility,
};
use tree_sitter::Node;

/// The details of a callable whose header starts at `start` (the member or
/// function declaration, so modifiers are included) and whose signature
/// node is `signature`.
pub(crate) fn callable_detail(
    start: Node,
    signature: Node,
    name: &str,
    symbol: SymbolId,
    source: &str,
) -> SymbolDetail {
    // By kind: the grammar also tags `<T>` with the `parameters` field.
    let parameters = first_named(signature, "formal_parameter_list");
    let end = parameters.map_or(signature.end_byte(), |p| p.end_byte());
    SymbolDetail {
        symbol,
        signature: header(source, start.start_byte(), end),
        // A getter declares no parameters; every other callable lists them.
        parameters_known: parameters.is_some() || signature.kind() == "getter_signature",
        parameters: parameters.map(|p| list(p, source)).unwrap_or_default(),
        return_type: signature
            .child_by_field_name("return_type")
            .or_else(|| first_named(signature, "type"))
            .filter(|_| signature.kind() != "constructor_signature")
            .map(|t| syntax(text(t, source))),
        generics: first_named(signature, "type_parameters").map(|g| text(g, source).to_string()),
        visibility: Some(visibility(name)),
        ..Default::default()
    }
}

/// The details of `name = (x) => …` (a closure bound to a variable): the
/// header runs from the declaration to the end of the parameter list.
pub(crate) fn closure_detail(
    start: Node,
    function: Node,
    name: &str,
    symbol: SymbolId,
    source: &str,
) -> SymbolDetail {
    let parameters = function.child_by_field_name("parameters");
    let end = parameters.map_or(function.start_byte(), |p| p.end_byte());
    SymbolDetail {
        symbol,
        signature: header(source, start.start_byte(), end),
        parameters_known: parameters.is_some(),
        parameters: parameters.map(|p| list(p, source)).unwrap_or_default(),
        visibility: Some(visibility(name)),
        ..Default::default()
    }
}

/// `Dog._internal` and `_helper` are private; the last segment decides.
fn visibility(name: &str) -> Visibility {
    let last = name.rsplit('.').next().unwrap_or(name);
    if last.starts_with('_') {
        Visibility::Private
    } else {
        Visibility::Public
    }
}

/// The parameters of a `formal_parameter_list`, in order.
fn list(parameters: Node, source: &str) -> Vec<Parameter> {
    let mut out = Vec::new();
    let mut cursor = parameters.walk();
    for child in parameters.named_children(&mut cursor) {
        match child.kind() {
            "formal_parameter" => out.extend(parameter(child, ParameterKind::Positional, source)),
            "optional_formal_parameters" => optional(child, source, &mut out),
            _ => {}
        }
    }
    out
}

/// `[int b = 2]` or `{required int a, bool c = false}`: a default value is
/// the `default_value` field right after its parameter.
fn optional(group: Node, source: &str, out: &mut Vec<Parameter>) {
    let named = text(group, source).starts_with('{');
    let kind = if named {
        ParameterKind::KeywordOnly
    } else {
        ParameterKind::Positional
    };
    let mut cursor = group.walk();
    if !cursor.goto_first_child() {
        return;
    }
    let mut last_was_parameter = false;
    loop {
        let node = cursor.node();
        if cursor.field_name() == Some("default_value") {
            if let (true, Some(previous)) = (last_was_parameter, out.last_mut()) {
                previous.default = Some(text(node, source).to_string());
            }
            last_was_parameter = false;
        } else if node.kind() == "formal_parameter" {
            out.extend(parameter(node, kind, source));
            last_was_parameter = true;
        }
        if !cursor.goto_next_sibling() {
            break;
        }
    }
}

fn parameter(node: Node, kind: ParameterKind, source: &str) -> Option<Parameter> {
    // `this.x` / `super.x` keep their name inside a nested node.
    let holder = ["field_formal_parameter", "super_formal_parameter"]
        .iter()
        .find_map(|k| first_named(node, k))
        .unwrap_or(node);
    let name = holder
        .child_by_field_name("name")
        .or_else(|| {
            let mut cursor = holder.walk();
            let found = holder
                .named_children(&mut cursor)
                .filter(|c| c.kind() == "identifier")
                .last();
            found
        })
        .map(|n| text(n, source).to_string());
    let type_text = first_named(holder, "type")
        .or_else(|| first_named(node, "type"))
        .map(|t| syntax(text(t, source)));
    Some(Parameter {
        name,
        type_text,
        default: None,
        kind,
    })
}

fn header(source: &str, start: usize, end: usize) -> Option<String> {
    source
        .get(start..end.max(start))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn syntax(text: &str) -> TypeText {
    TypeText {
        text: text.to_string(),
        provenance: Provenance::Syntax,
    }
}

fn text<'s>(node: Node, source: &'s str) -> &'s str {
    node.utf8_text(source.as_bytes()).unwrap_or_default()
}

fn first_named<'t>(node: Node<'t>, kind: &str) -> Option<Node<'t>> {
    let mut cursor = node.walk();
    let found = node.named_children(&mut cursor).find(|c| c.kind() == kind);
    found
}
