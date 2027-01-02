//! What a file's own text proves about the names it uses: which ones it
//! declares, which ones it imports and under what alias, and the members and
//! bases of its contracts. [`Scope::evidence`] turns that into a
//! [`RelationTarget`]. What needs another file (the members of a base, what
//! an imported file exports again) is left to the index.

use std::collections::{HashMap, HashSet};

use mct_core::RelationTarget;
use tree_sitter::Node;

use crate::details::parameter_nodes;

/// A type as written, and where the value lives (`storage`, `memory` or
/// `calldata`, empty for a value type).
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Typed {
    text: String,
    location: &'static str,
}

impl Typed {
    pub(crate) fn new(text: &str, location: &str) -> Self {
        let text = text.trim();
        // `uint` is `uint256`, also in `uint[]`.
        let text = match text.strip_prefix("uint").or(text.strip_prefix("int")) {
            Some(rest) if rest.is_empty() || rest.starts_with('[') => {
                let word = &text[..text.len() - rest.len()];
                format!("{word}256{rest}")
            }
            _ => text.to_string(),
        };
        let location = match location {
            "storage" => "storage",
            "memory" => "memory",
            "calldata" => "calldata",
            _ => "",
        };
        Typed { text, location }
    }

    /// The type a parameter or variable declaration writes.
    pub(crate) fn of(declaration: Node, source: &str) -> Option<Self> {
        let written = declaration.child_by_field_name("type")?;
        let location = declaration.child_by_field_name("location");
        Some(Typed::new(
            text(written, source),
            location.map_or("", |l| text(l, source)),
        ))
    }

    /// Whether a parameter of this type surely takes `argument`. `false` also
    /// means "not known": only the plainest conversions are listed.
    fn takes(&self, argument: &Typed) -> bool {
        let converts = self.text == argument.text
            || (self.text == "address" && argument.text == "address payable")
            || (argument.text == NUMBER && matches!(self.text.as_str(), "uint256" | "int256"));
        converts
            && match self.location {
                "storage" | "calldata" => self.location == argument.location,
                _ => true,
            }
    }
}

/// The type of an integer literal, which converts to any integer it fits in.
pub(crate) const NUMBER: &str = "integer literal";

struct Overload {
    parameters: Vec<Option<Typed>>,
    visibility: String,
}

impl Overload {
    /// Whether a call with these arguments is surely accepted. The compiler
    /// rejects a call that two overloads accept, so this one is then the only
    /// one, inherited ones included.
    fn accepts(&self, arguments: &[Option<Typed>], external: bool) -> bool {
        let visible = if external {
            !matches!(self.visibility.as_str(), "internal" | "private")
        } else {
            self.visibility != "external"
        };
        visible
            && self.parameters.len() == arguments.len()
            && self.parameters.iter().zip(arguments).all(|pair| {
                matches!(pair, (Some(parameter), Some(argument)) if parameter.takes(argument))
            })
    }
}

#[derive(Default)]
struct Members<'a> {
    bases: Vec<&'a str>,
    /// State variables, constants and types: a name has one declaration.
    values: HashMap<&'a str, Option<Typed>>,
    types: HashSet<&'a str>,
    /// Functions, modifiers, events and errors.
    callables: HashMap<&'a str, Vec<Overload>>,
}

impl Members<'_> {
    fn declares(&self, name: &str) -> bool {
        self.values.contains_key(name) || self.callables.contains_key(name)
    }
}

/// How a relation uses the name it gives. Functions and events can be
/// overloaded, and a base may hold an overload this file does not show, so a
/// call needs more proof than the other uses: an overloaded name is an error
/// when it is not called.
#[derive(Clone, Copy)]
pub(crate) enum Use<'u> {
    Type,
    Value,
    /// A modifier or a base constructor, which have no overloads.
    Once,
    Call(&'u [Option<Typed>]),
    /// `this.f(…)`.
    ExternalCall(&'u [Option<Typed>]),
}

impl<'u> Use<'u> {
    fn arguments(self) -> Option<&'u [Option<Typed>]> {
        match self {
            Use::Call(list) | Use::ExternalCall(list) => Some(list),
            Use::Type | Use::Value | Use::Once => None,
        }
    }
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
    /// `import {A as B}`, unless `contract` declares a `B` of its own.
    pub(crate) fn original(&self, name: &'a str, contract: Option<&str>) -> &'a str {
        if self.is_member(name, contract) {
            return name;
        }
        self.imported.get(name).copied().unwrap_or(name)
    }

    pub(crate) fn is_namespace(&self, name: &str, contract: Option<&str>) -> bool {
        self.namespaces.contains(name) && !self.is_member(name, contract)
    }

    /// Whether `contract` itself declares `name`, which hides the file's.
    pub(crate) fn is_member(&self, name: &str, contract: Option<&str>) -> bool {
        self.members(contract).is_some_and(|m| m.declares(name))
    }

    /// Whether `name` is a type whose members `name.member` reaches. An
    /// imported name counts: members of an imported constant are rare.
    pub(crate) fn is_type(&self, name: &str, contract: Option<&str>) -> bool {
        if self.is_member(name, contract) {
            return self
                .members(contract)
                .is_some_and(|m| m.types.contains(name));
        }
        self.declared_types.contains(name)
            || self.imported.contains_key(name)
            || contract == Some(name)
            || self
                .members(contract)
                .is_some_and(|m| m.bases.contains(&name))
    }

    /// Whether the file itself declares or imports `name`.
    pub(crate) fn knows(&self, name: &str, contract: Option<&str>) -> bool {
        self.declared.contains(name)
            || self.imported.contains_key(name)
            || self.is_member(name, contract)
    }

    /// The type of `contract`'s own state variable `name`.
    pub(crate) fn variable_type(&self, name: &str, contract: Option<&str>) -> Option<Typed> {
        self.members(contract)?.values.get(name)?.clone()
    }

    /// The contract that `super` names, when `contract` has a single base. A
    /// call may reach an overload further up, which a member of the base hides
    /// in the index, unless the base is known to inherit nothing.
    pub(crate) fn only_base(&self, contract: Option<&str>, used: Use) -> Option<&'a str> {
        let [base] = self.members(contract)?.bases.as_slice() else {
            return None;
        };
        let all_known = used.arguments().is_none()
            || self.members(Some(base)).is_some_and(|m| m.bases.is_empty());
        all_known.then(|| self.original(base, None))
    }

    fn members(&self, contract: Option<&str>) -> Option<&Members<'a>> {
        self.contracts.get(contract?)
    }

    /// Where the bare `name`, written in `contract`, is declared.
    pub(crate) fn evidence(&self, name: &str, contract: Option<&str>, used: Use) -> RelationTarget {
        let members = self.members(contract);
        let inherits = members.is_some_and(|m| !m.bases.is_empty());
        if let (Some(contract), Some(members)) = (contract, members) {
            if members.declares(name) {
                let external = matches!(used, Use::ExternalCall(_));
                let own = match (members.callables.get(name), used.arguments()) {
                    (Some(overloads), Some(arguments)) if inherits => overloads
                        .iter()
                        .any(|overload| overload.accepts(arguments, external)),
                    _ => true,
                };
                if !own {
                    return RelationTarget::default();
                }
                return RelationTarget {
                    qualifier: Some(contract.to_string()),
                    path: Some(self.path.to_string()),
                    ..Default::default()
                };
            }
        }
        // An inherited member hides a name of the file, except that no method
        // or field is ever a type.
        let is_base = members.is_some_and(|m| m.bases.contains(&name));
        let top_level = !inherits || is_base || matches!(used, Use::Type);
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
                top_level: matches!(used, Use::Type),
                ..Default::default()
            };
        }
        // Neither declared nor imported here: inherited, or a built-in. The
        // index stops at the nearest base with the name, which may not hold
        // the overload a call needs.
        if inherits && used.arguments().is_some() {
            return RelationTarget::default();
        }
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
            | "error_declaration" => found.callables.entry(name).or_default().push(Overload {
                parameters: parameter_nodes(member)
                    .into_iter()
                    .map(|parameter| Typed::of(parameter, source))
                    .collect(),
                visibility: visibility_of(member, source).to_string(),
            }),
            "state_variable_declaration" => {
                let typed = member
                    .child_by_field_name("type")
                    .map(|written| Typed::new(text(written, source), "storage"));
                found.values.insert(name, typed);
            }
            _ => {
                found.values.insert(name, None);
                found.types.insert(name);
            }
        }
    }
    found
}

fn visibility_of<'a>(member: Node<'a>, source: &'a str) -> &'a str {
    let mut cursor = member.walk();
    let written = member
        .named_children(&mut cursor)
        .find(|child| child.kind() == "visibility");
    written.map_or("", |v| text(v, source))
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
