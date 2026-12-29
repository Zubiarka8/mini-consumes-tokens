//! Which identifiers use a name of the package as a value.

use std::collections::HashSet;

use tree_sitter::Node;

fn text<'a>(node: Node, source: &'a str) -> &'a str {
    node.utf8_text(source.as_bytes()).unwrap_or_default()
}

/// Adds every name `node` declares below package level: parameters, results,
/// `:=`, `var` and `const` names, `range`, `select` and type-switch
/// variables, in any nested function. Scopes are not told apart, so a name
/// declared anywhere in a function is never read as the package's there.
pub(crate) fn bound_names(node: Node, source: &str, out: &mut HashSet<String>, depth: u32) {
    if depth >= mct_core::MAX_TRAVERSAL_DEPTH {
        return;
    }
    declared_here(node, source, out);
    for child in node.named_children(&mut node.walk()) {
        bound_names(child, source, out, depth + 1);
    }
}

/// Adds the names `node` itself declares.
fn declared_here(node: Node, source: &str, out: &mut HashSet<String>) {
    let field = match node.kind() {
        "parameter_declaration" | "variadic_parameter_declaration" | "var_spec" | "const_spec" => {
            Some("name")
        }
        "short_var_declaration" | "range_clause" | "receive_statement" => Some("left"),
        "type_switch_statement" => Some("alias"),
        _ => None,
    };
    if let Some(field) = field {
        for declared in node.children_by_field_name(field, &mut node.walk()) {
            if declared.kind() == "identifier" {
                out.insert(text(declared, source).to_string());
            }
            for name in declared.named_children(&mut declared.walk()) {
                if name.kind() == "identifier" {
                    out.insert(text(name, source).to_string());
                }
            }
        }
    }
}

/// Whether `operand` is in the value of the `:=` that declares its own name,
/// where the name still has its outer meaning: the package in `assert :=
/// assert.New(t)`.
pub(crate) fn in_own_declaration(operand: Node, source: &str) -> bool {
    let name = text(operand, source);
    let mut node = operand;
    while let Some(parent) = node.parent() {
        match parent.kind() {
            "short_var_declaration" => {
                return parent.child_by_field_name("right") == Some(node)
                    && declares(parent, name, source)
            }
            "block" | "source_file" => return false,
            _ => node = parent,
        }
    }
    false
}

fn declares(declaration: Node, name: &str, source: &str) -> bool {
    declaration.child_by_field_name("left").is_some_and(|left| {
        left.named_children(&mut left.walk())
            .any(|n| n.kind() == "identifier" && text(n, source) == name)
    })
}

/// Whether every declaration of `name` below `node` is a `:=` whose value
/// uses that name, as in `assert := assert.New(t)`: then nothing but the
/// package gives the first one its value. `item := item.Copy()` in a loop
/// over `item` has another declaration.
pub(crate) fn only_declared_from_itself(node: Node, name: &str, source: &str, depth: u32) -> bool {
    if depth >= mct_core::MAX_TRAVERSAL_DEPTH {
        return false;
    }
    let from_itself = node.kind() == "short_var_declaration"
        && node
            .child_by_field_name("right")
            .is_some_and(|right| uses(right, name, source, depth + 1));
    if !from_itself {
        let mut own = HashSet::new();
        declared_here(node, source, &mut own);
        if own.contains(name) {
            return false;
        }
    }
    let mut cursor = node.walk();
    let children: Vec<_> = node.named_children(&mut cursor).collect();
    children
        .into_iter()
        .all(|child| only_declared_from_itself(child, name, source, depth + 1))
}

fn uses(node: Node, name: &str, source: &str, depth: u32) -> bool {
    if depth >= mct_core::MAX_TRAVERSAL_DEPTH {
        return false;
    }
    if matches!(node.kind(), "identifier" | "package_identifier") {
        return text(node, source) == name;
    }
    let mut cursor = node.walk();
    let children: Vec<_> = node.named_children(&mut cursor).collect();
    children
        .into_iter()
        .any(|child| uses(child, name, source, depth + 1))
}

/// Whether the identifier `node` is an expression, not the name a
/// declaration gives, the key of a composite literal (which may be a field)
/// or the callee of a call.
pub(crate) fn is_value(node: Node) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    let is_field = |name: &str| {
        parent
            .children_by_field_name(name, &mut parent.walk())
            .any(|n| n.id() == node.id())
    };
    match parent.kind() {
        "parameter_declaration"
        | "variadic_parameter_declaration"
        | "type_parameter_declaration"
        | "field_declaration"
        | "var_spec"
        | "const_spec" => !is_field("name"),
        "literal_element" => !parent.parent().is_some_and(|element| {
            element.kind() == "keyed_element"
                && element.named_child(0).map(|key| key.id()) == Some(parent.id())
        }),
        "keyed_element" => parent.named_child(0).map(|key| key.id()) != Some(node.id()),
        _ => !is_callee(node),
    }
}

/// Whether `node` is what a call calls, type arguments included. `f[x](y)`
/// may index `f` or instantiate it: no call of `f` is recorded, so it is a
/// value there.
pub(crate) fn is_callee(node: Node) -> bool {
    let mut callee = node;
    while let Some(parent) = callee.parent() {
        match parent.kind() {
            "call_expression" => {
                return parent
                    .child_by_field_name("function")
                    .is_some_and(|f| f.id() == callee.id())
            }
            "type_instantiation_expression" | "parenthesized_expression"
                if parent.named_child(0).map(|c| c.id()) == Some(callee.id()) =>
            {
                callee = parent;
            }
            _ => return false,
        }
    }
    false
}

/// The names Go declares for every file, which a package rarely redeclares.
pub(crate) const PREDECLARED_VALUES: &[&str] = &[
    "_", "append", "cap", "clear", "close", "complex", "copy", "delete", "false", "imag", "iota",
    "len", "make", "max", "min", "new", "nil", "panic", "print", "println", "real", "recover",
    "true",
];
