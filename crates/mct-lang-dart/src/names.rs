//! What a written name can reach: how a call or a reference is spelled
//! ([`Reach`]), and the evidence the whole file gives about its target.
//!
//! Dart looks a bare name up in the blocks around it, then in the members the
//! enclosing type declares, then in the library, then in its imports, and
//! only then among inherited members. Each rule below follows that order and
//! leaves the relation unqualified where the file alone does not decide.

use std::collections::{HashMap, HashSet};

use mct_core::{ParsedFile, RelationTarget, SymbolId, SymbolKind};
use tree_sitter::Node;

/// How the source reaches a name.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Reach<'a> {
    /// `name`, with nothing before it.
    Bare,
    /// A name some block or parameter of the declaration binds, perhaps not
    /// one around this site: [`bound_names`] does not tell them apart.
    Local,
    /// `Type.name`.
    Type(&'a str),
    /// `p.Type.name`, `p` an import prefix: a type of another file.
    ImportedType(&'a str),
    /// `this.name`.
    This,
    /// `p.name`, `p` an import prefix.
    Prefix(&'a str),
    /// `x.name`: the type of `x` is unknown.
    Unknown,
}

/// A relation whose target is decided once the whole file is read.
pub(crate) struct Site<'a> {
    pub relation: usize,
    pub name: &'a str,
    pub reach: Reach<'a>,
    /// The type whose member the site is in.
    pub parent: Option<&'a str>,
    /// Inside a type, named or not: a bare name may be an inherited member.
    pub in_type: bool,
}

/// What the imports of the file say about names.
#[derive(Default)]
pub(crate) struct Imports<'a> {
    /// Import prefix to whether every library behind it is the SDK's.
    pub prefixes: HashMap<&'a str, bool>,
    /// Names an SDK library is imported for (`import 'dart:math' show max`).
    pub sdk_names: HashSet<&'a str>,
    /// The library has other files (`part`, `part of`), which may declare
    /// any top-level name.
    pub has_parts: bool,
}

/// `dart:` libraries that are never part of an indexed project. `dart:ui` is
/// not here: a project can hold its source.
pub(crate) fn is_sdk_library(uri: &str) -> bool {
    matches!(
        uri.strip_prefix("dart:"),
        Some(
            "async"
                | "collection"
                | "convert"
                | "core"
                | "developer"
                | "ffi"
                | "html"
                | "io"
                | "isolate"
                | "js"
                | "js_interop"
                | "js_interop_unsafe"
                | "js_util"
                | "math"
                | "mirrors"
                | "typed_data"
        )
    )
}

/// `dart:core` names in nearly every file: a reference to one says nothing.
pub(crate) fn is_builtin(name: &str) -> bool {
    matches!(
        name,
        "int"
            | "double"
            | "num"
            | "bool"
            | "String"
            | "Object"
            | "Null"
            | "Never"
            | "Function"
            | "dynamic"
            | "override"
            | "_"
    )
}

/// Whether `name` is spelled as a type (`UpperCamelCase`, as Dart's own
/// lints require). `MAX` and `IO` may be a constant or a prefix, so they are
/// not.
pub(crate) fn is_type_name(name: &str) -> bool {
    let name = name.trim_start_matches(['_', '$']);
    name.starts_with(char::is_uppercase)
        && (name.chars().count() == 1 || name.contains(char::is_lowercase))
}

/// The names the parameters, locals, patterns and local functions inside
/// `node` bind. One set for the whole declaration: a name bound in any of its
/// blocks is taken as a local in all of them.
pub(crate) fn bound_names<'a>(node: Node<'a>, source: &'a str) -> HashSet<&'a str> {
    let mut bound = HashSet::new();
    let mut cursor = node.walk();
    // The kinds of the nodes around the cursor, innermost last.
    let mut around = vec![""];
    loop {
        let current = cursor.node();
        if matches!(current.kind(), "identifier" | "type_identifier") {
            let field = cursor.field_name();
            let parent = around.last().copied().unwrap_or_default();
            let grandparent = around.iter().rev().nth(1).copied().unwrap_or_default();
            let binds = match parent {
                "formal_parameter"
                | "field_formal_parameter"
                | "super_formal_parameter"
                | "variable_pattern"
                | "initialized_variable_declaration"
                | "for_statement"
                | "for_element" => {
                    field == Some("name")
                        || (field.is_none()
                            && matches!(parent, "formal_parameter" | "variable_pattern"))
                }
                "catch_clause" => true,
                "initialized_identifier" => {
                    field == Some("name") && grandparent == "initialized_variable_declaration"
                }
                "function_signature" => {
                    field == Some("name") && around.contains(&"local_function_declaration")
                }
                "list_pattern" | "record_pattern" | "object_pattern" | "rest_pattern" => {
                    current.kind() == "identifier"
                }
                _ => false,
            };
            if binds {
                bound.insert(current.utf8_text(source.as_bytes()).unwrap_or_default());
            }
        }
        if cursor.goto_first_child() {
            around.push(current.kind());
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return bound;
            }
            around.pop();
        }
    }
}

/// The evidence of every site, read from what the file declares and imports.
/// `constructors` are the named ones, which a bare name never reaches;
/// `aliases` maps a `typedef` to the type it names.
pub(crate) fn targets(
    sites: Vec<Site>,
    parsed: &ParsedFile,
    imports: &Imports,
    constructors: &HashSet<SymbolId>,
    aliases: &HashMap<&str, &str>,
    path: &str,
) -> Vec<RelationTarget> {
    let mut top_level: HashMap<&str, SymbolKind> = HashMap::new();
    let mut members: HashSet<(&str, &str)> = HashSet::new();
    for symbol in &parsed.symbols {
        match (symbol.parent.as_deref(), symbol.kind) {
            (_, SymbolKind::Module) => {}
            (None, kind) => {
                top_level.insert(&symbol.name, kind);
            }
            (Some(parent), SymbolKind::Method | SymbolKind::Field | SymbolKind::Constant)
                if parent != symbol.name && !constructors.contains(&symbol.id) =>
            {
                members.insert((parent, &symbol.name));
            }
            _ => {}
        }
    }
    let here = || Some(path.to_string());
    sites
        .into_iter()
        .filter_map(|site| {
            let name = site.name;
            let mut target = RelationTarget {
                relation: site.relation,
                ..Default::default()
            };
            match site.reach {
                Reach::This => target.qualifier = Some(site.parent?.to_string()),
                Reach::Type(written) => {
                    let owner = aliased(written, aliases);
                    match top_level.get(owner) {
                        Some(SymbolKind::Class | SymbolKind::Trait | SymbolKind::Enum) => {
                            target.qualifier = Some(owner.to_string());
                            target.path = here();
                        }
                        // A value, or an alias of no named type.
                        Some(_) => return None,
                        None => target.qualifier = Some(owner.to_string()),
                    }
                }
                Reach::ImportedType(owner) => target.qualifier = Some(owner.to_string()),
                Reach::Prefix(prefix) => {
                    target.top_level = true;
                    target.external = imports.prefixes.get(prefix) == Some(&true);
                }
                Reach::Bare => match site.parent.filter(|p| members.contains(&(*p, name))) {
                    Some(parent) => {
                        target.qualifier = Some(parent.to_string());
                        target.path = here();
                    }
                    None if top_level.contains_key(name) => {
                        target.top_level = true;
                        target.path = here();
                    }
                    None => {
                        target.external = !imports.has_parts && imports.sdk_names.contains(name);
                        // In a type, a lowercase name may be inherited.
                        target.top_level = !site.in_type || is_type_name(name);
                    }
                },
                Reach::Local | Reach::Unknown => return None,
            }
            let empty = RelationTarget {
                relation: site.relation,
                ..Default::default()
            };
            (target != empty).then_some(target)
        })
        .collect()
}

/// The type `name` stands for, through the aliases of the file.
fn aliased<'n>(name: &'n str, aliases: &HashMap<&'n str, &'n str>) -> &'n str {
    let mut name = name;
    // Bounded: `typedef A = B; typedef B = A;` parses.
    for _ in 0..aliases.len() {
        match aliases.get(name) {
            Some(target) => name = target,
            None => break,
        }
    }
    name
}
