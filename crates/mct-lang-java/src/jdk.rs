//! Which type names a Java file can only mean as the JDK's: those a
//! single-type import of a `java.` or `javax.` type binds
//! (`import java.util.List;`). A single-type import shadows every type of
//! the same package and every on-demand import (JLS §6.4.1), so `List.of()`
//! or `items.add()` on a `List items` there never reaches a repository type
//! named `List`.
//!
//! Not proven: a name the file also declares as a type or a type parameter
//! anywhere (a nested `class List` or `<Map>` shadows the import inside
//! it), two imports of one simple name, static and on-demand imports, and
//! `java.lang` names used without an import (`Math`, `String`), which a
//! class of the same package in another file can shadow.

use std::collections::{BTreeSet, HashMap, HashSet};

use mct_core::MAX_TRAVERSAL_DEPTH;
use tree_sitter::Node;

#[derive(Default)]
pub(crate) struct JdkImports {
    names: HashSet<String>,
    /// The package a single-type import names each other type from.
    /// `None` for one of the unnamed package.
    packages: HashMap<String, Option<String>>,
    /// Names whose package no plain use proves: bound by an ambiguous or a
    /// static import, or imported and declared here too.
    unproven: HashSet<String>,
    /// Types the file declares (type parameters included).
    declared: HashSet<String>,
    /// Types the file also names with a qualifier (`a.q.Item`): a variable's
    /// type keeps only the last name, so it can't tell which one it is.
    qualified: HashSet<String>,
    /// The file's own package, unless an on-demand import may bind a name.
    own: Option<String>,
}

#[derive(Default)]
struct Found {
    /// Name -> (single-type imports of it, from the JDK, package).
    imported: HashMap<String, (usize, bool, String)>,
    static_names: HashSet<String>,
    declared: HashSet<String>,
    qualified: HashSet<String>,
    package: Option<String>,
    on_demand: bool,
}

impl JdkImports {
    pub(crate) fn of(root: Node, source: &str) -> Self {
        let mut found = Found::default();
        if !collect(root, source, &mut found, 0) {
            return Self::default();
        }
        let mut imports = Self {
            own: found.package.filter(|_| !found.on_demand),
            unproven: found.static_names,
            qualified: found.qualified,
            ..Self::default()
        };
        for (name, (count, jdk, package)) in found.imported {
            if count != 1 || found.declared.contains(&name) {
                imports.unproven.insert(name);
            } else if jdk {
                imports.names.insert(name);
            } else {
                imports
                    .packages
                    .insert(name, Some(package).filter(|p| !p.is_empty()));
            }
        }
        imports.declared = found.declared;
        imports
    }

    /// The package `name`, written alone, is declared in. A single-type
    /// import decides (like [`Self::is_jdk`], an inherited member type of the
    /// same name is not looked for). Otherwise it is the file's own package
    /// (JLS §6.5.5), unless a type around the use `inherits` member types.
    pub(crate) fn package(&self, name: &str, inherits: bool) -> Option<&str> {
        if let Some(package) = self.packages.get(name) {
            return package.as_deref();
        }
        if inherits || self.unproven.contains(name) || self.is_jdk(name) {
            return None;
        }
        self.own.as_deref()
    }

    /// [`Self::package`] for a type known only by its last name.
    pub(crate) fn package_of_last(&self, name: &str, inherits: bool) -> Option<&str> {
        (!self.qualified.contains(name))
            .then(|| self.package(name, inherits))
            .flatten()
    }

    /// The file imports or declares a type called `name`.
    pub(crate) fn names_type(&self, name: &str) -> bool {
        self.packages.contains_key(name) || self.is_jdk(name) || self.declared.contains(name)
    }

    /// A static import binds `name`, or several imports do.
    pub(crate) fn is_unproven(&self, name: &str) -> bool {
        self.unproven.contains(name)
    }

    /// `name`, as a type in this file, is the JDK type it imports.
    pub(crate) fn is_jdk(&self, name: &str) -> bool {
        self.names.contains(name)
    }
}

fn text<'a>(node: Node, source: &'a str) -> &'a str {
    node.utf8_text(source.as_bytes()).unwrap_or_default()
}

/// `false` when the walk was cut short and so can't vouch for anything.
fn collect(node: Node, source: &str, found: &mut Found, depth: u32) -> bool {
    if depth >= MAX_TRAVERSAL_DEPTH {
        return false;
    }
    match node.kind() {
        "package_declaration" => {
            found.package = node.named_child(0).map(|p| plain_path(text(p, source)));
        }
        "import_declaration" => {
            let mut cursor = node.walk();
            let kinds: Vec<&str> = node.children(&mut cursor).map(|c| c.kind()).collect();
            let path = node
                .named_child(0)
                .map_or_else(String::new, |p| plain_path(text(p, source)));
            let name = path.rsplit('.').next().unwrap_or_default().to_string();
            if kinds.contains(&"asterisk") {
                found.on_demand = true;
            } else if kinds.contains(&"static") {
                found.static_names.insert(name);
            } else if !name.is_empty() {
                let entry = found.imported.entry(name).or_default();
                entry.0 += 1;
                entry.1 = path.starts_with("java.") || path.starts_with("javax.");
                entry.2 = stated_package(&path);
            }
            return true;
        }
        "class_declaration"
        | "interface_declaration"
        | "enum_declaration"
        | "record_declaration"
        | "annotation_type_declaration" => {
            if let Some(name) = node.child_by_field_name("name") {
                found.declared.insert(text(name, source).to_string());
            }
        }
        "type_parameter" => {
            let mut cursor = node.walk();
            let name = node
                .named_children(&mut cursor)
                .find(|c| c.kind() == "type_identifier" || c.kind() == "identifier");
            if let Some(name) = name {
                found.declared.insert(text(name, source).to_string());
            }
        }
        "scoped_type_identifier" => {
            let last = text(node, source).rsplit('.').next().unwrap_or_default();
            found.qualified.insert(last.trim().to_string());
        }
        _ => {}
    }
    let mut complete = true;
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        complete &= collect(child, source, found, depth + 1);
    }
    complete
}

/// `a.b.C` without the spaces Java allows around its dots.
pub(crate) fn plain_path(path: &str) -> String {
    path.split_whitespace().collect()
}

/// The package that the canonical name of a type (`a.b.Outer.Inner`) states,
/// empty for none. Only the declaring file knows where the package ends, so
/// this reads the usual spelling: packages in lower case, then types. In a
/// path that goes back to lower case (`com.Acme.util.Foo`) it is all but the
/// last name. A file for which that is not its package gives its module the
/// other name too (see [`module_names`]), so the reading never loses a type.
pub(crate) fn stated_package(path: &str) -> String {
    let segments: Vec<&str> = path.split('.').collect();
    let (_, outer) = segments.split_last().unwrap_or((&"", &[]));
    let is_type = |s: &&str| s.starts_with(char::is_uppercase);
    let package = outer.iter().take_while(|s| !is_type(s)).count();
    let usual = outer[package..].iter().all(|s| is_type(&s));
    outer[..if usual { package } else { outer.len() }].join(".")
}

/// What imports of `types`, the canonical names of the types a file of
/// `package` declares, state as their package when it is not `package`:
/// `lo.outer` for a class `Inner` in a class `outer` of `lo`.
pub(crate) fn module_names<'t>(
    package: &str,
    types: impl Iterator<Item = &'t str>,
) -> BTreeSet<String> {
    types
        .map(stated_package)
        .filter(|stated| stated != package && !stated.is_empty())
        .collect()
}
