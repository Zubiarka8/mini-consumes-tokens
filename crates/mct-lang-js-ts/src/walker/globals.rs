//! Which ECMAScript globals a file can only mean as the platform's: names
//! nothing in the file binds, so `Math.max(…)` or `parseInt(…)` there can
//! never reach a same-named definition elsewhere in the repository.
//!
//! Every binding counts file-wide, whatever its real scope: a parameter
//! `JSON` in one function makes `JSON` unprovable everywhere in the file.
//! That loses some external answers but never claims a wrong one.

use std::collections::{HashMap, HashSet};

use mct_core::{resolve_reference_path, RelationTarget, MAX_TRAVERSAL_DEPTH};
use tree_sitter::Node;

use super::{is_binding, text};

/// Global objects of ECMAScript 2025 (ECMA-262 §19, the global object's
/// value properties that are functions or namespaces). Host globals
/// (`window`, `document`, `process`, `fetch`…) are left out: a project may
/// define those itself, and the language does not guarantee them.
const GLOBALS: &[&str] = &[
    "AggregateError",
    "Array",
    "ArrayBuffer",
    "Atomics",
    "BigInt",
    "BigInt64Array",
    "BigUint64Array",
    "Boolean",
    "DataView",
    "Date",
    "Error",
    "EvalError",
    "FinalizationRegistry",
    "Float32Array",
    "Float64Array",
    "Function",
    "Int16Array",
    "Int32Array",
    "Int8Array",
    "Intl",
    "Iterator",
    "JSON",
    "Map",
    "Math",
    "Number",
    "Object",
    "Promise",
    "Proxy",
    "RangeError",
    "ReferenceError",
    "Reflect",
    "RegExp",
    "Set",
    "SharedArrayBuffer",
    "String",
    "Symbol",
    "SyntaxError",
    "TypeError",
    "URIError",
    "Uint16Array",
    "Uint32Array",
    "Uint8Array",
    "Uint8ClampedArray",
    "WeakMap",
    "WeakRef",
    "WeakSet",
    "decodeURI",
    "decodeURIComponent",
    "encodeURI",
    "encodeURIComponent",
    "eval",
    "isFinite",
    "isNaN",
    "parseFloat",
    "parseInt",
];

/// Declarations whose `name` field binds a name in the enclosing scope.
const DECLARATIONS: &[&str] = &[
    "function_declaration",
    "generator_function_declaration",
    "function_signature",
    "function_expression",
    "class_declaration",
    "abstract_class_declaration",
    "class",
    "enum_declaration",
    "internal_module",
    "module",
    "interface_declaration",
    "type_alias_declaration",
];

#[derive(Debug, Default)]
pub(super) struct FileGlobals {
    /// The file's repository-relative path, the base of relative imports.
    path: String,
    /// Every name the file binds anywhere.
    bound: HashSet<String>,
    /// A direct `eval(…)` or a `with` statement: any name may be bound by
    /// something the syntax doesn't show.
    opaque: bool,
    /// What each name an `import` binds stands for; `None` when imports
    /// bind it to different things or its module names no file.
    imports: HashMap<String, Option<Import>>,
    /// Names bound by anything other than an `import`.
    rebound: HashSet<String>,
    /// Globals the file's kind adds to ECMAScript's (see [`Self::declare`]).
    declared: &'static [&'static str],
    /// Names a `_.mixin({…})` in the file adds to a library's object.
    mixins: HashSet<String>,
}

/// What an `import` binds a local name to, with its module as
/// [`module_ref`] names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Import {
    /// `import { f } from "m"`, `import f from "m"`: the definition `name` of
    /// module `module` (`render` for `import { render as draw }`; a default
    /// import keeps its local name).
    Named { module: String, name: String },
    /// `import * as m from "m"`: the module itself.
    Namespace(String),
    /// `const m = require("m")`: the module, or the one function or class it
    /// exports (`module.exports = f`).
    Required(String),
}

impl FileGlobals {
    pub(super) fn collect(root: Node, source: &str, path: &str) -> Self {
        let mut globals = Self {
            path: path.to_string(),
            ..Self::default()
        };
        globals.visit(root, source, 0);
        globals
    }

    /// Adds names the file's own kind proves global (a Vue SFC's compiler
    /// macros): bound nowhere in the file, they are external like an
    /// ECMAScript global.
    pub(super) fn declare(&mut self, names: &'static [&'static str]) {
        self.declared = names;
    }

    /// Whether `name`, written bare in this file, can only be the
    /// ECMAScript global (or one [`Self::declare`] added).
    pub(super) fn is_global(&self, name: &str) -> bool {
        !self.opaque
            && !self.bound.contains(name)
            && (GLOBALS.binary_search(&name).is_ok() || self.declared.contains(&name))
    }

    /// The import a name is bound by, when nothing else binds it.
    /// The name a bare `local` was exported under by its module, when an
    /// import is its only binding (`render` for `import { render as draw }`).
    pub(super) fn imported_name(&self, local: &str) -> Option<&str> {
        match self.import_of(local)? {
            Import::Named { name, .. } => Some(name),
            Import::Namespace(_) | Import::Required(_) => None,
        }
    }

    /// Whether a member call `object.property(…)` can only reach a utility
    /// library's own function: `object` is its global object left unbound,
    /// or bound only to one of its packages, and `property` is no name the
    /// file adds with `_.mixin`.
    pub(super) fn is_library_call(&self, object: &str, property: &str) -> bool {
        use crate::libraries::namespaces;
        if self.opaque || self.mixins.contains(property) {
            return false;
        }
        match self.import_of(object) {
            Some(
                Import::Named { module, .. } | Import::Namespace(module) | Import::Required(module),
            ) => namespaces::is_package(module),
            None => !self.bound.contains(object) && namespaces::is_global_object(object),
        }
    }

    pub(super) fn import_of(&self, name: &str) -> Option<&Import> {
        if self.opaque || self.rebound.contains(name) {
            return None;
        }
        self.imports.get(name)?.as_ref()
    }

    /// Whether a bare `name` can be the test runner's: imported, required or
    /// a global the runner sets, never one the file declares itself.
    pub(super) fn is_foreign(&self, name: &str) -> bool {
        !self.opaque && !self.rebound.contains(name)
    }

    fn bind(&mut self, name: &str) {
        self.bound.insert(name.to_string());
        self.rebound.insert(name.to_string());
    }

    fn bind_import(&mut self, name: &str, import: Option<Import>) {
        self.bound.insert(name.to_string());
        match self.imports.get_mut(name) {
            Some(existing) if *existing != import => *existing = None,
            Some(_) => {}
            None => {
                self.imports.insert(name.to_string(), import);
            }
        }
    }

    /// `import a, { b as c }, * as d from "m"`: each local name and what it
    /// stands for. A TS `import x = require(…)` is a plain binding.
    fn import(&mut self, node: Node, source: &str) {
        let module = node
            .child_by_field_name("source")
            .and_then(|s| module_ref(&self.path, text(s, source)));
        let mut cursor = node.walk();
        let clause = node
            .named_children(&mut cursor)
            .find(|c| c.kind() == "import_clause");
        let Some(clause) = clause else {
            return;
        };
        let mut cursor = clause.walk();
        for part in clause.named_children(&mut cursor) {
            match part.kind() {
                "identifier" => {
                    let local = text(part, source);
                    let import = module.clone().map(|module| Import::Named {
                        module,
                        name: local.to_string(),
                    });
                    self.bind_import(local, import);
                }
                "namespace_import" => {
                    if let Some(name) = part.named_child(0) {
                        let import = module.clone().map(Import::Namespace);
                        self.bind_import(text(name, source), import);
                    }
                }
                "named_imports" => {
                    let mut specs = part.walk();
                    for spec in part.named_children(&mut specs) {
                        let local = spec
                            .child_by_field_name("alias")
                            .or_else(|| spec.child_by_field_name("name"));
                        if let Some(local) = local.filter(|l| l.kind() == "identifier") {
                            let original = spec
                                .child_by_field_name("name")
                                .map_or(text(local, source), |n| text(n, source));
                            let import = module.clone().map(|module| Import::Named {
                                module,
                                name: original.to_string(),
                            });
                            self.bind_import(text(local, source), import);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn visit(&mut self, node: Node, source: &str, depth: u32) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            // Too deep to see every binding: prove nothing.
            self.opaque = true;
            return;
        }
        match node.kind() {
            "identifier" | "shorthand_property_identifier_pattern" if is_binding(node) => {
                self.bind(text(node, source));
            }
            "with_statement" => self.opaque = true,
            "call_expression"
                if node
                    .child_by_field_name("function")
                    .is_some_and(|f| f.kind() == "identifier" && text(f, source) == "eval") =>
            {
                self.opaque = true;
            }
            "assignment_expression" | "augmented_assignment_expression" => {
                // `Math = …` in sloppy code rebinds the global itself.
                if let Some(left) = node
                    .child_by_field_name("left")
                    .filter(|l| l.kind() == "identifier")
                {
                    self.bind(text(left, source));
                }
            }
            "import_statement" => {
                if node
                    .named_children(&mut node.walk())
                    .any(|c| c.kind() == "import_require_clause")
                {
                    self.names(node, source, depth + 1);
                } else {
                    self.import(node, source);
                }
                return;
            }
            "variable_declarator" => {
                // `const m = require("./m")` and `const { f, g: h } =
                // require("./m")` bind as an `import` does.
                if let (Some(module), Some(name)) = (
                    required_module(node, source, &self.path),
                    node.child_by_field_name("name"),
                ) {
                    self.bind_required(name, module, source, depth + 1);
                    return;
                }
                // `const m = await import("./m")`: `m` is the module, and
                // `const { f } = await import("./m")` binds its `f`.
                let module = node
                    .child_by_field_name("value")
                    .filter(|v| v.kind() == "await_expression")
                    .and_then(|v| v.named_child(0))
                    .and_then(|call| dynamic_import_module(call, source, &self.path));
                if let (Some(module), Some(name)) = (module, node.child_by_field_name("name")) {
                    self.bind_module(name, module, source, depth + 1);
                    return;
                }
            }
            "call_expression" => {
                self.mixins
                    .extend(crate::libraries::namespaces::mixin_names(node, source));
                if let Some((module, callback)) = then_callback(node, source, &self.path) {
                    // `import("./m").then((m) => m.f())`: the callback's
                    // one parameter is the module, as an `await` binds it.
                    if let Some(parameter) = sole_parameter(callback) {
                        self.bind_module(parameter, module, source, depth + 1);
                        if let Some(body) = callback.child_by_field_name("body") {
                            self.visit(body, source, depth + 1);
                        }
                        // A rejection handler binds its own names.
                        if let Some(arguments) = node.child_by_field_name("arguments") {
                            let mut cursor = arguments.walk();
                            for other in arguments.named_children(&mut cursor).skip(1) {
                                self.visit(other, source, depth + 1);
                            }
                        }
                        return;
                    }
                }
            }
            "import_alias" => {
                self.names(node, source, depth + 1);
                return;
            }
            kind if DECLARATIONS.contains(&kind) => {
                if let Some(name) = node.child_by_field_name("name") {
                    self.names(name, source, depth + 1);
                }
            }
            _ => {}
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            self.visit(child, source, depth + 1);
        }
    }

    /// What a pattern bound to `require("…")` of `module` stands for: an
    /// identifier is the module, `{ f }` its `f` and `{ f: g }` its `f` under
    /// the name `g`. Any other pattern is a plain binding.
    fn bind_required(&mut self, pattern: Node, module: String, source: &str, depth: u32) {
        match pattern.kind() {
            "identifier" => {
                self.bind_import(text(pattern, source), Some(Import::Required(module)));
            }
            "object_pattern" => {
                let mut cursor = pattern.walk();
                for part in pattern.named_children(&mut cursor) {
                    let (name, local) = match part.kind() {
                        "shorthand_property_identifier_pattern" => (Some(part), Some(part)),
                        "pair_pattern" => (
                            part.child_by_field_name("key")
                                .filter(|k| k.kind() == "property_identifier"),
                            part.child_by_field_name("value")
                                .filter(|v| v.kind() == "identifier"),
                        ),
                        _ => (None, None),
                    };
                    if let (Some(name), Some(local)) = (name, local) {
                        let import = Some(Import::Named {
                            module: module.clone(),
                            name: text(name, source).to_string(),
                        });
                        self.bind_import(text(local, source), import);
                    } else {
                        self.visit(part, source, depth + 1);
                    }
                }
            }
            _ => self.visit(pattern, source, depth),
        }
    }

    /// What a pattern bound to a dynamically imported module `module`
    /// stands for: an identifier is the module itself, and each shorthand
    /// `{ f }` is its `f`. Any other pattern is a plain binding.
    fn bind_module(&mut self, pattern: Node, module: String, source: &str, depth: u32) {
        match pattern.kind() {
            "identifier" => {
                self.bind_import(text(pattern, source), Some(Import::Namespace(module)))
            }
            "object_pattern" => {
                let mut cursor = pattern.walk();
                for part in pattern.named_children(&mut cursor) {
                    if part.kind() == "shorthand_property_identifier_pattern" {
                        let name = text(part, source);
                        let import = Some(Import::Named {
                            module: module.clone(),
                            name: name.to_string(),
                        });
                        self.bind_import(name, import);
                    } else {
                        self.visit(part, source, depth + 1);
                    }
                }
            }
            _ => self.visit(pattern, source, depth),
        }
    }

    /// Every identifier under `node`, skipping string literals (an import's
    /// module specifier).
    fn names(&mut self, node: Node, source: &str, depth: u32) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            self.opaque = true;
            return;
        }
        match node.kind() {
            "identifier" | "type_identifier" => self.bind(text(node, source)),
            "string" => {}
            _ => {
                let mut cursor = node.walk();
                for child in node.named_children(&mut cursor) {
                    self.names(child, source, depth + 1);
                }
            }
        }
    }
}

/// The module of `… = require("m")`, for a literal specifier.
fn required_module(declarator: Node, source: &str, path: &str) -> Option<String> {
    let call = declarator
        .child_by_field_name("value")
        .filter(|v| v.kind() == "call_expression")?;
    let function = call.child_by_field_name("function")?;
    if function.kind() != "identifier" || text(function, source) != "require" {
        return None;
    }
    let specifier = call
        .child_by_field_name("arguments")?
        .named_child(0)
        .filter(|a| a.kind() == "string")?;
    module_ref(path, text(specifier, source))
}

/// The module `import("./m")` loads, for a call with a literal specifier.
fn dynamic_import_module(call: Node, source: &str, path: &str) -> Option<String> {
    if call.kind() != "call_expression" || call.child_by_field_name("function")?.kind() != "import"
    {
        return None;
    }
    let arguments = call.child_by_field_name("arguments")?;
    let specifier = arguments.named_child(0).filter(|a| a.kind() == "string")?;
    module_ref(path, text(specifier, source))
}

/// The module and the first callback of `import("./m").then(callback)`.
fn then_callback<'tree>(
    call: Node<'tree>,
    source: &str,
    path: &str,
) -> Option<(String, Node<'tree>)> {
    let function = call
        .child_by_field_name("function")
        .filter(|f| f.kind() == "member_expression")?;
    let property = function.child_by_field_name("property")?;
    if text(property, source) != "then" {
        return None;
    }
    let module = dynamic_import_module(function.child_by_field_name("object")?, source, path)?;
    let callback = call
        .child_by_field_name("arguments")?
        .named_child(0)
        .filter(|c| matches!(c.kind(), "arrow_function" | "function_expression"))?;
    Some((module, callback))
}

/// A function's only parameter pattern (`m` in `m => …`, `(m) => …`,
/// `function ({ f }) {…}`), or `None` when it takes no or several.
fn sole_parameter(function: Node) -> Option<Node> {
    if let Some(parameter) = function.child_by_field_name("parameter") {
        return Some(parameter);
    }
    let parameters = function.child_by_field_name("parameters")?;
    if parameters.named_child_count() != 1 {
        return None;
    }
    let parameter = parameters.named_child(0)?;
    match parameter.kind() {
        "required_parameter" => parameter.child_by_field_name("pattern"),
        "identifier" | "object_pattern" => Some(parameter),
        _ => None,
    }
}

/// Whether a specifier or [`module_ref`] is a URL (`https://x.y/a.js`,
/// `//x.y/a.js`): no file of the repository.
pub(super) fn is_url(module: &str) -> bool {
    module.contains("//")
}

/// The evidence for a name `module` declares: under that path, or outside
/// the repository for a URL.
pub(super) fn module_target(module: &str) -> RelationTarget {
    if is_url(module) {
        return RelationTarget {
            external: true,
            ..Default::default()
        };
    }
    RelationTarget {
        module: Some(module.to_string()),
        ..Default::default()
    }
}

/// The module `specifier`, written in `from_file`, names: a relative one is
/// its whole repository path without extension (`shop/src/fmt` for
/// `"./fmt.js"`), so a same-named file of another directory is no candidate;
/// a URL stays as written; any other is its [`module_name`]. An `index`
/// file is its directory, whose files it may re-export.
///
/// shortcut: the index matches a module anywhere in a path, so `src/fmt`
/// also names `packages/a/src/fmt`; anchor it in the candidates view when
/// that ambiguity matters.
pub(super) fn module_ref(from_file: &str, specifier: &str) -> Option<String> {
    let spec = specifier.trim_matches(|c| c == '"' || c == '\'' || c == '`');
    if is_url(spec) && !spec.starts_with('.') {
        return Some(spec.to_string());
    }
    let resolved = (spec.starts_with("./") || spec.starts_with("../"))
        .then(|| resolve_reference_path(from_file, spec))
        .flatten();
    match resolved.as_deref().and_then(|path| path.rsplit_once('/')) {
        Some((directory, file)) => match module_name(file) {
            Some(stem) => Some(format!("{}/{stem}", directory.replace('-', "_"))),
            // `index`: `module_name` has no directory to name it by.
            None => Some(directory.replace('-', "_")),
        },
        None => module_name(spec),
    }
}

/// The module a specifier names, as a path component a definition can be
/// declared under: its last segment without extension, or the directory
/// for an `index` file. `-` is written `_`, as the index compares a
/// candidate's path with `-` read as `_`. `None` for `.`/`..` and an empty
/// specifier.
fn module_name(specifier: &str) -> Option<String> {
    let path = specifier.trim_matches(|c| c == '"' || c == '\'' || c == '`');
    let mut segments = path.rsplit('/').filter(|s| !s.is_empty());
    let mut last = segments.next()?;
    let stem = |s: &str| {
        const EXTENSIONS: &[&str] = &[
            ".d.ts", ".tsx", ".ts", ".mts", ".cts", ".jsx", ".js", ".mjs", ".cjs", ".astro", ".vue",
        ];
        EXTENSIONS
            .iter()
            .find_map(|e| s.strip_suffix(e))
            .unwrap_or(s)
            .to_string()
    };
    if stem(last) == "index" {
        last = segments.next()?;
    }
    let name = stem(last);
    (!name.is_empty() && name != "." && name != "..").then(|| name.replace('-', "_"))
}

#[cfg(test)]
mod tests {
    use super::{module_name, module_ref, GLOBALS};

    #[test]
    fn a_relative_specifier_names_its_whole_path() {
        for (from, spec, module) in [
            ("p1/src/app.js", "'./lib.js'", Some("p1/src/lib")),
            ("p1/src/app.js", "'../my-ui/a-b'", Some("p1/my_ui/a_b")),
            (
                "p1/src/app.js",
                "'./legacy/index.js'",
                Some("p1/src/legacy"),
            ),
            ("p1/src/app.js", "'./index.js'", Some("p1/src")),
            ("app.js", "'./lib.js'", Some("lib")),
            ("app.js", "'./index.js'", None),
            ("app.js", "'https://x.y/a.js'", Some("https://x.y/a.js")),
            ("app.js", "'left-pad'", Some("left_pad")),
        ] {
            assert_eq!(module_ref(from, spec).as_deref(), module, "{from} {spec}");
        }
    }

    #[test]
    fn a_specifier_names_its_file_or_directory() {
        assert_eq!(module_name("\"./fmt.ts\"").as_deref(), Some("fmt"));
        assert_eq!(module_name("\"./fmt\"").as_deref(), Some("fmt"));
        assert_eq!(
            module_name("'./legacy/index.js'").as_deref(),
            Some("legacy")
        );
        assert_eq!(module_name("\"left-pad\"").as_deref(), Some("left_pad"));
        assert_eq!(module_name("\"@scope/pkg\"").as_deref(), Some("pkg"));
        assert_eq!(module_name("\"..\""), None);
        assert_eq!(module_name("\"./index\""), None);
    }

    #[test]
    fn the_globals_list_is_sorted_for_binary_search() {
        assert!(GLOBALS.windows(2).all(|w| w[0] < w[1]));
    }
}
