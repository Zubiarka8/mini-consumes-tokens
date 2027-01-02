//! What a file's own text proves about the names it uses: which ones it
//! declares, which ones it imports and under what alias, and the members and
//! bases of its contracts. [`Scope::evidence`] turns that into a
//! [`RelationTarget`]. What needs another file (the members of a base, what
//! an imported file exports again) is left to the index.

use std::collections::{HashMap, HashSet};

use mct_core::RelationTarget;
use tree_sitter::Node;

use crate::details::parameter_nodes;

#[derive(Default)]
struct Members<'a> {
    bases: Vec<&'a str>,
    /// State variables, constants and types: a name has one declaration.
    values: HashSet<&'a str>,
    types: HashSet<&'a str>,
    /// Functions, modifiers, events and errors, with the parameter count of
    /// each overload.
    callables: HashMap<&'a str, Vec<usize>>,
}

/// How a relation uses the name it gives.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Use {
    Type,
    Value,
    /// A call with this many arguments.
    Call(usize),
}

#[derive(Default)]
pub(crate) struct Scope<'a> {
    path: &'a str,
    /// `B` → `A` for `import {A as B}`, and `A` → `A` for `import {A}`.
    imported: HashMap<&'a str, &'a str>,
    /// `L` of `import * as L from "x"` and `import "x" as L`.
    namespaces: HashSet<&'a str>,
    /// `import "x";` brings in names the file does not list.
    imports_everything: bool,
    declared: HashSet<&'a str>,
    declared_types: HashSet<&'a str>,
    contracts: HashMap<&'a str, Members<'a>>,
}

impl<'a> Scope<'a> {
    pub(crate) fn of(root: Node<'a>, source: &'a str, path: &'a str) -> Self {
        let mut scope = Scope {
            path,
            ..Default::default()
        };
        let mut cursor = root.walk();
        for node in root.named_children(&mut cursor) {
            if node.kind() == "import_directive" {
                scope.import(node, source);
                continue;
            }
            let Some(name) = name_of(node, source) else {
                continue;
            };
            scope.declared.insert(name);
            match node.kind() {
                "contract_declaration" | "interface_declaration" | "library_declaration" => {
                    scope.declared_types.insert(name);
                }
                "struct_declaration" | "enum_declaration" | "user_defined_type_definition" => {
                    scope.declared_types.insert(name);
                    continue;
                }
                _ => continue,
            }
            let members = members(node, source);
            scope.contracts.insert(name, members);
        }
        scope
    }

    fn import(&mut self, node: Node<'a>, source: &'a str) {
        let bindings = import_bindings(node, source);
        self.imports_everything |= bindings.is_empty();
        for (original, local) in bindings {
            match original {
                Some(original) => {
                    self.imported.insert(local, original);
                }
                None => {
                    self.namespaces.insert(local);
                }
            }
        }
    }

    /// The name a declaration has where it is declared: `A` for the `B` of
    /// `import {A as B}`.
    pub(crate) fn original(&self, name: &'a str) -> &'a str {
        self.imported.get(name).copied().unwrap_or(name)
    }

    pub(crate) fn is_namespace(&self, name: &str) -> bool {
        self.namespaces.contains(name)
    }

    /// Whether `name` is a type whose members `name.member` reaches. An
    /// imported name counts: members of an imported constant are rare.
    pub(crate) fn is_type(&self, name: &str, contract: Option<&str>) -> bool {
        self.declared_types.contains(name)
            || self.imported.contains_key(name)
            || contract == Some(name)
            || self
                .members(contract)
                .is_some_and(|m| m.types.contains(name) || m.bases.contains(&name))
    }

    /// Whether the file itself declares or imports `name`.
    pub(crate) fn knows(&self, name: &str, contract: Option<&str>) -> bool {
        self.declared.contains(name)
            || self.imported.contains_key(name)
            || self
                .members(contract)
                .is_some_and(|m| m.values.contains(name) || m.callables.contains_key(name))
    }

    /// The one contract `super` can name, when `contract` has a single base.
    pub(crate) fn only_base(&self, contract: Option<&str>) -> Option<&'a str> {
        match self.members(contract)?.bases.as_slice() {
            [base] => Some(self.original(base)),
            _ => None,
        }
    }

    fn members(&self, contract: Option<&str>) -> Option<&Members<'a>> {
        self.contracts.get(contract?)
    }

    /// Where the bare `name`, written in `contract`, is declared.
    pub(crate) fn evidence(&self, name: &str, contract: Option<&str>, used: Use) -> RelationTarget {
        let members = self.members(contract);
        let inherits = members.is_some_and(|m| !m.bases.is_empty());
        if let (Some(contract), Some(members)) = (contract, members) {
            // A base can add an overload, never a second variable or type.
            let own = members.values.contains(name)
                || members.callables.get(name).is_some_and(|overloads| {
                    !inherits || matches!(used, Use::Call(n) if overloads.contains(&n))
                });
            if own {
                return RelationTarget {
                    qualifier: Some(contract.to_string()),
                    path: Some(self.path.to_string()),
                    ..Default::default()
                };
            }
            if members.callables.contains_key(name) {
                return RelationTarget::default();
            }
        }
        // An inherited member hides a name of the file, except that no method
        // or field is ever a type.
        let is_base = members.is_some_and(|m| m.bases.contains(&name));
        let top_level = !inherits || is_base || used == Use::Type;
        if self.declared.contains(name) {
            return RelationTarget {
                path: (!inherits || is_base).then(|| self.path.to_string()),
                top_level,
                ..Default::default()
            };
        }
        if self.imported.contains_key(name) || contract.is_none() {
            return RelationTarget {
                top_level,
                ..Default::default()
            };
        }
        if self.imports_everything {
            return RelationTarget {
                top_level: used == Use::Type,
                ..Default::default()
            };
        }
        // Neither declared nor imported here: inherited, or a built-in.
        RelationTarget {
            qualifier: contract.map(str::to_string),
            ..Default::default()
        }
    }
}

/// The names an import binds, as (original, local): no original for a whole
/// file (`* as L`, `"x" as L`), nothing at all for `import "x";`.
pub(crate) fn import_bindings<'a>(
    node: Node<'a>,
    source: &'a str,
) -> Vec<(Option<&'a str>, &'a str)> {
    let mut found: Vec<(Option<&str>, &str)> = Vec::new();
    let mut named = false;
    let mut cursor = node.walk();
    let mut more = cursor.goto_first_child();
    while more {
        let name = text(cursor.node(), source);
        match cursor.field_name() {
            Some("import_name") => {
                found.push((Some(name), name));
                named = true;
            }
            Some("alias") => match found.last_mut() {
                Some(last) if named => last.1 = name,
                _ => found.push((None, name)),
            },
            _ => {}
        }
        more = cursor.goto_next_sibling();
    }
    found
}

fn members<'a>(contract: Node<'a>, source: &'a str) -> Members<'a> {
    let mut found = Members::default();
    let mut cursor = contract.walk();
    for child in contract.named_children(&mut cursor) {
        if let Some(base) = child.child_by_field_name("ancestor") {
            found.bases.push(last_segment(text(base, source)));
        }
    }
    let Some(body) = contract.child_by_field_name("body") else {
        return found;
    };
    let mut cursor = body.walk();
    for member in body.named_children(&mut cursor) {
        let Some(name) = name_of(member, source) else {
            continue;
        };
        match member.kind() {
            "function_definition"
            | "modifier_definition"
            | "event_definition"
            | "error_declaration" => found
                .callables
                .entry(name)
                .or_default()
                .push(parameter_nodes(member).len()),
            "state_variable_declaration" => {
                found.values.insert(name);
            }
            _ => {
                found.values.insert(name);
                found.types.insert(name);
            }
        }
    }
    found
}

/// `C` of `a.b.C`.
pub(crate) fn last_segment(path: &str) -> &str {
    path.rsplit('.').next().unwrap_or_default().trim()
}

fn name_of<'a>(node: Node<'a>, source: &'a str) -> Option<&'a str> {
    node.child_by_field_name("name").map(|n| text(n, source))
}

fn text<'a>(node: Node, source: &'a str) -> &'a str {
    source.get(node.byte_range()).unwrap_or_default()
}
