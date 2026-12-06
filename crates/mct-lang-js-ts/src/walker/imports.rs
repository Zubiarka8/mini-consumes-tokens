//! ES module import bindings and CommonJS require paths.

use super::{text, Walker};
use mct_core::{resolve_reference_path, RelationKind, RelationTarget, SymbolId, SymbolKind};
use mct_tree_sitter::location;
use tree_sitter::Node;

impl Walker<'_> {
    /// Records the file-level dependency of an `import`/`export … from`/
    /// `require`/`import()` on module `spec`, written in this file.
    ///
    /// A relative spec becomes an `Imports` relation to the target file's
    /// `Module` symbol (named after the file stem); a `node:` builtin is
    /// external. A bare specifier (`react`, `@/x`) is neither provably
    /// external (it can be a path alias or a workspace package) nor local,
    /// so it records nothing here. Returns whether the relation was named by
    /// the spec itself (a builtin), so a caller need not record it again.
    pub(super) fn push_module_import(
        &mut self,
        owner: SymbolId,
        spec: &str,
        loc: mct_core::Location,
    ) -> bool {
        let Some((name, target)) = module_import_target(self.path, spec) else {
            return false;
        };
        let named_by_spec = name == spec;
        let index = self.relations.len();
        self.push_relation(owner, RelationKind::Imports, name, loc);
        if self.relations.len() > index {
            self.relation_targets.push(RelationTarget {
                relation: index,
                ..target
            });
        }
        named_by_spec
    }

    /// One `import` statement's clause: a default binding (bare
    /// `identifier`), a namespace binding (`* as ns`), and/or a named-import
    /// list. Each records the *local* bound name as `to_name` (the alias
    /// when present, matching the Python plugin's `import x as y` ->
    /// `"y"` precedent), since that is the name later calls in this file
    /// will actually reference — not the name the source module exports it
    /// under. Each names `module`, the one its specifier ends in, so a
    /// same-named definition in another module never matches it.
    pub(super) fn visit_import_clause(
        &mut self,
        clause: Node,
        owner: SymbolId,
        module: Option<&str>,
        package: Option<&str>,
    ) {
        let mut cursor = clause.walk();
        for child in clause.named_children(&mut cursor) {
            match child.kind() {
                "identifier" => {
                    self.push_import_binding(owner, child, location(child), module, package)
                }
                "namespace_import" => {
                    if let Some(name_node) = child.named_child(0) {
                        self.push_import_binding(
                            owner,
                            name_node,
                            location(child),
                            module,
                            package,
                        );
                    }
                }
                "named_imports" => {
                    let mut c2 = child.walk();
                    for spec in child.named_children(&mut c2) {
                        if spec.kind() != "import_specifier" {
                            continue;
                        }
                        let target = spec
                            .child_by_field_name("alias")
                            .or_else(|| spec.child_by_field_name("name"));
                        if let Some(target) = target {
                            if target.kind() == "default" {
                                continue;
                            }
                            self.push_import_binding(
                                owner,
                                target,
                                location(spec),
                                module,
                                package,
                            );
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// `const { a, b: c } = require('spec')`: each destructured name binds
    /// an export of `spec`, as `import { a, b as c }` does, under its local
    /// name. Any other pattern or a non-literal `require` binds nothing.
    pub(super) fn push_require_bindings(&mut self, declarator: Node, value: Node, owner: SymbolId) {
        let Some(pattern) = declarator
            .child_by_field_name("name")
            .filter(|n| n.kind() == "object_pattern")
        else {
            return;
        };
        let is_require = value.kind() == "call_expression"
            && value
                .child_by_field_name("function")
                .is_some_and(|f| f.kind() == "identifier" && text(f, self.source) == "require");
        let Some(spec) = is_require
            .then(|| require_argument(value, self.source))
            .flatten()
        else {
            return;
        };
        let module = super::globals::module_name(&spec);
        let package = bare_package(&spec);
        let mut cursor = pattern.walk();
        for property in pattern.named_children(&mut cursor) {
            let local = match property.kind() {
                "shorthand_property_identifier_pattern" => Some(property),
                "pair_pattern" => property
                    .child_by_field_name("value")
                    .filter(|v| v.kind() == "identifier"),
                _ => None,
            };
            if let Some(local) = local {
                self.push_import_binding(
                    owner,
                    local,
                    location(local),
                    module.as_deref(),
                    package.as_deref(),
                );
            }
        }
    }

    fn push_import_binding(
        &mut self,
        owner: SymbolId,
        name: Node,
        loc: mct_core::Location,
        module: Option<&str>,
        package: Option<&str>,
    ) {
        let index = self.relations.len();
        self.push_relation(
            owner,
            RelationKind::Imports,
            text(name, self.source).to_string(),
            loc,
        );
        if let (true, Some(module)) = (self.relations.len() > index, module) {
            self.relation_targets.push(RelationTarget {
                relation: index,
                module: Some(module.to_string()),
                package: package.map(str::to_string),
                ..Default::default()
            });
        }
        // An import binding names an export: never a member of a type.
        self.mark_top_level(index);
    }
}

/// The npm package a bare specifier names: `@scope/name` or `name`, without
/// any subpath. `None` for a relative, absolute, aliased (`@/`, `#`) or
/// protocol (`node:`, `https:`) specifier.
pub(super) fn bare_package(spec: &str) -> Option<String> {
    if spec.is_empty()
        || spec.starts_with(['.', '/', '#'])
        || spec.starts_with("@/")
        || spec.contains(':')
    {
        return None;
    }
    let mut segments = spec.split('/');
    let first = segments.next().filter(|s| !s.is_empty())?;
    if first.starts_with('@') {
        let name = segments.next().filter(|s| !s.is_empty())?;
        Some(format!("{first}/{name}"))
    } else {
        Some(first.to_string())
    }
}

/// `require('module_name')`'s argument: the literal module path, or `None`
/// for a non-literal argument (`require(computedPath())`) — nothing static
/// to record in that case.
pub(super) fn require_argument(call_node: Node, source: &str) -> Option<String> {
    let arguments = call_node.child_by_field_name("arguments")?;
    let mut cursor = arguments.walk();
    let first = arguments.named_children(&mut cursor).next()?;
    if first.kind() != "string" {
        return None;
    }
    let mut string_cursor = first.walk();
    let fragment = first
        .named_children(&mut string_cursor)
        .find(|c| c.kind() == "string_fragment");
    fragment.map(|c| text(c, source).to_string())
}

/// Extensions whose file is a JS/TS module symbol named after its stem.
/// `.ts`-family and `.jsx` are literal; `.js`/`.mjs`/`.cjs` may be a
/// TypeScript source written with its emitted extension, so they are treated
/// like an extensionless spec.
const EXACT_EXTENSIONS: [&str; 7] = [".tsx", ".mts", ".cts", ".ts", ".jsx", ".astro", ".vue"];
const EMITTED_EXTENSIONS: [&str; 3] = [".mjs", ".cjs", ".js"];

/// The relation name and evidence for a module specifier written in
/// `from_file`, or `None` when it proves nothing (bare specifier, computed
/// path, non-module asset).
fn module_import_target(from_file: &str, spec: &str) -> Option<(String, RelationTarget)> {
    if let Some(builtin) = spec.strip_prefix("node:") {
        if builtin.is_empty() {
            return None;
        }
        return Some((
            spec.to_string(),
            RelationTarget {
                external: true,
                ..Default::default()
            },
        ));
    }
    // `@/…` (tsconfig `paths`) and `#…` (package.json `imports`) name a
    // file through config the index reads (ADR-043, ADR-045).
    if spec.starts_with("@/") || (spec.len() > 1 && spec.starts_with('#')) {
        let file = spec.trim_start_matches('#').rsplit('/').next()?;
        let stem = file.split('.').next().filter(|stem| !stem.is_empty())?;
        return Some((
            stem.to_string(),
            RelationTarget {
                module: Some(spec.to_string()),
                kind: Some(SymbolKind::Module),
                ..Default::default()
            },
        ));
    }
    if !(spec.starts_with("./") || spec.starts_with("../")) {
        return None;
    }
    let resolved = resolve_reference_path(from_file, spec)?;
    let (dir, file) = match resolved.rsplit_once('/') {
        Some((dir, file)) => (Some(dir), file),
        None => (None, resolved.as_str()),
    };
    if file.is_empty() {
        return None;
    }
    if file.ends_with(".css") {
        // A stylesheet import links to the stylesheet's own Module symbol.
        let stem = file.trim_end_matches(".css");
        if stem.is_empty() {
            return None;
        }
        return Some((
            stem.to_string(),
            RelationTarget {
                path: Some(resolved.clone()),
                kind: Some(SymbolKind::Module),
                language: Some("css".to_string()),
                ..Default::default()
            },
        ));
    }
    if let Some(ext) = EXACT_EXTENSIONS.iter().find(|e| file.ends_with(**e)) {
        let stem = &file[..file.len() - ext.len()];
        if stem.is_empty() {
            return None;
        }
        return Some((
            stem.to_string(),
            RelationTarget {
                path: Some(resolved.clone()),
                kind: Some(SymbolKind::Module),
                ..Default::default()
            },
        ));
    }
    let emitted = EMITTED_EXTENSIONS
        .iter()
        .find_map(|e| file.strip_suffix(*e));
    let stem = emitted.unwrap_or(file);
    // Another extension (`.json`, `.svg`) is an asset, not a module. After a
    // script extension a dot is part of the stem (`cart.svelte.js`).
    if stem.is_empty() || (emitted.is_none() && stem.contains('.')) {
        return None;
    }
    // The extension is unknown (`./util` may be `util.ts` or `util.js`), so
    // the file cannot be named; only its parent directory and stem are
    // proven, which keeps a same-named module elsewhere from matching.
    Some((
        stem.to_string(),
        RelationTarget {
            module: dir
                .and_then(|d| d.rsplit('/').next())
                .filter(|d| !d.is_empty())
                .map(str::to_string),
            kind: Some(SymbolKind::Module),
            ..Default::default()
        },
    ))
}

/// The text of a string literal node (`"./x"`, `'./x'`), or `None` for a
/// template literal or other computed source.
pub(super) fn string_value(node: Node, source: &str) -> Option<String> {
    if node.kind() != "string" {
        return None;
    }
    let mut cursor = node.walk();
    let fragment = node
        .named_children(&mut cursor)
        .find(|c| c.kind() == "string_fragment");
    fragment.map(|c| text(c, source).to_string())
}

#[cfg(test)]
mod bare_package_tests {
    use super::bare_package;

    #[test]
    fn a_bare_specifier_names_its_package_without_the_subpath() {
        assert_eq!(bare_package("react").as_deref(), Some("react"));
        assert_eq!(bare_package("lodash/fp").as_deref(), Some("lodash"));
        assert_eq!(bare_package("@acme/ui").as_deref(), Some("@acme/ui"));
        assert_eq!(bare_package("@acme/ui/button").as_deref(), Some("@acme/ui"));
        for spec in [
            "./x",
            "../x",
            "/abs",
            "@/lib",
            "#internal",
            "node:fs",
            "https://x",
            "@scope",
            "",
        ] {
            assert_eq!(bare_package(spec), None, "{spec}");
        }
    }
}
