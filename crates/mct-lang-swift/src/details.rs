//! Declaration details (ADR-034) read from a Swift function, initializer,
//! subscript or deinitializer: its header without attributes or body, the
//! parameters (internal names, types, defaults, `T...` as variadic), the
//! return type after `->`, generic parameters, the written access level and
//! modifiers. Nothing is inferred: no access keyword records no visibility.

use mct_core::{Modifier, Parameter, ParameterKind, SymbolDetail, SymbolId, TypeText, Visibility};
use tree_sitter::Node;

pub(crate) fn callable_detail(node: Node, symbol: SymbolId, source: &str) -> SymbolDetail {
    let children = children(node);
    let body_start = children
        .iter()
        .find(|c| c.kind() == "function_body")
        .map_or(node.end_byte(), |b| b.start_byte());
    let return_type = children
        .iter()
        .position(|c| c.kind() == "->")
        .and_then(|at| children.get(at + 1))
        .map(|t| TypeText::syntax(slice(*t, source)));
    let generics = children
        .iter()
        .find(|c| c.kind() == "type_parameters")
        .map(|g| slice(*g, source).to_string());
    let (visibility, modifiers) = modifiers(node, source);
    SymbolDetail {
        symbol,
        signature: header(node, body_start, source),
        parameters: parameters(&children, source),
        parameters_known: true,
        return_type,
        visibility,
        modifiers,
        generics,
    }
}

/// Each `parameter` in order. A default value is the `default_value`
/// sibling that follows it, before the next comma.
fn parameters(children: &[Node], source: &str) -> Vec<Parameter> {
    let mut out: Vec<Parameter> = Vec::new();
    for child in children {
        match child.kind() {
            "parameter" => {
                let parts = self::children(*child);
                let name = parts
                    .iter()
                    .find(|p| p.kind() == "simple_identifier" && is_field(*child, **p, "name"))
                    .map(|n| slice(*n, source).to_string());
                let type_text = parts
                    .iter()
                    .position(|p| p.kind() == ":")
                    .and_then(|at| parts.get(at + 1))
                    .map(|t| TypeText::syntax(slice(*t, source)));
                let variadic = parts.iter().any(|p| p.kind() == "...");
                out.push(Parameter {
                    name: name.filter(|n| n != "_"),
                    type_text,
                    default: None,
                    kind: if variadic {
                        ParameterKind::Variadic
                    } else {
                        ParameterKind::Positional
                    },
                });
            }
            _ if is_field(child.parent().unwrap_or(*child), *child, "default_value") => {
                if let Some(last) = out.last_mut() {
                    last.default = Some(slice(*child, source).to_string());
                }
            }
            _ => {}
        }
    }
    out
}

fn is_field(parent: Node, child: Node, field: &str) -> bool {
    let mut cursor = parent.walk();
    let found = parent
        .children_by_field_name(field, &mut cursor)
        .any(|c| c.id() == child.id());
    found
}

fn modifiers(node: Node, source: &str) -> (Option<Visibility>, Vec<Modifier>) {
    let mut visibility = None;
    let mut out = Vec::new();
    for child in children(node) {
        match child.kind() {
            "async" => out.push(Modifier::Async),
            "modifiers" => {
                for m in children(child) {
                    match slice(m, source) {
                        "public" => visibility = Some(Visibility::Public),
                        "open" => {
                            visibility = Some(Visibility::Public);
                            out.push(Modifier::Open);
                        }
                        "internal" => visibility = Some(Visibility::Internal),
                        "fileprivate" => visibility = Some(Visibility::FilePrivate),
                        "private" => visibility = Some(Visibility::Private),
                        "static" | "class" => out.push(Modifier::Static),
                        "override" => out.push(Modifier::Override),
                        "final" => out.push(Modifier::Final),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    out.sort();
    out.dedup();
    (visibility, out)
}

/// `node`'s text up to `end`, without the attributes in its modifiers.
fn header(node: Node, end: usize, source: &str) -> Option<String> {
    let mut text = String::new();
    let mut at = node.start_byte();
    for child in children(node) {
        if child.kind() != "modifiers" {
            continue;
        }
        for attribute in children(child)
            .into_iter()
            .filter(|c| c.kind() == "attribute")
        {
            text.push_str(source.get(at..attribute.start_byte()).unwrap_or_default());
            at = attribute.end_byte();
        }
    }
    text.push_str(source.get(at..end).unwrap_or_default());
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_string())
}

fn children(node: Node) -> Vec<Node> {
    let mut cursor = node.walk();
    node.children(&mut cursor).collect()
}

fn slice<'a>(node: Node, source: &'a str) -> &'a str {
    source.get(node.byte_range()).unwrap_or_default()
}
