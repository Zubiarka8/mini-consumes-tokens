//! `LanguageParser` implementation for Rust, via `tree-sitter-rust`.
//!
//! Nothing here is known to `mct-core`, `mct-index`, or `mct-mcp-server` —
//! this crate is the entire integration surface for Rust support.

use mct_core::{
    LanguageParser, LiteralCollector, Location, ParseError, ParsedFile, RelationKind,
    RelationTarget, SourceFile, SymbolId, SymbolKind, SymbolRecord, SymbolRelation,
    MAX_TRAVERSAL_DEPTH,
};
use mct_tree_sitter::{first_error, location};
use std::collections::{HashMap, HashSet};
use tree_sitter::{Node, Parser};

mod details;
mod http_routes;
mod receivers;
mod repair;
mod tokens;

pub use tokens::RustTokenSource;

pub struct RustParser;

impl LanguageParser for RustParser {
    fn language_id(&self) -> &'static str {
        "rust"
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        &["rs"]
    }

    fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError> {
        let mut parser = Parser::new();
        #[allow(clippy::expect_used)]
        // SAFETY: `tree_sitter_rust::LANGUAGE` is a statically linked grammar
        // compiled into this binary; `set_language` only fails on an ABI
        // mismatch between the grammar and this `tree-sitter` version, which
        // Cargo.lock pins at build time — it never depends on the content of
        // an indexed repo.
        parser
            .set_language(&tree_sitter_rust::LANGUAGE.into())
            .expect("tree-sitter-rust grammar is statically valid");

        let tree = parser
            .parse(&file.contents, None)
            .ok_or_else(|| ParseError::Syntax {
                path: file.relative_path.clone(),
                line: 1,
                message: "tree-sitter produced no parse tree".to_string(),
            })?;

        let repaired = tree
            .root_node()
            .has_error()
            .then(|| repair::repaired(&mut parser, &file.contents))
            .flatten();
        let tree = repaired.unwrap_or(tree);
        let root = tree.root_node();
        if root.has_error() {
            let error_node = first_error(root).unwrap_or(root);
            return Err(ParseError::Syntax {
                path: file.relative_path.clone(),
                line: error_node.start_position().row as u32 + 1,
                message: "syntax error".to_string(),
            });
        }

        let module_name = module_name_for(&file.relative_path);
        let mut walker = Walker::new(&file.contents, &file.relative_path);
        let mut module_location = location(root);
        // The root node of a file ending in a newline ends at column 0 of
        // the (empty) line after the last one; the file's last line is the
        // one before that.
        let end = root.end_position();
        if end.column == 0 && end.row > 0 {
            module_location.end_line = Some(end.row as u32);
        }
        let module_id = walker.push_symbol(module_name, SymbolKind::Module, module_location, None);
        collect_value_items(
            root,
            &file.contents,
            &mut walker.free_fns,
            &mut walker.globals,
            0,
        );
        collect_imported_names(root, &file.contents, &mut walker.imported, 0);
        walker.scope = collect_scope(root, &file.contents);
        walker.field_types = receivers::field_types(root, &file.contents);
        walker.visit_children(root, module_id, None, 0);
        let mut parsed = walker.finish();
        let root = mct_core::path_module(
            &file.relative_path,
            &[".rs"],
            &["mod", "lib", "main"],
            Some("src"),
        );
        mct_core::add_qualified_aliases(&mut parsed, &root);
        Ok(parsed)
    }
}

fn module_name_for(relative_path: &str) -> String {
    relative_path
        .rsplit('/')
        .next()
        .unwrap_or(relative_path)
        .trim_end_matches(".rs")
        .to_string()
}

fn text<'a>(node: Node, source: &'a str) -> &'a str {
    node.utf8_text(source.as_bytes()).unwrap_or_default()
}

struct Walker<'a> {
    source: &'a str,
    /// This file's relative path: the lexical scope of a free-function call.
    path: &'a str,
    symbols: Vec<SymbolRecord>,
    relations: Vec<SymbolRelation>,
    literals: LiteralCollector,
    next_id: SymbolId,
    /// Names of the free (non-`impl`/`trait`) functions and unit structs
    /// declared anywhere in this file — the only names a bare identifier is
    /// resolved against when it's used as a value rather than called (see
    /// the `identifier` arm).
    free_fns: HashSet<String>,
    /// The `const`, `static` and unit `struct` items this file declares outside
    /// an `impl` or `trait`, which a bare identifier can use, also in a pattern,
    /// and the blocks they reach.
    globals: HashMap<String, Vec<std::ops::Range<usize>>>,
    macros: HashSet<String>,
    /// Names this file brings in with `use`: a bare `name(..)` inside a
    /// macro's flat token stream is a call of one of them, since the grammar
    /// leaves it unparsed.
    imported: HashSet<String>,
    /// What this file declares and imports, for telling a prelude or `std`
    /// name apart from a same-named item (see [`Walker::std_name`]).
    scope: FileScope,
    /// Names bound as locals (parameters, `let`/`for`/`match`/closure
    /// patterns) in the function currently being walked: a bare identifier
    /// with one of these names is the local, never the same-named function.
    bound: HashSet<String>,
    /// The capitalized names among them in a pattern that cannot fail
    /// (`let N = 3;`, a parameter `N`) that no constant this file sees
    /// explains.
    bound_capitals: HashSet<String>,
    /// Names of the closures bound by `let name = |..| ..` in the function
    /// currently being walked. They are also in `bound`, but a bare
    /// identifier naming one is a use of that closure, recorded like a free
    /// function's value use.
    local_fns: HashSet<String>,
    /// Symbols of the inline `mod name { … }` items walked so far: an item
    /// declared directly in one has that module as its parent, as a C++
    /// namespace member does, so a path through it (`name::item`) matches
    /// the item with the module evidence the path carries.
    inline_module_ids: HashSet<SymbolId>,
    /// Type parameters declared by the items enclosing the current node: a
    /// type named like one of them is that parameter, not a type to record.
    generics: HashSet<String>,
    /// Evidence for some of `relations`, by index (see `RelationTarget`).
    relation_targets: Vec<RelationTarget>,
    /// Base name of the `impl`/`trait` type whose method body is being
    /// walked — what `self.f()` and `Self::f()` are qualified by.
    self_type: Option<String>,
    /// Locals of the function being walked whose only binding states their
    /// type: `x.f()` on one is qualified by it (see `receivers`).
    receivers: HashMap<String, (String, Option<String>)>,
    /// `(struct, field)` → the field's stated type and where it is written,
    /// for the structs this file declares (see [`receivers::field_types`]).
    field_types: HashMap<(String, String), (String, usize)>,
    /// Declaration details of the items recorded so far (ADR-034).
    details: Vec<mct_core::SymbolDetail>,
    join_points: Vec<mct_core::JoinPoint>,
    /// axum routes waiting for their handler's symbol (see `http_routes`).
    routes: Vec<http_routes::Route>,
    /// The file mentions axum: the only evidence a `.route(..)` call is its.
    mentions_axum: bool,
    /// The file names a Rust HTTP client, the evidence for a request use.
    mentions_http_client: bool,
    /// Each `implements` relation of an `impl Tr for T`, with `T`'s base
    /// name: `finish` makes `T` its owner when this file declares it.
    impl_relations: Vec<(usize, String)>,
}

impl<'a> Walker<'a> {
    fn new(source: &'a str, path: &'a str) -> Self {
        Self {
            source,
            path,
            symbols: Vec::new(),
            relations: Vec::new(),
            literals: LiteralCollector::default(),
            next_id: 0,
            free_fns: HashSet::new(),
            globals: HashMap::new(),
            macros: HashSet::new(),
            imported: HashSet::new(),
            scope: FileScope::default(),
            bound: HashSet::new(),
            bound_capitals: HashSet::new(),
            local_fns: HashSet::new(),
            inline_module_ids: HashSet::new(),
            generics: HashSet::new(),
            relation_targets: Vec::new(),
            self_type: None,
            receivers: HashMap::new(),
            field_types: HashMap::new(),
            details: Vec::new(),
            join_points: Vec::new(),
            routes: Vec::new(),
            mentions_axum: source.contains("axum"),
            mentions_http_client: source.contains("reqwest") || source.contains("ureq"),
            impl_relations: Vec::new(),
        }
    }

    /// Records what `item`'s own syntax says about symbol `id`.
    fn record_detail(&mut self, item: Node, id: SymbolId) {
        self.details
            .push(details::item_detail(item, id, self.source));
    }

    fn push_symbol(
        &mut self,
        name: String,
        kind: SymbolKind,
        location: Location,
        parent: Option<String>,
    ) -> SymbolId {
        mct_tree_sitter::push_symbol(
            &mut self.symbols,
            &mut self.next_id,
            name,
            kind,
            location,
            parent,
        )
    }

    fn push_relation(
        &mut self,
        from: SymbolId,
        kind: RelationKind,
        to_name: String,
        loc: Location,
    ) -> Option<usize> {
        if to_name.is_empty() {
            return None;
        }
        self.relations.push(SymbolRelation {
            from,
            kind,
            to_name,
            location: loc,
        });
        Some(self.relations.len() - 1)
    }

    /// Attaches `target` (with its `relation` index filled in) to the
    /// relation `push_relation` just returned, unless it carries no evidence.
    fn qualify(&mut self, relation: Option<usize>, target: RelationTarget) {
        if let Some(relation) = relation {
            if target != RelationTarget::default() {
                self.relation_targets
                    .push(RelationTarget { relation, ..target });
            }
        }
    }

    /// Walks every child of `node`, attributing calls/imports found along the
    /// way to `owner` (the innermost enclosing function/method/module) and
    /// labeling methods with `impl_type` (the enclosing `impl Type` name, if
    /// any) as their parent.
    ///
    /// A `#[test]`-style attribute (see [`is_harness_attribute`]) directly
    /// above a function is recorded as a `References` relation from `owner`
    /// to that function: the test harness is what invokes it, so it is not an
    /// unreferenced function even though nothing in the repo calls it.
    fn visit_children(&mut self, node: Node, owner: SymbolId, impl_type: Option<&str>, depth: u32) {
        let mut harness_attribute: Option<Location> = None;
        let mut attributes = Vec::new();
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            match child.kind() {
                "attribute_item" => {
                    attributes.push(child);
                    if is_harness_attribute(child, self.source) {
                        harness_attribute = Some(location(child));
                    }
                }
                "line_comment" | "block_comment" => {}
                "function_item" => {
                    if let Some(loc) = harness_attribute.take() {
                        let name = child
                            .child_by_field_name("name")
                            .map(|n| text(n, self.source).to_string())
                            .unwrap_or_default();
                        self.push_relation(owner, RelationKind::References, name, loc);
                    }
                }
                _ => harness_attribute = None,
            }
            let before = self.symbols.len();
            self.visit(child, owner, impl_type, depth + 1);
            if !matches!(
                child.kind(),
                "attribute_item" | "line_comment" | "block_comment"
            ) {
                if let Some(target) = self.symbols.get(before).map(|s| s.id) {
                    for attribute in attributes.drain(..) {
                        if child.kind() == "function_item" {
                            if let Some(point) =
                                http_routes::declaration(attribute, self.source, target)
                            {
                                self.join_points.push(point);
                            }
                            if let Some(value) = test_declaration(attribute, self.source) {
                                self.join_points.push(mct_core::JoinPoint::test_declares(
                                    target,
                                    value,
                                    location(attribute),
                                ));
                            }
                        }
                        self.visit_attribute_references(attribute, target);
                    }
                } else {
                    attributes.clear();
                }
            }
        }
    }

    /// `depth` bounds native stack usage against adversarially deep/nested
    /// input (see `MAX_TRAVERSAL_DEPTH`) — every recursive call below passes
    /// `depth + 1`, and this early-return prunes the subtree instead of
    /// recursing further once the ceiling is hit.
    fn visit(&mut self, node: Node, owner: SymbolId, impl_type: Option<&str>, depth: u32) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            return;
        }
        // An item's type parameters (`<T: Display>`) are in scope for its
        // whole subtree, nested items included, and only there.
        let outer_generics = self.enter_generics(node);
        self.visit_node(node, owner, impl_type, depth);
        if let Some(outer) = outer_generics {
            self.generics = outer;
        }
    }

    /// Adds the type parameters `item` declares to `generics` and returns
    /// the previous set to restore, or `None` when it declares none.
    fn enter_generics(&mut self, item: Node) -> Option<HashSet<String>> {
        let params = item.child_by_field_name("type_parameters")?;
        let outer = self.generics.clone();
        let mut cursor = params.walk();
        for param in params.named_children(&mut cursor) {
            if let Some(name) = param.child_by_field_name("name") {
                self.generics.insert(text(name, self.source).to_string());
            }
        }
        Some(outer)
    }

    /// The traits and types an item's type parameters and `where` clause
    /// name: bounds, defaults and the types a predicate is about. A
    /// parameter's own name is no use.
    fn visit_bounds(&mut self, item: Node, owner: SymbolId, depth: u32) {
        if let Some(params) = item.child_by_field_name("type_parameters") {
            let mut cursor = params.walk();
            for param in params.named_children(&mut cursor) {
                for field in ["bounds", "default_type", "type", "value"] {
                    if let Some(part) = param.child_by_field_name(field) {
                        self.visit(part, owner, None, depth + 1);
                    }
                }
            }
        }
        let mut cursor = item.walk();
        for child in item.named_children(&mut cursor) {
            if child.kind() == "where_clause" {
                self.visit_children(child, owner, None, depth + 1);
            }
        }
    }

    /// The constant, static, imported function or imported unit type a bare
    /// `identifier` in value position uses: its own name and the evidence
    /// for it. A name in capitals that this file neither declares nor
    /// imports is still a constant, which a glob brings in. A macro's flat
    /// tokens prove less: only a constant this file declares or imports.
    fn value_use(&self, node: Node) -> Option<(String, RelationTarget)> {
        let name = text(node, self.source);
        let capital = name.starts_with(|c: char| c.is_ascii_uppercase());
        let shadowed = if capital {
            self.bound_capitals.contains(name) || self.generics.contains(name)
        } else {
            self.bound.contains(name)
        };
        if shadowed {
            return None;
        }
        let constant = is_constant_name(name);
        let at = node.start_byte();
        let declared = self.global_reaches(name, at);
        let imported = self.imported.contains(name);
        if !(constant || declared || imported) {
            return None;
        }
        // `parent` walks down from the root, so it comes after the names.
        if !(declared || constant && imported)
            && node.parent().is_some_and(|p| p.kind() == "token_tree")
        {
            return None;
        }
        if declared && !imported {
            return Some((
                name.to_string(),
                RelationTarget {
                    path: Some(self.path.to_string()),
                    ..Default::default()
                },
            ));
        }
        Some(self.named_item(name, at))
    }

    /// Whether a capitalized `name` in a pattern at `at` is a constant or unit
    /// struct this file declares, directly or behind a `use`. It is then a use
    /// even where the pattern cannot fail: `let ZERO = x;` is valid after
    /// `const ZERO: () = ();`. A function or any other type of that name is
    /// only shadowed.
    fn names_constant(&self, name: &str, at: usize) -> bool {
        if self.global_reaches(name, at) {
            return true;
        }
        let paths = self.scope.import_paths.get(name);
        let blocks = self.scope.other_imports.get(name);
        paths
            .into_iter()
            .flatten()
            .zip(blocks.into_iter().flatten())
            .any(|(path, block)| block.contains(&at) && self.names_global(path, block))
    }

    /// Whether a constant or unit struct `name` of this file is in scope at
    /// `at`: declared in a block around it in the same module, or in the
    /// parent of a module that says `use super::*`.
    fn global_reaches(&self, name: &str, at: usize) -> bool {
        let Some(blocks) = self.globals.get(name) else {
            return false;
        };
        let module = self.scope.module_at(at);
        let inside = |outer: &std::ops::Range<usize>, block: &std::ops::Range<usize>| {
            outer.start <= block.start && block.end <= outer.end
        };
        let parent = self
            .scope
            .super_globs
            .iter()
            .any(|glob| glob.contains(&at))
            .then(|| self.scope.parent_of(module))
            .flatten();
        blocks.iter().any(|block| {
            block.contains(&at) && inside(module, block) || parent.is_some_and(|p| p == block)
        })
    }

    /// Whether the `use` path `path`, written in `block`, leads through this
    /// file's inline modules to a constant or unit struct declared there. A
    /// `crate::` path and one through another file prove nothing.
    fn names_global(&self, path: &[String], block: &std::ops::Range<usize>) -> bool {
        let Some((name, modules)) = path.split_last() else {
            return false;
        };
        let Some(blocks) = self.globals.get(name) else {
            return false;
        };
        let mut module = self.scope.module_at(block.start);
        for segment in modules {
            let next = match segment.as_str() {
                "self" => Some(module),
                "super" => self.scope.parent_of(module),
                name => self.scope.child_of(module, name),
            };
            let Some(next) = next else {
                return false;
            };
            module = next;
        }
        blocks.contains(module)
    }

    /// Whether a capitalized `name` in a pattern at `at` is a new local. An
    /// import or a glob there can bring in a constant of another file, so
    /// under one the name is taken for neither.
    fn binds_capital(&self, name: &str, at: usize) -> bool {
        let scope = &self.scope;
        self.bound_capitals.contains(name)
            && !self.names_constant(name, at)
            && !reaches(&scope.other_imports, name, at)
            && !reaches(&scope.std_imports, name, at)
            && !scope.opaque_globs.iter().any(|block| block.contains(&at))
            && !scope
                .variant_globs
                .iter()
                .any(|(block, variants)| block.contains(&at) && variants.contains(name))
    }

    /// The constants a parameter's or `let`'s pattern names. Its other names
    /// are locals, which [`Self::push_bindings`] records.
    fn visit_pattern_constants(&mut self, node: Node, owner: SymbolId, depth: u32) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            return;
        }
        if node.kind() == "identifier" {
            if text(node, self.source).starts_with(|c: char| c.is_ascii_uppercase()) {
                self.visit(node, owner, None, depth + 1);
            }
            return;
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            // A path's last segment is not a bare name.
            if child.kind() != "scoped_identifier" {
                self.visit_pattern_constants(child, owner, depth + 1);
            }
        }
    }

    /// The item a bare `name` at `at` stands for and its evidence: the
    /// original one behind an alias (`T` for `U` after `use a::T as U`).
    fn named_item(&self, name: &str, at: usize) -> (String, RelationTarget) {
        match self.aliased_item(name, at) {
            Some((original, module)) => (
                original,
                RelationTarget {
                    module,
                    ..Default::default()
                },
            ),
            None => (name.to_string(), self.bare_target(name, at)),
        }
    }

    fn visit_node(&mut self, node: Node, owner: SymbolId, impl_type: Option<&str>, depth: u32) {
        match node.kind() {
            "function_item" | "function_signature_item" => {
                let name = node
                    .child_by_field_name("name")
                    .map(|n| text(n, self.source).to_string())
                    .unwrap_or_default();
                let kind = if impl_type.is_some() {
                    SymbolKind::Method
                } else {
                    SymbolKind::Function
                };
                let parent = impl_type
                    .map(str::to_string)
                    .or_else(|| self.scope_owner(owner));
                let id = self.push_symbol(name, kind, location(node), parent);
                self.record_detail(node, id);
                self.visit_bounds(node, id, depth + 1);
                // Locals are per function: a nested `fn` starts from an empty
                // scope (it can't see its parent's locals) and the parent's
                // scope is restored once it's done.
                let mut locals = HashSet::new();
                let mut capitals = Vec::new();
                collect_bound_names(node, self.source, &mut locals, &mut capitals, 0);
                let capitals = capitals
                    .into_iter()
                    .filter(|(name, at)| !self.names_constant(name, *at))
                    .map(|(name, _)| name)
                    .collect();
                let outer_capitals = std::mem::replace(&mut self.bound_capitals, capitals);
                let outer = std::mem::replace(&mut self.bound, locals);
                let outer_fns = std::mem::take(&mut self.local_fns);
                let outer_self = std::mem::replace(&mut self.self_type, impl_type.map(type_base));
                let receivers = receivers::stated_receivers(
                    node,
                    self.source,
                    self.self_type.as_deref(),
                    |name, at| self.generics.contains(name) || self.std_name(name, at),
                )
                .into_iter()
                .filter_map(|(local, ty)| Some((local, self.type_evidence(ty)?)))
                .collect();
                let outer_receivers = std::mem::replace(&mut self.receivers, receivers);
                // A function body is not an impl/trait body: an `fn` or
                // `const` nested inside a method belongs to the method, not
                // to the enclosing type, so the impl type stops here.
                if let Some(params) = node.child_by_field_name("parameters") {
                    self.visit_children(params, id, None, depth + 1);
                }
                if let Some(return_type) = node.child_by_field_name("return_type") {
                    self.visit(return_type, id, None, depth + 1);
                }
                if let Some(body) = node.child_by_field_name("body") {
                    self.visit_children(body, id, None, depth + 1);
                }
                self.bound = outer;
                self.bound_capitals = outer_capitals;
                self.local_fns = outer_fns;
                self.self_type = outer_self;
                self.receivers = outer_receivers;
            }
            // A bare identifier reaching here is in value position — a call's
            // callee, an item's own name and a `use` path are all handled by
            // their own arms and never visited as one. It's recorded only when
            // it names a free function of this same file that no local
            // shadows: `let f = helper;`, `.map(helper)`, or `helper(x)` inside
            // a macro's token tree (`params![helper(x)]`), which tree-sitter
            // leaves unparsed and so can't be told apart from a value use —
            // hence `References`, never `Calls`. A closure bound by `let` in
            // the current function (`.filter(eligible)`) is recorded the same
            // way. A constant, a static and an imported name are uses too
            // (see `value_use`). Any other identifier (a local, a field) is
            // left alone.
            "identifier" => {
                let name = text(node, self.source);
                if self.local_fns.contains(name)
                    || (self.free_fns.contains(name) && !self.bound.contains(name))
                {
                    self.push_relation(
                        owner,
                        RelationKind::References,
                        name.to_string(),
                        location(node),
                    );
                } else if let Some((name, target)) = self.value_use(node) {
                    let relation =
                        self.push_relation(owner, RelationKind::References, name, location(node));
                    self.qualify(relation, target);
                }
            }
            // A type named in a signature, generic argument, annotation,
            // cast or struct literal (`-> Result<Request, u16>`,
            // `Request { .. }`) is a use of that type. Item names are never
            // visited as one: each declaring arm reads its name directly.
            "type_identifier" => {
                let name = text(node, self.source);
                if name != "Self" && name != "_" && !self.generics.contains(name) {
                    let (name, target) = self.named_item(name, node.start_byte());
                    let relation =
                        self.push_relation(owner, RelationKind::References, name, location(node));
                    self.qualify(relation, target);
                }
            }
            // Attribute arguments (`#[cfg(test)]`, `#[serde(default)]`) are
            // not value uses of anything; only their string literals are
            // kept, as before.
            "attribute_item" | "inner_attribute_item" => self.visit_literals(node, depth + 1),
            // A macro's arguments are a flat token stream: an identifier right
            // after `.` or `::` (`s.product`, `other::helper`) is a field,
            // method or path segment, never this file's free function.
            //
            // Inside one, `x.f(..)` and `m::f(..)` are calls the grammar
            // leaves unparsed, kept as `References` (a `m::f` path with the
            // evidence its qualifier gives), and `name!(..)` invokes a macro
            // of this file.
            "token_tree" => {
                let mut cursor = node.walk();
                for child in node.children(&mut cursor) {
                    let accessor = child
                        .prev_sibling()
                        .filter(|p| child.kind() == "identifier" && matches!(p.kind(), "." | "::"));
                    let called = child.next_named_sibling().is_some_and(|n| {
                        n.kind() == "token_tree" && text(n, self.source).starts_with('(')
                    });
                    // `limits::MAX` and `Self::MAX` need no call to be a use.
                    let constant = accessor.is_some_and(|a| a.kind() == "::")
                        && is_constant_name(text(child, self.source))
                        && child.next_sibling().is_none_or(|n| n.kind() != "::");
                    if let (Some(accessor), true) = (accessor, called || constant) {
                        let relation = self.push_relation(
                            owner,
                            RelationKind::References,
                            text(child, self.source).to_string(),
                            location(child),
                        );
                        let target = if accessor.kind() == "::" {
                            self.token_path_evidence(accessor, text(child, self.source))
                        } else {
                            // `x.f(..)`: the receiver evidence a method call
                            // outside a macro gets (see `call_evidence`).
                            // Only a name that starts the chain is the
                            // receiver: in `a.b.f(..)` the `b` before the
                            // call is a field, whatever local shares its name.
                            let receiver = accessor
                                .prev_sibling()
                                .filter(|r| {
                                    !r.prev_sibling()
                                        .is_some_and(|p| matches!(p.kind(), "." | "::"))
                                })
                                .and_then(|r| self.receiver_type(r));
                            method_target(receiver)
                        };
                        self.qualify(relation, target);
                    }
                    let name = text(child, self.source);
                    if accessor.is_none()
                        && child.kind() == "identifier"
                        && child.next_sibling().is_some_and(|n| n.kind() == "!")
                        && self.macros.contains(name)
                    {
                        self.push_relation(
                            owner,
                            RelationKind::Calls,
                            name.to_string(),
                            location(child),
                        );
                    }
                    if accessor.is_none()
                        && called
                        && child.kind() == "identifier"
                        && self.imported.contains(name)
                        && !self.bound.contains(name)
                    {
                        let relation = self.push_relation(
                            owner,
                            RelationKind::Calls,
                            name.to_string(),
                            location(child),
                        );
                        self.qualify(relation, self.bare_target(name, child.start_byte()));
                    }
                    if accessor.is_none() {
                        self.visit(child, owner, impl_type, depth + 1);
                    }
                }
            }
            // The macro's own name (`vec`, `params`) is not a value use. A
            // call is recorded for a macro of this file, and for one named
            // through a path (`mct_corpus::standard_tests!`), with the
            // evidence that path gives.
            "macro_invocation" => {
                if let Some(mac) = node.child_by_field_name("macro") {
                    if let Some((name, name_node)) = call_target(mac, self.source) {
                        let qualified = mac.kind() == "scoped_identifier";
                        if qualified || self.macros.contains(&name) {
                            let target = self.call_evidence(mac, &name);
                            let relation = self.push_relation(
                                owner,
                                RelationKind::Calls,
                                name,
                                location(name_node),
                            );
                            if qualified {
                                self.qualify(relation, target);
                            }
                        }
                    }
                }
                let mut cursor = node.walk();
                for child in node.children(&mut cursor) {
                    if child.kind() == "token_tree" {
                        self.visit(child, owner, impl_type, depth + 1);
                    }
                }
            }
            "macro_definition" => {
                if let Some(name) = node.child_by_field_name("name") {
                    self.macros.insert(text(name, self.source).to_string());
                }
                let parent = self.scope_owner(owner);
                let id = self.push_named(node, SymbolKind::Function, parent);
                // Calls and function uses in a macro rule's transcriber
                // belong to the macro; the matcher only binds metavariables.
                let mut cursor = node.walk();
                let rules: Vec<Node> = node
                    .named_children(&mut cursor)
                    .filter(|r| r.kind() == "macro_rule")
                    .collect();
                for rule in rules {
                    if let Some(right) = rule.child_by_field_name("right") {
                        self.visit(right, id, None, depth + 1);
                    }
                }
            }
            "parameter" => {
                if let Some(pattern) = node.child_by_field_name("pattern") {
                    self.push_bindings(pattern, owner, SymbolKind::Variable, depth + 1);
                    self.visit_pattern_constants(pattern, owner, depth + 1);
                }
                if let Some(ty) = node.child_by_field_name("type") {
                    self.visit(ty, owner, None, depth + 1);
                }
            }
            "closure_parameters" => {
                let mut cursor = node.walk();
                for param in node.named_children(&mut cursor) {
                    if param.kind() == "parameter" {
                        self.visit(param, owner, None, depth + 1);
                    } else {
                        self.push_bindings(param, owner, SymbolKind::Variable, depth + 1);
                        self.visit_pattern_constants(param, owner, depth + 1);
                    }
                }
            }
            // `for pat in iter`, `if let pat = value` / `while let` and a
            // `match` arm bind their pattern's names for the block they guard,
            // like a `let` does. A guard (`pat if cond`) only reads them.
            "for_expression" | "let_condition" | "match_arm" => {
                if let Some(pattern) = node.child_by_field_name("pattern") {
                    if pattern.kind() == "match_pattern" {
                        let guard = pattern.child_by_field_name("condition");
                        let mut cursor = pattern.walk();
                        for part in pattern.named_children(&mut cursor) {
                            if guard.is_none_or(|g| g.id() != part.id()) {
                                self.push_bindings(part, owner, SymbolKind::Variable, depth + 1);
                            }
                        }
                    } else {
                        self.push_bindings(pattern, owner, SymbolKind::Variable, depth + 1);
                    }
                }
                // The pattern is still walked: its paths and types are uses.
                self.visit_children(node, owner, impl_type, depth + 1);
            }
            "let_declaration" => {
                let value = node.child_by_field_name("value");
                if let Some(pattern) = node.child_by_field_name("pattern") {
                    if value.is_some_and(|v| v.kind() == "closure_expression")
                        && pattern.kind() == "identifier"
                    {
                        let name = text(pattern, self.source).to_string();
                        let id = self.push_symbol(
                            name.clone(),
                            SymbolKind::Function,
                            location(node),
                            self.callable_owner(owner),
                        );
                        if let Some(closure) = value {
                            self.visit_children(closure, id, None, depth + 1);
                        }
                        // Registered after its body: a closure can't name
                        // itself, so only later statements can use it.
                        self.local_fns.insert(name);
                        return;
                    }
                    self.push_bindings(pattern, owner, SymbolKind::Variable, depth + 1);
                    self.visit_pattern_constants(pattern, owner, depth + 1);
                }
                if let Some(ty) = node.child_by_field_name("type") {
                    self.visit(ty, owner, None, depth + 1);
                }
                if let Some(value) = value {
                    self.visit(value, owner, None, depth + 1);
                }
                if let Some(alt) = node.child_by_field_name("alternative") {
                    self.visit(alt, owner, None, depth + 1);
                }
            }
            "struct_item" | "union_item" => {
                let name = node
                    .child_by_field_name("name")
                    .map(|n| text(n, self.source).to_string())
                    .unwrap_or_default();
                let parent = self.scope_owner(owner);
                let id = self.push_symbol(name.clone(), SymbolKind::Struct, location(node), parent);
                self.record_detail(node, id);
                self.visit_bounds(node, id, depth + 1);
                if let Some(body) = node.child_by_field_name("body") {
                    self.visit(body, id, Some(&name), depth + 1);
                }
            }
            "enum_item" => {
                let name = node
                    .child_by_field_name("name")
                    .map(|n| text(n, self.source).to_string())
                    .unwrap_or_default();
                let parent = self.scope_owner(owner);
                let id = self.push_symbol(name.clone(), SymbolKind::Enum, location(node), parent);
                self.record_detail(node, id);
                self.visit_bounds(node, id, depth + 1);
                if let Some(body) = node.child_by_field_name("body") {
                    self.visit(body, id, Some(&name), depth + 1);
                }
            }
            "field_declaration" => {
                let id = self.push_named(node, SymbolKind::Field, impl_type.map(str::to_string));
                if let Some(ty) = node.child_by_field_name("type") {
                    self.visit(ty, id, None, depth + 1);
                }
            }
            "ordered_field_declaration_list" => {
                let mut cursor = node.walk();
                let mut index = 0;
                for field in node.named_children(&mut cursor) {
                    if matches!(
                        field.kind(),
                        "attribute_item" | "visibility_modifier" | "line_comment" | "block_comment"
                    ) {
                        continue;
                    }
                    let id = self.push_symbol(
                        index.to_string(),
                        SymbolKind::Field,
                        location(field),
                        impl_type.map(str::to_string),
                    );
                    self.visit(field, id, None, depth + 1);
                    index += 1;
                }
            }
            "enum_variant" => {
                let name = node
                    .child_by_field_name("name")
                    .map(|n| text(n, self.source).to_string())
                    .unwrap_or_default();
                let id = self.push_symbol(
                    name.clone(),
                    SymbolKind::Constant,
                    location(node),
                    impl_type.map(str::to_string),
                );
                if let Some(body) = node.child_by_field_name("body") {
                    self.visit(body, id, Some(&name), depth + 1);
                }
                if let Some(value) = node.child_by_field_name("value") {
                    self.visit(value, id, None, depth + 1);
                }
            }
            // Associated types/consts of an `impl`/`trait` hang off the type,
            // like its methods do.
            "type_item" | "associated_type" => {
                let id = self.push_named(
                    node,
                    SymbolKind::TypeAlias,
                    self.item_parent(impl_type, owner),
                );
                self.record_detail(node, id);
                self.visit_bounds(node, id, depth + 1);
                if node.kind() == "associated_type" {
                    if let Some(bounds) = node.child_by_field_name("bounds") {
                        self.visit(bounds, id, None, depth + 1);
                    }
                }
                if let Some(ty) = node.child_by_field_name("type") {
                    self.visit(ty, id, None, depth + 1);
                }
            }
            "const_item" | "static_item" => {
                let kind = if node.kind() == "static_item" {
                    SymbolKind::Variable
                } else {
                    SymbolKind::Constant
                };
                let id = self.push_named(node, kind, self.item_parent(impl_type, owner));
                self.record_detail(node, id);
                if let Some(ty) = node.child_by_field_name("type") {
                    self.visit(ty, id, None, depth + 1);
                }
                if let Some(value) = node.child_by_field_name("value") {
                    self.visit(value, id, impl_type, depth + 1);
                }
            }
            "trait_item" => {
                let name = node
                    .child_by_field_name("name")
                    .map(|n| text(n, self.source).to_string())
                    .unwrap_or_default();
                let parent = self.scope_owner(owner);
                let id = self.push_symbol(name.clone(), SymbolKind::Trait, location(node), parent);
                self.record_detail(node, id);
                self.visit_bounds(node, id, depth + 1);
                if let Some(bounds) = node.child_by_field_name("bounds") {
                    let mut cursor = bounds.walk();
                    for bound in bounds.named_children(&mut cursor) {
                        if let Some((trait_name, target)) = self.trait_reference(bound) {
                            let base = trait_name_node(bound).unwrap_or(bound);
                            let relation = self.push_relation(
                                id,
                                RelationKind::Extends,
                                trait_name,
                                location(base),
                            );
                            self.qualify(relation, target);
                        }
                    }
                }
                if let Some(body) = node.child_by_field_name("body") {
                    self.visit_children(body, id, Some(&name), depth + 1);
                }
            }
            "impl_item" => {
                self.visit_bounds(node, owner, depth + 1);
                let type_name = node
                    .child_by_field_name("type")
                    .map(|n| text(n, self.source).to_string())
                    .unwrap_or_default();
                if let Some(trait_node) = node.child_by_field_name("trait") {
                    let relation = match self.trait_reference(trait_node) {
                        Some((trait_name, target)) => {
                            let relation = self.push_relation(
                                owner,
                                RelationKind::Implements,
                                trait_name,
                                location(node),
                            );
                            self.qualify(relation, target);
                            relation
                        }
                        None => {
                            let trait_name = text(trait_node, self.source).to_string();
                            self.push_relation(
                                owner,
                                RelationKind::Implements,
                                trait_name,
                                location(node),
                            )
                        }
                    };
                    if let Some(relation) = relation {
                        self.impl_relations.push((relation, type_base(&type_name)));
                    }
                }
                if let Some(body) = node.child_by_field_name("body") {
                    // An associated type of `impl Trait for T` is required by
                    // the trait and only ever named through it, so it is
                    // recorded as used (like a harness-invoked function)
                    // instead of surfacing as dead code.
                    if node.child_by_field_name("trait").is_some() {
                        let mut cursor = body.walk();
                        for item in body.named_children(&mut cursor) {
                            if item.kind() != "type_item" {
                                continue;
                            }
                            if let Some(name) = item.child_by_field_name("name") {
                                self.push_relation(
                                    owner,
                                    RelationKind::References,
                                    text(name, self.source).to_string(),
                                    location(name),
                                );
                            }
                        }
                    }
                    let before = self.symbols.len();
                    self.visit_children(body, owner, Some(&type_name), depth + 1);
                    if let Some(trait_node) = node.child_by_field_name("trait") {
                        self.push_trait_overrides(trait_node, body, before);
                    }
                }
            }
            "mod_item" => {
                let name = node
                    .child_by_field_name("name")
                    .map(|n| text(n, self.source).to_string())
                    .unwrap_or_default();
                let parent = self.scope_owner(owner);
                let id = self.push_symbol(name.clone(), SymbolKind::Module, location(node), parent);
                if let Some(body) = node.child_by_field_name("body") {
                    self.inline_module_ids.insert(id);
                    self.visit_children(body, id, None, depth + 1);
                } else if !name.is_empty() {
                    // `mod name;` pulls in the file `name.rs`: a dependency
                    // on the Module of a file under a `name` path segment
                    // (`name/mod.rs` is named `mod` and is not matched).
                    let relation = self.push_relation(
                        owner,
                        RelationKind::Imports,
                        name.clone(),
                        location(node),
                    );
                    self.qualify(
                        relation,
                        RelationTarget {
                            module: Some(name),
                            kind: Some(SymbolKind::Module),
                            ..Default::default()
                        },
                    );
                }
            }
            "use_declaration" => {
                if let Some(argument) = node.child_by_field_name("argument") {
                    let mut names = Vec::new();
                    collect_use_names_at_depth(argument, self.source, &[], &mut names, 0);
                    let external = is_std_path(text(argument, self.source));
                    for used in names {
                        let name = used.original.unwrap_or(used.name);
                        // The module before a `*`, as `mod name;` names it.
                        let module = used.glob
                            && !external
                            && name.starts_with(|c: char| c.is_ascii_lowercase());
                        let target = RelationTarget {
                            qualifier: used.qualifier,
                            module: if module {
                                Some(name.clone())
                            } else {
                                used.module
                            },
                            kind: module.then_some(SymbolKind::Module),
                            external,
                            ..Default::default()
                        };
                        let relation =
                            self.push_relation(owner, RelationKind::Imports, name, used.loc);
                        self.qualify(relation, target);
                    }
                }
            }
            "call_expression" => {
                if self.mentions_axum {
                    self.routes
                        .extend(http_routes::axum_routes(node, self.source));
                }
                if self.mentions_http_client {
                    self.join_points
                        .extend(http_routes::use_of(node, owner, self.source));
                }
                if let Some(function) = node.child_by_field_name("function") {
                    if let Some((name, name_node)) = call_target(function, self.source) {
                        let aliased = (function.kind() == "identifier")
                            .then(|| self.aliased_item(&name, function.start_byte()))
                            .flatten();
                        let (name, target) = match aliased {
                            Some((original, module)) => (
                                original,
                                RelationTarget {
                                    module,
                                    ..Default::default()
                                },
                            ),
                            None => {
                                let target = self.call_evidence(function, &name);
                                (name, target)
                            }
                        };
                        let relation = self.push_relation(
                            owner,
                            RelationKind::Calls,
                            name,
                            location(name_node),
                        );
                        self.qualify(relation, target);
                    }
                    // A bare or path callee is already the `Calls` above;
                    // visiting it would record it a second time as a value
                    // use. A
                    // turbofish (`helper::<T>`, `it.sum::<T>`) is looked
                    // through, so a method's receiver chain is still walked.
                    let callee = if function.kind() == "generic_function" {
                        // The types of the turbofish are used here:
                        // `size_of::<Turbo>()`, `o.is::<Marker>()`.
                        if let Some(arguments) = function.child_by_field_name("type_arguments") {
                            self.visit(arguments, owner, impl_type, depth + 1);
                        }
                        function.child_by_field_name("function").unwrap_or(function)
                    } else {
                        function
                    };
                    match callee.kind() {
                        "identifier" => {}
                        "scoped_identifier" => {
                            self.visit_path_qualifier(callee, owner, impl_type, depth + 1)
                        }
                        _ => self.visit(callee, owner, impl_type, depth + 1),
                    }
                }
                if let Some(arguments) = node.child_by_field_name("arguments") {
                    self.visit_children(arguments, owner, impl_type, depth + 1);
                }
            }
            // A path in value position (`Arc::new(m::Parser)`, `let f =
            // other::helper;`) references its last segment with the same
            // evidence a call through that path gets, so `other::helper`
            // must live under `other` and never resolves to this file's
            // `helper`. A type path (`m::Request`) references its type the same
            // way. Either path also uses the type it goes through
            // (`Dimension` in `Dimension::Kind`). Labels/lifetimes
            // (`'helper:`) are no use of anything.
            "scoped_identifier" | "scoped_type_identifier" => {
                if let Some(name_node) = node.child_by_field_name("name") {
                    let name = text(name_node, self.source).to_string();
                    let target = self.call_evidence(node, &name);
                    let relation = self.push_relation(
                        owner,
                        RelationKind::References,
                        name,
                        location(name_node),
                    );
                    self.qualify(relation, target);
                }
                self.visit_path_qualifier(node, owner, impl_type, depth + 1);
            }
            "label" | "lifetime" => {}
            "string_literal" | "raw_string_literal" => self.push_literal(node),
            _ => self.visit_children(node, owner, impl_type, depth + 1),
        }
    }

    /// What the callee expression proves about the called symbol: `Type::f`
    /// and `Self::f`/`self.f()` name the type it is declared in, a
    /// `std`/`core`/`alloc` path is external, and a bare call to a free
    /// function of this file that no local shadows stays in this file. A
    /// module path (`rand::f`, `crate::m::f`) names the module the target
    /// must live under, and another receiver (`x.f()`) can only reach a
    /// method, never provably which one.
    fn call_evidence(&self, function: Node, name: &str) -> RelationTarget {
        let function = if function.kind() == "generic_function" {
            function.child_by_field_name("function").unwrap_or(function)
        } else {
            function
        };
        match function.kind() {
            "identifier" if self.std_name(name, function.start_byte()) => RelationTarget {
                external: true,
                ..Default::default()
            },
            "identifier" if self.free_fns.contains(name) && !self.bound.contains(name) => {
                RelationTarget {
                    path: Some(self.path.to_string()),
                    ..Default::default()
                }
            }
            "identifier" => RelationTarget {
                module: self.imported_from(name, function.start_byte()),
                ..Default::default()
            },
            "scoped_identifier" | "scoped_type_identifier" => {
                match function.child_by_field_name("path") {
                    Some(path) => {
                        // `<T as Tr>::f` is an item of the trait `Tr`.
                        let path = path
                            .named_child(0)
                            .filter(|n| n.kind() == "qualified_type")
                            .and_then(|n| n.child_by_field_name("alias"))
                            .unwrap_or(path);
                        self.scoped_target(text(path, self.source), path.start_byte(), name)
                    }
                    None => RelationTarget::default(),
                }
            }
            "field_expression" => {
                let receiver = function
                    .child_by_field_name("value")
                    .and_then(|v| self.receiver_type(v));
                method_target(receiver)
            }
            _ => RelationTarget::default(),
        }
    }

    /// The type a method call's receiver is proven to have, with the module
    /// its import names it through: `self`'s `impl`/`trait` type, the
    /// stated type of a local in `receivers`, or the stated type of a field
    /// of either (`self.index`, `self.a.b`) when this file declares the
    /// struct. Inherited or trait-provided members are not followed.
    fn receiver_type(&self, receiver: Node) -> Option<Receiver> {
        match receiver.kind() {
            "self" => self.self_type.clone().map(Receiver::SelfValue),
            "field_expression" => {
                let owner = match self.receiver_type(receiver.child_by_field_name("value")?)? {
                    Receiver::SelfValue(ty) | Receiver::Local(ty, _) => ty,
                };
                let field = text(receiver.child_by_field_name("field")?, self.source);
                let (ty, at) = self.field_types.get(&(owner, field.to_string()))?;
                if self.generics.contains(ty)
                    || self.std_name(ty, *at)
                    || self.unprovable_crate_import(ty)
                {
                    return None;
                }
                let (ty, module) = self.type_evidence(ty.clone())?;
                Some(Receiver::Local(ty, module))
            }
            "identifier" => match text(receiver, self.source) {
                "self" => self.self_type.clone().map(Receiver::SelfValue),
                name => self
                    .receivers
                    .get(name)
                    .map(|(ty, module)| Receiver::Local(ty.clone(), module.clone())),
            },
            _ => None,
        }
    }

    /// A stated type as receiver evidence: the type, plus the crate its
    /// `use` reaches it in as module evidence (`serde_json` for
    /// `use serde_json::Value`, so a same-named type of this repository is
    /// never the target; see [`Self::import_crate`] for when a path proves
    /// none). A type this file both declares
    /// and imports, imports from two crates, or imports under an alias (its
    /// methods' parent has the real name) proves nothing.
    /// Whether `ty` is imported from a crate root this file cannot name as
    /// module evidence: in a test, example, bench or binary, `use x::T` may
    /// be this package's own library or another crate (`tempfile::TempDir`),
    /// so a field of that type proves no type of the repository.
    fn unprovable_crate_import(&self, ty: &str) -> bool {
        may_import_own_package(self.path)
            && self
                .scope
                .import_crates
                .get(ty)
                .is_some_and(|roots| roots.iter().flatten().any(|root| !self.local_root(root)))
    }

    fn type_evidence(&self, ty: String) -> Option<(String, Option<String>)> {
        if self.scope.aliases.contains(&ty) {
            return None;
        }
        match self.scope.import_crates.get(&ty).map(Vec::as_slice) {
            None => Some((ty, None)),
            Some(_) if self.scope.declared.contains(&ty) => None,
            Some(roots) if roots.windows(2).all(|w| w[0] == w[1]) => {
                let module = roots
                    .first()
                    .and_then(|root| self.import_crate(root.as_deref()));
                Some((ty, module))
            }
            Some(_) => None,
        }
    }

    /// What the path before an item's last segment (`a::b` in `a::b::f`)
    /// proves about that item.
    fn path_target(&self, path: &str, at: usize) -> RelationTarget {
        if is_std_path(path) {
            return RelationTarget {
                external: true,
                ..Default::default()
            };
        }
        let mut segments = path_segments(path);
        // `Book::new` after `use m::Ledger as Book`: the type's own name.
        if let [only] = segments.as_mut_slice() {
            if only.starts_with(|c: char| c.is_ascii_uppercase()) {
                if let Some((original, _)) = self.aliased_item(only, at) {
                    *only = original;
                }
            }
        }
        // `Vec::new`, `fmt::Formatter` after `use std::fmt`: the path starts
        // at a prelude or `std` name nothing in this file redefines.
        if segments
            .first()
            .is_some_and(|first| self.std_name(first, at))
        {
            return RelationTarget {
                external: true,
                ..Default::default()
            };
        }
        let qualifier = match segments.last().map(String::as_str) {
            Some("Self") => {
                segments.pop();
                self.self_type.clone()
            }
            Some(last) if last.starts_with(|c: char| c.is_ascii_uppercase()) => segments.pop(),
            _ => None,
        };
        // What's left is the module path: `self::f` stays in this
        // file, `rand::f`/`crate::m::f` must live under `rand`/`m`;
        // a bare `crate::`/`super::` proves nothing.
        let (path, module) = match segments.last().map(String::as_str) {
            Some("self") => (Some(self.path.to_string()), None),
            Some("crate" | "super") | None => (None, None),
            Some(_) if self.through_inline_modules(&segments, at) => {
                (Some(self.path.to_string()), segments.pop())
            }
            Some(_) => (None, segments.pop()),
        };
        RelationTarget {
            qualifier,
            path,
            module,
            ..Default::default()
        }
    }

    /// What `path::name(..)` proves: [`Self::path_target`], and a member
    /// call for `u64::from(x)`: core's blanket impls make every primitive a
    /// `From`/`TryFrom` (and `Into`/`TryInto`) of its own, and a primitive
    /// has no inherent method, so a repository impl is never the only
    /// candidate.
    fn scoped_target(&self, path: &str, at: usize, name: &str) -> RelationTarget {
        let mut target = self.path_target(path, at);
        if CONVERSIONS.contains(&name) && self.unshadowed_primitive(path, at) {
            target.external = false;
            target.member = true;
        }
        target
    }

    /// [`Self::scoped_target`] for a path inside a macro's flat token stream,
    /// read backwards from the `::` before the item (`format :: f (..)`).
    fn token_path_evidence(&self, accessor: Node, name: &str) -> RelationTarget {
        let mut segments = Vec::new();
        let mut separator = Some(accessor);
        while let Some(sep) = separator.filter(|s| s.kind() == "::") {
            let Some(segment) = sep
                .prev_sibling()
                .filter(|n| matches!(n.kind(), "identifier" | "self" | "crate" | "super"))
            else {
                break;
            };
            segments.push(text(segment, self.source));
            separator = segment.prev_sibling();
        }
        if segments.is_empty() {
            return RelationTarget::default();
        }
        segments.reverse();
        self.scoped_target(&segments.join("::"), accessor.start_byte(), name)
    }

    /// Whether `name`, written bare in this file, can only be the standard
    /// library's: imported from `std`/`core`/`alloc`, and from nowhere else,
    /// where it is used, or one of the prelude's names with nothing in the file that could
    /// shadow it — no item, `use` or local of that name, and no glob import
    /// that could bring one in where it is used (`at`, a byte offset). The
    /// name alone is never enough.
    fn std_name(&self, name: &str, at: usize) -> bool {
        // A pattern names a variant with a capital (`Some(x)`), which the
        // bound-name scan also collects; only a lowercase local shadows.
        let local = name.starts_with(|c: char| c.is_ascii_lowercase())
            && (self.bound.contains(name) || self.local_fns.contains(name));
        if local || self.scope.declared.contains(name) {
            return false;
        }
        let reaches = |imports: &HashMap<String, Vec<std::ops::Range<usize>>>| {
            imports
                .get(name)
                .is_some_and(|reaches| reaches.iter().any(|reach| reach.contains(&at)))
        };
        let imported_here = reaches(&self.scope.other_imports)
            || self
                .scope
                .variant_globs
                .iter()
                .any(|(reach, variants)| reach.contains(&at) && variants.contains(name));
        // An explicit import wins over any glob in its block. Where it
        // doesn't reach, the name is judged as a prelude name instead.
        if reaches(&self.scope.std_imports) {
            return !imported_here;
        }
        PRELUDE.contains(&name)
            && !imported_here
            && !self
                .scope
                .opaque_globs
                .iter()
                .any(|scope| scope.contains(&at))
    }

    /// Whether a module path (`inner`, `self::inner::deeper`) only goes
    /// through inline modules of this file: its first module is declared in
    /// a block reaching `at` (`at`, a byte offset) and no `use` there brings
    /// in another item of that name, and every later one is declared inline
    /// here too. Its items are then in this file.
    fn through_inline_modules(&self, segments: &[String], at: usize) -> bool {
        let modules = match segments.first().map(String::as_str) {
            Some("self") => &segments[1..],
            _ => segments,
        };
        let Some((first, rest)) = modules.split_first() else {
            return false;
        };
        let reaches = |name: &str, map: &HashMap<String, Vec<std::ops::Range<usize>>>| {
            map.get(name)
                .is_some_and(|reaches| reaches.iter().any(|reach| reach.contains(&at)))
        };
        reaches(first, &self.scope.inline_modules)
            && !reaches(first, &self.scope.other_imports)
            && rest
                .iter()
                .all(|name| self.scope.inline_modules.contains_key(name))
    }

    /// Whether `path` is one primitive type name (`u64`, `str`) that no
    /// item, `use` or glob import of this file can shadow where it is
    /// written (`at`): a `mod u64` would be a path like any other.
    fn unshadowed_primitive(&self, path: &str, at: usize) -> bool {
        let name = path.trim();
        PRIMITIVES.contains(&name)
            && !self
                .scope
                .primitive_shadows
                .get(name)
                .is_some_and(|reaches| reaches.iter().any(|reach| reach.contains(&at)))
            && !self
                .scope
                .other_imports
                .get(name)
                .is_some_and(|reaches| reaches.iter().any(|reach| reach.contains(&at)))
            && !self
                .scope
                .opaque_globs
                .iter()
                .any(|scope| scope.contains(&at))
    }

    /// What a bare name written at `at` proves about its target: external
    /// when it can only be the standard library's ([`Self::std_name`]), and
    /// otherwise the crate a `use` reaching it there brings it in from
    /// ([`Self::imported_from`]).
    fn bare_target(&self, name: &str, at: usize) -> RelationTarget {
        if self.std_name(name, at) {
            return RelationTarget {
                external: true,
                ..Default::default()
            };
        }
        RelationTarget {
            module: self.imported_from(name, at),
            ..Default::default()
        }
    }

    /// The crate a bare `name` written at `at` comes from, when every `use`
    /// of it whose block reaches `at` names that same crate (`serde` for
    /// `use serde::Serialize`): the target then lives under it, never in a
    /// same-named item elsewhere in this repository. A name this file
    /// declares, binds locally or also imports from `std`, and an alias (the
    /// real item has another name), prove nothing; see
    /// [`Self::import_crate`] for the paths that do.
    fn imported_from(&self, name: &str, at: usize) -> Option<String> {
        let local = name.starts_with(|c: char| c.is_ascii_lowercase())
            && (self.bound.contains(name) || self.local_fns.contains(name));
        if local
            || self.scope.declared.contains(name)
            || self.scope.aliases.contains(name)
            || self.scope.std_imports.contains_key(name)
        {
            return None;
        }
        let roots = self.scope.import_crates.get(name)?;
        let reaches = self.scope.other_imports.get(name)?;
        let mut here = roots
            .iter()
            .zip(reaches)
            .filter(|(_, reach)| reach.contains(&at))
            .map(|(root, _)| root);
        let first = here.next()?;
        if !here.all(|root| root == first) {
            return None;
        }
        self.import_crate(first.as_deref())
    }

    /// `draw()` after `use bbb_lib::render as draw;`: the item's own name
    /// and the crate its path starts at, when every `use` of `draw` that
    /// reaches `at` is that same alias and nothing in this file declares or
    /// binds `draw` itself.
    fn aliased_item(&self, name: &str, at: usize) -> Option<(String, Option<String>)> {
        // `bound` also has the constants a pattern names, capitals all.
        let local = if name.starts_with(|c: char| c.is_ascii_uppercase()) {
            self.bound_capitals.contains(name)
        } else {
            self.bound.contains(name) || self.local_fns.contains(name)
        };
        if local
            || !self.scope.aliases.contains(name)
            || self.scope.declared.contains(name)
            || self.scope.std_imports.contains_key(name)
        {
            return None;
        }
        let roots = self.scope.import_crates.get(name)?;
        let originals = self.scope.import_originals.get(name)?;
        let reaches = self.scope.other_imports.get(name)?;
        let mut here = roots
            .iter()
            .zip(originals)
            .zip(reaches)
            .filter(|(_, reach)| reach.contains(&at))
            .map(|(pair, _)| pair);
        let (root, original) = here.next()?;
        if !here.all(|pair| pair == (root, original)) {
            return None;
        }
        Some((original.clone()?, self.import_crate(root.as_deref())))
    }

    /// Whether a `use` path's first segment names something of this file
    /// (a module it declares, or a name another import brings in) rather
    /// than a crate.
    fn local_root(&self, root: &str) -> bool {
        self.scope.declared.contains(root)
            || self.scope.other_imports.contains_key(root)
            || self.scope.std_imports.contains_key(root)
    }

    /// The crate a `use` path starting at `root` proves its item lives
    /// under. The crate name, unlike a module of the path, still holds when
    /// the item is re-exported (`use app::server::Args` for an `Args` of
    /// `app/src/query.rs`). It proves nothing for:
    /// - a `crate::`/`self::`/`super::` path (`root` is none): the item may
    ///   sit in an inline `mod` of any file;
    /// - a path from a module this file declares or imports
    ///   (`mod support; use support::Query;`, valid since Rust 2018), which
    ///   a `#[path]` may place anywhere;
    /// - a test, example, bench, binary or build script: it may import its
    ///   own package's library by the package's name, which no path of this
    ///   repository needs to spell (`use app::f` in `tests/` of a package at
    ///   the root, or of one in a directory named otherwise).
    fn import_crate(&self, root: Option<&str>) -> Option<String> {
        let root = root?;
        if self.local_root(root) || may_import_own_package(self.path) {
            return None;
        }
        Some(root.to_string())
    }

    /// The trait an `impl Trait for T` or a supertrait bound names — its last
    /// path segment without generic arguments (`From` for `From<u32>`,
    /// `Display` for `fmt::Display`) — and what the syntax proves about it:
    /// a trait, reached through that path or, bare, possibly the prelude's.
    fn trait_reference(&self, node: Node) -> Option<(String, RelationTarget)> {
        let base = trait_base(node);
        let name_node = trait_name_node(node)?;
        let name = text(name_node, self.source).to_string();
        let mut target = match base.child_by_field_name("path") {
            Some(path) if base.kind() == "scoped_type_identifier" => {
                self.path_target(text(path, self.source), path.start_byte())
            }
            _ => self.bare_target(&name, name_node.start_byte()),
        };
        if !target.external {
            target.kind = Some(SymbolKind::Trait);
        }
        Some((name, target))
    }

    /// D8: every `fn` of `impl Trait for T` overrides `Trait`'s method of
    /// that name. The trait is named, so the relation is qualified by it
    /// (and external when the trait is proven to be std's); `before` is the
    /// symbol count before the impl body was visited, so only its own
    /// methods are matched.
    fn push_trait_overrides(&mut self, trait_node: Node, body: Node, before: usize) {
        let Some((trait_name, mut target)) = self.trait_reference(trait_node) else {
            return;
        };
        target.qualifier = Some(trait_name);
        if !target.external {
            target.kind = Some(SymbolKind::Method);
        }
        let mut cursor = body.walk();
        let methods: Vec<Node> = body
            .named_children(&mut cursor)
            .filter(|item| item.kind() == "function_item")
            .collect();
        for item in methods {
            let Some(name_node) = item.child_by_field_name("name") else {
                continue;
            };
            let name = text(name_node, self.source).to_string();
            let line = location(item).line;
            let Some(id) = self.symbols[before..]
                .iter()
                .find(|s| s.name == name && s.location.line == line)
                .map(|s| s.id)
            else {
                continue;
            };
            let relation =
                self.push_relation(id, RelationKind::Overrides, name, location(name_node));
            self.qualify(relation, target.clone());
        }
    }

    /// Records the string literals under `node` and nothing else.
    fn visit_literals(&mut self, node: Node, depth: u32) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            return;
        }
        if matches!(node.kind(), "string_literal" | "raw_string_literal") {
            self.push_literal(node);
            return;
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            self.visit_literals(child, depth + 1);
        }
    }

    /// Records a string literal's fixed fragments — the text between
    /// `format!`-style `{...}` holes — each on the line it starts on.
    fn push_literal(&mut self, node: Node) {
        let raw = text(node, self.source);
        let Some(inner) = literal_body(raw) else {
            return;
        };
        let line = node.start_position().row as u32 + 1;
        let is_raw = node.kind() == "raw_string_literal";
        for (offset, fragment) in format_fragments(inner) {
            // Line of the fragment's first visible char, not of whitespace
            // (a newline) it may start with.
            let leading = fragment.len() - fragment.trim_start().len();
            let before = inner.get(..offset + leading).unwrap_or_default();
            let fragment_line = line + before.matches('\n').count() as u32;
            self.literals
                .push(&unescape(fragment, is_raw), fragment_line);
        }
    }

    /// The inline module `owner` is, when it is one (see
    /// [`Walker::inline_module_ids`]).
    fn module_owner(&self, owner: SymbolId) -> Option<String> {
        if !self.inline_module_ids.contains(&owner) {
            return None;
        }
        self.symbols.get(owner as usize).map(|s| s.name.clone())
    }

    /// The parent of an associated or module-level item: the enclosing
    /// `impl`/`trait` type, else the function or inline module around it.
    fn item_parent(&self, impl_type: Option<&str>, owner: SymbolId) -> Option<String> {
        impl_type
            .map(str::to_string)
            .or_else(|| self.scope_owner(owner))
    }

    /// The function or inline module an item is declared in.
    fn scope_owner(&self, owner: SymbolId) -> Option<String> {
        self.callable_owner(owner)
            .or_else(|| self.module_owner(owner))
    }

    fn callable_owner(&self, owner: SymbolId) -> Option<String> {
        self.symbols
            .get(owner as usize)
            .filter(|s| matches!(s.kind, SymbolKind::Function | SymbolKind::Method))
            .map(|s| s.name.clone())
    }

    fn push_bindings(&mut self, node: Node, owner: SymbolId, kind: SymbolKind, depth: u32) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            return;
        }
        match node.kind() {
            // An initial capital names a constant or enum variant in a
            // pattern (`LIMIT =>`, `None`), not a binding, unless the pattern
            // cannot fail and no constant explains it (`let N = 3;`).
            "identifier" | "shorthand_field_identifier"
                if !text(node, self.source).starts_with(|c: char| c.is_ascii_uppercase())
                    || self.binds_capital(text(node, self.source), node.start_byte()) =>
            {
                self.push_symbol(
                    text(node, self.source).to_string(),
                    kind,
                    location(node),
                    self.callable_owner(owner),
                );
            }
            "scoped_identifier" | "type_identifier" => {}
            _ => {
                let mut cursor = node.walk();
                let constructor = node.child_by_field_name("type");
                for child in node.named_children(&mut cursor) {
                    if constructor.is_some_and(|n| n.id() == child.id()) {
                        continue;
                    }
                    self.push_bindings(child, owner, kind, depth + 1);
                }
            }
        }
    }

    fn visit_attribute_references(&mut self, node: Node, owner: SymbolId) {
        let Some(attribute) = node.named_child(0) else {
            return;
        };
        let Some(name) = attribute.named_child(0) else {
            return;
        };
        let terminal = name.child_by_field_name("name").unwrap_or(name);
        let attribute_name = text(terminal, self.source);
        if attribute_name != "derive" {
            if !(matches!(
                attribute_name,
                "allow"
                    | "warn"
                    | "deny"
                    | "forbid"
                    | "cfg"
                    | "cfg_attr"
                    | "doc"
                    | "test"
                    | "inline"
                    | "repr"
                    | "must_use"
                    | "deprecated"
                    | "cold"
                    | "export_name"
                    | "link"
                    | "no_mangle"
                    | "path"
                    | "macro_export"
            ) || name.kind() == "identifier" && is_bare_builtin_attribute(attribute_name))
            {
                self.push_relation(
                    owner,
                    RelationKind::References,
                    attribute_name.to_string(),
                    location(terminal),
                );
            }
            return;
        }
        if let Some(args) = attribute.child_by_field_name("arguments") {
            let mut cursor = args.walk();
            for child in args.named_children(&mut cursor) {
                if child.kind() == "identifier"
                    && child.next_sibling().is_none_or(|n| n.kind() != "::")
                {
                    let name = text(child, self.source);
                    let relation = self.push_relation(
                        owner,
                        RelationKind::References,
                        name.to_string(),
                        location(child),
                    );
                    self.qualify(relation, self.bare_target(name, child.start_byte()));
                }
            }
        }
    }

    /// Records the type a `Type::item` path goes through (`Dimension` in
    /// `Dimension::Kind`, `Assessor` in `Assessor::new()`, `Type` in
    /// `m::Type::f`). Only a capitalized segment is taken for a type: a
    /// lowercase one is a module, and `Self` is the enclosing type itself.
    fn visit_path_qualifier(
        &mut self,
        scoped: Node,
        owner: SymbolId,
        impl_type: Option<&str>,
        depth: u32,
    ) {
        let Some(path) = scoped.child_by_field_name("path") else {
            return;
        };
        // `<Shop as Priced>::price` uses both.
        if path.kind() == "bracketed_type" {
            return self.visit(path, owner, impl_type, depth + 1);
        }
        let last = match path.kind() {
            "scoped_identifier" => path.child_by_field_name("name"),
            "generic_type" => path.child_by_field_name("type"),
            _ => Some(path),
        };
        let names_type = last.is_some_and(|last| {
            let name = text(last, self.source);
            name != "Self"
                && !self.generics.contains(name)
                && name.starts_with(|c: char| c.is_ascii_uppercase())
        });
        if !names_type {
            return;
        }
        match path.kind() {
            "identifier" | "type_identifier" => {
                let name = text(path, self.source);
                let (name, target) = self.named_item(name, path.start_byte());
                let relation =
                    self.push_relation(owner, RelationKind::References, name, location(path));
                self.qualify(relation, target);
            }
            _ => self.visit(path, owner, impl_type, depth + 1),
        }
    }

    fn push_named(&mut self, node: Node, kind: SymbolKind, parent: Option<String>) -> SymbolId {
        let name = node
            .child_by_field_name("name")
            .map(|n| text(n, self.source).to_string())
            .unwrap_or_default();
        self.push_symbol(name, kind, location(node), parent)
    }

    fn finish(mut self) -> ParsedFile {
        // `impl Tr for T` is `T implements Tr` when this file declares one
        // `T`; with none or two the file module stays the owner.
        for (relation, type_name) in std::mem::take(&mut self.impl_relations) {
            let mut types = self.symbols.iter().filter(|s| {
                s.name == type_name && matches!(s.kind, SymbolKind::Struct | SymbolKind::Enum)
            });
            if let (Some(ty), None) = (types.next(), types.next()) {
                let id = ty.id;
                if let Some(r) = self.relations.get_mut(relation) {
                    r.from = id;
                }
            }
        }
        self.join_points
            .extend(http_routes::resolve(self.routes, &self.symbols));
        ParsedFile {
            symbols: self.symbols,
            relations: self.relations,
            literals: self.literals.finish(),
            relation_targets: self.relation_targets,
            symbol_details: self.details,
            join_points: self.join_points,
            ..Default::default()
        }
    }
}

/// Whether a path is rooted in the standard library (`std::`, `core::`,
/// `alloc::`, optionally with a leading `::`) — the one case this parser can
/// prove a target lies outside the repository.
/// Whether a file at `path` is a crate target that may import its own
/// package's library by name: anything under `tests/`, `examples/`,
/// `benches/` or `src/bin/`, a `main.rs` or a `build.rs`.
fn may_import_own_package(path: &str) -> bool {
    let segments: Vec<&str> = path.split(['/', '\\']).collect();
    let file = segments.last().copied().unwrap_or_default();
    let dirs = &segments[..segments.len().saturating_sub(1)];
    matches!(file, "main.rs" | "build.rs")
        || dirs
            .iter()
            .any(|dir| matches!(*dir, "tests" | "examples" | "benches"))
        || dirs.windows(2).any(|pair| pair == ["src", "bin"])
}

fn is_std_path(path: &str) -> bool {
    let root = path
        .trim_start_matches("::")
        .split("::")
        .next()
        .unwrap_or_default()
        .trim();
    matches!(root, "std" | "core" | "alloc")
}

/// The primitive types, which only core implements methods on.
const PRIMITIVES: &[&str] = &[
    "bool", "char", "f32", "f64", "i128", "i16", "i32", "i64", "i8", "isize", "str", "u128", "u16",
    "u32", "u64", "u8", "usize",
];

/// The conversion methods core's blanket impls give every type.
const CONVERSIONS: &[&str] = &["from", "into", "try_from", "try_into"];

/// The names the Rust 2021 standard prelude puts in scope of every module
/// (types, variants, traits, the `drop` function and the `Debug`/`Hash`
/// derives), which an unshadowed bare name in a file can only mean.
const PRELUDE: &[&str] = &[
    "AsMut",
    "AsRef",
    "Box",
    "Clone",
    "Copy",
    "Debug",
    "Default",
    "DoubleEndedIterator",
    "Drop",
    "Eq",
    "Err",
    "ExactSizeIterator",
    "Extend",
    "Fn",
    "FnMut",
    "FnOnce",
    "From",
    "FromIterator",
    "Hash",
    "Into",
    "IntoIterator",
    "Iterator",
    "None",
    "Ok",
    "Option",
    "Ord",
    "PartialEq",
    "PartialOrd",
    "Result",
    "Send",
    "Sized",
    "Some",
    "String",
    "Sync",
    "ToOwned",
    "ToString",
    "TryFrom",
    "TryInto",
    "Unpin",
    "Vec",
    "drop",
];

/// A method call's evidence, from what its receiver is proven to be.
fn method_target(receiver: Option<Receiver>) -> RelationTarget {
    match receiver {
        // As before D5: `self.f()` is qualified by the impl/trait type only.
        Some(Receiver::SelfValue(qualifier)) => RelationTarget {
            qualifier: Some(qualifier),
            ..Default::default()
        },
        // A method (`x.f()` never calls a field, which takes `(x.f)()`) of
        // the local's stated type, through the module its `use` names.
        Some(Receiver::Local(qualifier, module)) => RelationTarget {
            qualifier: Some(qualifier),
            module,
            kind: Some(SymbolKind::Method),
            ..Default::default()
        },
        None => RelationTarget {
            member: true,
            ..Default::default()
        },
    }
}

/// A method call's receiver whose type is proven.
enum Receiver {
    /// `self`, of the enclosing `impl`/`trait` type.
    SelfValue(String),
    /// A local whose only binding states its type, and the module that
    /// type is imported through.
    Local(String, Option<String>),
}

/// What one file declares and imports, collected before it is walked.
#[derive(Default)]
struct FileScope {
    /// Every item name declared anywhere in the file (functions, types,
    /// traits, constants, macros, modules), whatever its scope: any of them
    /// may shadow a prelude name somewhere in the file. Associated items are
    /// left out — no bare name can reach them — and so are enum variants,
    /// unless a glob over their enum brings them in (`Level::Debug` doesn't
    /// shadow the `Debug` derive).
    declared: HashSet<String>,
    /// Item and standard import scopes that can shadow a primitive type.
    primitive_shadows: HashMap<String, Vec<std::ops::Range<usize>>>,
    /// Each inline module and the ranges where its name is visible.
    inline_modules: HashMap<String, Vec<std::ops::Range<usize>>>,
    /// Standard imports and the ranges where their names are visible.
    std_imports: HashMap<String, Vec<std::ops::Range<usize>>>,
    /// Other imports and the ranges where their names are visible.
    other_imports: HashMap<String, Vec<std::ops::Range<usize>>>,
    /// The crate each of those imports reaches its item in (`serde_json` in
    /// `use serde_json::Value`; none for a `crate::`/`self::`/`super::`
    /// path), once per import of the name, in the same order as
    /// `other_imports`.
    import_crates: HashMap<String, Vec<Option<String>>>,
    /// Names a `use … as name` gives another crate's or module's item.
    aliases: HashSet<String>,
    /// The item's own name behind each of those imports (`render` for
    /// `use b::render as draw`; none for a name imported unaliased), once per
    /// import of the name, in the same order as `other_imports`.
    import_originals: HashMap<String, Vec<Option<String>>>,
    /// The whole path of each of those imports, the item's own name last
    /// (empty for a `::` path, which starts at a crate), in the same order.
    import_paths: HashMap<String, Vec<Vec<String>>>,
    /// The whole file and every inline module in it.
    file: std::ops::Range<usize>,
    modules: Vec<InlineModule>,
    /// Blocks with a `use super::*` that is not opaque.
    super_globs: Vec<std::ops::Range<usize>>,
    /// Byte ranges of the blocks, modules or file where a glob import
    /// (`use m::*`) could bring in names this file can't see: the glob
    /// reaches only the block it is written in. A `use super::*` in a module
    /// declared inline at the top of the file only re-exposes this file's own
    /// items and imports, and a glob over an enum declared here only its
    /// variants, so neither is opaque.
    opaque_globs: Vec<std::ops::Range<usize>>,
    /// A glob over an enum declared in this file (`use Level::*`): the
    /// block it reaches and the variant names it brings in there.
    variant_globs: Vec<(std::ops::Range<usize>, HashSet<String>)>,
}

impl FileScope {
    /// The body of the innermost inline module around `at`, or the file.
    fn module_at(&self, at: usize) -> &std::ops::Range<usize> {
        self.modules
            .iter()
            .map(|module| &module.body)
            .filter(|body| body.contains(&at))
            .min_by_key(|body| body.len())
            .unwrap_or(&self.file)
    }

    /// The module the one with this `body` is declared in.
    fn parent_of(&self, body: &std::ops::Range<usize>) -> Option<&std::ops::Range<usize>> {
        let module = self.modules.iter().find(|module| module.body == *body)?;
        Some(self.module_at(module.block.start))
    }

    /// The only inline module `name` declared directly in the module `body`.
    fn child_of(
        &self,
        body: &std::ops::Range<usize>,
        name: &str,
    ) -> Option<&std::ops::Range<usize>> {
        let mut children = self
            .modules
            .iter()
            .filter(|module| module.name == name && module.block == *body);
        let child = children.next()?;
        children.next().is_none().then_some(&child.body)
    }
}

/// An inline module: its body, and the block it is declared in.
struct InlineModule {
    name: String,
    body: std::ops::Range<usize>,
    block: std::ops::Range<usize>,
}

/// A glob import: the path before its `*`, how many inline `mod`s it is
/// nested in, and the byte range of the block it is written in.
struct Glob {
    path: String,
    mod_depth: u32,
    reach: std::ops::Range<usize>,
}

fn collect_scope(root: Node, source: &str) -> FileScope {
    let mut scope = FileScope {
        file: root.byte_range(),
        ..Default::default()
    };
    let mut enums = HashMap::new();
    let mut globs = Vec::new();
    collect_scope_at(root, source, &mut scope, &mut enums, &mut globs, 0, 0);
    let mut opaque = Vec::new();
    for glob in globs {
        let segments = path_segments(&glob.path);
        let local_enum = match segments.as_slice() {
            [name] => enums.get(name),
            [first, name] if first == "self" => enums.get(name),
            _ => None,
        };
        if let Some(variants) = local_enum {
            // Its variants are now bare names in the glob's block, which may
            // shadow the prelude there.
            scope
                .variant_globs
                .push((glob.reach, variants.iter().cloned().collect()));
        } else if segments.as_slice() == ["super"] && glob.mod_depth == 1 {
            scope.super_globs.push(glob.reach);
        } else {
            opaque.push(glob.reach);
        }
    }
    scope.opaque_globs = opaque;
    scope
}

fn collect_scope_at(
    node: Node,
    source: &str,
    scope: &mut FileScope,
    enums: &mut HashMap<String, Vec<String>>,
    globs: &mut Vec<Glob>,
    mod_depth: u32,
    depth: u32,
) {
    if depth >= MAX_TRAVERSAL_DEPTH {
        return;
    }
    match node.kind() {
        "use_declaration" => {
            if let Some(argument) = node.child_by_field_name("argument") {
                let mut names = Vec::new();
                collect_use_names(argument, source, &mut names);
                let reach = node.parent().map_or(0..source.len(), |block| {
                    block.start_byte()..block.end_byte()
                });
                if is_std_path(text(argument, source)) {
                    for used in names
                        .iter()
                        .filter(|used| PRIMITIVES.contains(&used.name.as_str()))
                    {
                        scope
                            .primitive_shadows
                            .entry(used.name.clone())
                            .or_default()
                            .push(reach.clone());
                    }
                    for used in names {
                        scope
                            .std_imports
                            .entry(used.name)
                            .or_default()
                            .push(reach.clone());
                    }
                } else {
                    let rooted = text(argument, source).starts_with("::");
                    for used in names {
                        scope
                            .import_paths
                            .entry(used.name.clone())
                            .or_default()
                            .push(if rooted { Vec::new() } else { used.path });
                        if used.alias {
                            scope.aliases.insert(used.name.clone());
                        }
                        scope
                            .import_crates
                            .entry(used.name.clone())
                            .or_default()
                            .push(used.root);
                        scope
                            .import_originals
                            .entry(used.name.clone())
                            .or_default()
                            .push(used.original);
                        scope
                            .other_imports
                            .entry(used.name)
                            .or_default()
                            .push(reach.clone());
                    }
                }
                let mut found = Vec::new();
                collect_globs(argument, source, false, &mut found, depth + 1);
                globs.extend(found.into_iter().map(|path| Glob {
                    path,
                    mod_depth,
                    reach: reach.clone(),
                }));
            }
            return;
        }
        "function_item"
        | "function_signature_item"
        | "struct_item"
        | "union_item"
        | "enum_item"
        | "enum_variant"
        | "trait_item"
        | "type_item"
        | "associated_type"
        | "const_item"
        | "static_item"
        | "macro_definition"
        | "mod_item" => {
            // An associated item (`impl`/`trait` member) is only ever
            // reached through its type, never as a bare name.
            let associated = node
                .parent()
                .and_then(|list| list.parent())
                .is_some_and(|owner| matches!(owner.kind(), "impl_item" | "trait_item"));
            if let Some(name) = node.child_by_field_name("name").filter(|_| !associated) {
                let name = text(name, source).to_string();
                let reach = node.parent().map_or(0..source.len(), |parent| {
                    parent.start_byte()..parent.end_byte()
                });
                let body = node
                    .child_by_field_name("body")
                    .filter(|_| node.kind() == "mod_item");
                if let Some(body) = body {
                    scope.modules.push(InlineModule {
                        name: name.clone(),
                        body: body.byte_range(),
                        block: reach.clone(),
                    });
                    scope
                        .inline_modules
                        .entry(name.clone())
                        .or_default()
                        .push(reach.clone());
                }
                if node.kind() != "enum_variant" && PRIMITIVES.contains(&name.as_str()) {
                    scope
                        .primitive_shadows
                        .entry(name.clone())
                        .or_default()
                        .push(reach);
                }
                match node.kind() {
                    "enum_item" => {
                        enums.entry(name.clone()).or_default();
                        scope.declared.insert(name);
                    }
                    // A variant is reached through its enum's path.
                    "enum_variant" => {
                        if let Some(owner) = enum_name(node, source) {
                            enums.entry(owner).or_default().push(name);
                        }
                    }
                    _ => {
                        scope.declared.insert(name);
                    }
                }
            }
        }
        _ => {}
    }
    let inner_depth = mod_depth + u32::from(node.kind() == "mod_item");
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_scope_at(child, source, scope, enums, globs, inner_depth, depth + 1);
    }
}

/// The name of the enum an `enum_variant` belongs to.
fn enum_name(variant: Node, source: &str) -> Option<String> {
    let item = variant.parent()?.parent()?;
    (item.kind() == "enum_item")
        .then(|| item.child_by_field_name("name"))
        .flatten()
        .map(|name| text(name, source).to_string())
}

/// Every `*` import under a `use` argument, with the path before it. One
/// inside a `{…}` list sits under a prefix this doesn't track, so it is
/// recorded with an empty path, which never counts as a local one.
fn collect_globs(node: Node, source: &str, in_list: bool, out: &mut Vec<String>, depth: u32) {
    if depth >= MAX_TRAVERSAL_DEPTH {
        return;
    }
    if node.kind() == "use_wildcard" {
        let path = if in_list {
            String::new()
        } else {
            node.named_child(0)
                .map(|p| text(p, source).to_string())
                .unwrap_or_default()
        };
        out.push(path);
        return;
    }
    let in_list = in_list || node.kind() == "use_list";
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_globs(child, source, in_list, out, depth + 1);
    }
}

/// A trait reference without its generic arguments (`From` in `From<u32>`).
fn trait_base(node: Node) -> Node {
    if node.kind() == "generic_type" {
        node.child_by_field_name("type").unwrap_or(node)
    } else {
        node
    }
}

/// The node naming a trait reference's last segment, if it names one.
fn trait_name_node(node: Node) -> Option<Node> {
    let base = trait_base(node);
    match base.kind() {
        "type_identifier" => Some(base),
        "scoped_type_identifier" => base.child_by_field_name("name"),
        _ => None,
    }
}

/// The segments of a type or path, without generic arguments:
/// `crate::m::Foo<T>` is `[crate, m, Foo]`, `Foo::<T>` is `[Foo]`.
fn path_segments(path: &str) -> Vec<String> {
    let mut depth = 0u32;
    let bare: String = path
        .chars()
        .filter(|&c| {
            match c {
                '<' => depth += 1,
                '>' => depth = depth.saturating_sub(1),
                _ => return depth == 0,
            }
            false
        })
        .collect();
    bare.split("::")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

/// The last segment of a type or path, without generic arguments — how an
/// `impl`'s type is matched against a qualifier.
fn type_base(path: &str) -> String {
    path_segments(path).pop().unwrap_or_default()
}

/// The callee's name *and* the specific node it came from — never the whole
/// `call_expression`, whose start position is shared by every call in a
/// chain (`a.f(x).f(y)`'s outer and inner `call_expression` both start at
/// `a`), which would otherwise make two same-named chained calls collide
/// into one indistinguishable relation row.
fn call_target<'a>(node: Node<'a>, source: &str) -> Option<(String, Node<'a>)> {
    match node.kind() {
        "identifier" => Some((text(node, source).to_string(), node)),
        "field_expression" => node
            .child_by_field_name("field")
            .map(|n| (text(n, source).to_string(), n)),
        "scoped_identifier" => node
            .child_by_field_name("name")
            .map(|n| (text(n, source).to_string(), n)),
        "generic_function" => node
            .child_by_field_name("function")
            .and_then(|n| call_target(n, source)),
        _ => None,
    }
}

/// Names of every `fn` item under `node` that isn't an `impl`/`trait`
/// member — those are methods, reached as `Type::f`/`x.f()`, never by a bare
/// name.
/// Names of the items a bare identifier can use as a value: free functions
/// and unit structs (`struct Broken;`, used as `&Broken`), and in `globals`
/// constants, statics and unit structs with the blocks they reach.
fn collect_value_items(
    node: Node,
    source: &str,
    out: &mut HashSet<String>,
    globals: &mut HashMap<String, Vec<std::ops::Range<usize>>>,
    depth: u32,
) {
    if depth >= MAX_TRAVERSAL_DEPTH {
        return;
    }
    match node.kind() {
        "impl_item" | "trait_item" => return,
        "function_item" => {
            if let Some(name) = node.child_by_field_name("name") {
                out.insert(text(name, source).to_string());
            }
        }
        "struct_item" if node.child_by_field_name("body").is_none() => {
            if let Some(name) = node.child_by_field_name("name") {
                out.insert(text(name, source).to_string());
            }
        }
        _ => {}
    }
    if matches!(node.kind(), "const_item" | "static_item")
        || node.kind() == "struct_item" && node.child_by_field_name("body").is_none()
    {
        if let Some(name) = node.child_by_field_name("name") {
            let block = node.parent().unwrap_or(node);
            globals
                .entry(text(name, source).to_string())
                .or_default()
                .push(block.byte_range());
        }
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_value_items(child, source, out, globals, depth + 1);
    }
}

/// Whether one of the blocks `map` gives `name` contains the offset `at`.
fn reaches(map: &HashMap<String, Vec<std::ops::Range<usize>>>, name: &str, at: usize) -> bool {
    map.get(name)
        .is_some_and(|blocks| blocks.iter().any(|block| block.contains(&at)))
}

/// Whether `name` is written as constants are (`MAX_SIZE`).
fn is_constant_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_uppercase())
        && !name.contains(|c: char| c.is_ascii_lowercase())
}

/// Names brought in by every `use` declaration under `node`.
fn collect_imported_names(node: Node, source: &str, out: &mut HashSet<String>, depth: u32) {
    if depth >= MAX_TRAVERSAL_DEPTH {
        return;
    }
    if node.kind() == "use_declaration" {
        if let Some(argument) = node.child_by_field_name("argument") {
            let mut names = Vec::new();
            collect_use_names(argument, source, &mut names);
            out.extend(names.into_iter().map(|used| used.name));
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_imported_names(child, source, out, depth + 1);
    }
}

/// Every name a pattern binds anywhere in `node` — parameters and
/// `let`/`if let`/`for`/`match` arm patterns (all a `pattern` field) plus
/// closure parameters — without descending into a nested `fn`, which has its
/// own scope. Over-approximates on purpose: an enum variant in a pattern
/// (`Some(x)` binds `x` but also yields `Some`) or a binding in a sibling
/// block only makes the value-use check skip that name.
///
/// `capitals` gets the capitalized names, and where they are, of the patterns
/// that cannot fail (a parameter, a `for`, a `let` without `else`).
fn collect_bound_names(
    node: Node,
    source: &str,
    out: &mut HashSet<String>,
    capitals: &mut Vec<(String, usize)>,
    depth: u32,
) {
    if depth >= MAX_TRAVERSAL_DEPTH {
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "function_item" {
            continue;
        }
        let is_pattern = node
            .child_by_field_name("pattern")
            .is_some_and(|p| p.id() == child.id())
            || node.kind() == "closure_parameters";
        if is_pattern {
            let mut names = HashSet::new();
            collect_identifiers(child, source, &mut names, depth + 1);
            let binds = match node.kind() {
                "let_declaration" => node.child_by_field_name("alternative").is_none(),
                "parameter" | "for_expression" | "closure_parameters" => true,
                _ => false,
            };
            if binds {
                let capital = |n: &&String| n.starts_with(|c: char| c.is_ascii_uppercase());
                let at = child.start_byte();
                capitals.extend(names.iter().filter(capital).map(|n| (n.clone(), at)));
            }
            out.extend(names);
        } else {
            collect_bound_names(child, source, out, capitals, depth + 1);
        }
    }
}

fn collect_identifiers(node: Node, source: &str, out: &mut HashSet<String>, depth: u32) {
    if depth >= MAX_TRAVERSAL_DEPTH {
        return;
    }
    // A struct pattern's shorthand field (`Config { root, .. }`) binds a local
    // named after the field, just like a plain identifier pattern.
    if matches!(node.kind(), "identifier" | "shorthand_field_identifier") {
        out.insert(text(node, source).to_string());
        return;
    }
    // A match arm's guard (`None if text.is_some_and(is_final)`) is an
    // expression the arm evaluates, not part of its pattern: its names are
    // uses, never bindings.
    let guard = (node.kind() == "match_pattern")
        .then(|| node.child_by_field_name("condition"))
        .flatten();
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if guard.is_some_and(|g| g.id() == child.id()) {
            continue;
        }
        collect_identifiers(child, source, out, depth + 1);
    }
}

/// A built-in attribute of the Rust reference not already skipped above. A
/// bare one can't be an imported attribute macro of the same name (that is
/// an ambiguity error, E0659), so it never names a repo item.
fn is_bare_builtin_attribute(name: &str) -> bool {
    matches!(
        name,
        "ignore"
            | "should_panic"
            | "expect"
            | "non_exhaustive"
            | "track_caller"
            | "automatically_derived"
            | "macro_use"
            | "proc_macro"
            | "proc_macro_derive"
            | "proc_macro_attribute"
            | "link_name"
            | "link_section"
            | "link_ordinal"
            | "no_link"
            | "used"
            | "target_feature"
            | "instruction_set"
            | "global_allocator"
            | "panic_handler"
            | "windows_subsystem"
            | "no_std"
            | "no_main"
            | "no_builtins"
            | "no_implicit_prelude"
            | "recursion_limit"
            | "type_length_limit"
            | "crate_name"
            | "crate_type"
            | "feature"
            | "debugger_visualizer"
            | "collapse_debuginfo"
            | "naked"
            | "unsafe"
    )
}

/// `#[test]`, `#[bench]`, `#[tokio::test]`/`#[async_std::test]` (any path
/// ending in `test`), `#[rstest]`, `#[test_case(..)]`: attributes that hand
/// the function to a test/bench harness. `#[cfg(test)]` is not one — it only
/// gates compilation, and a helper under it can still be genuinely unused.
fn is_harness_attribute(attribute_item: Node, source: &str) -> bool {
    attribute_path(attribute_item, source)
        .is_some_and(|(_, last)| matches!(last, "test" | "bench" | "rstest" | "test_case"))
}

/// The declaring syntax of a test, `#[test]` or `#[tokio::test]` (its
/// arguments dropped), when `attribute_item` hands its function to a test
/// harness. A `#[bench]` is a harness attribute but not a test.
fn test_declaration(attribute_item: Node, source: &str) -> Option<String> {
    let (path, last) = attribute_path(attribute_item, source)?;
    matches!(last, "test" | "rstest" | "test_case").then(|| format!("#[{path}]"))
}

/// An attribute's path as written (`tokio::test`) and its last segment
/// (`test`); `None` for anything but a plain or scoped identifier.
fn attribute_path<'s>(attribute_item: Node, source: &'s str) -> Option<(&'s str, &'s str)> {
    let mut cursor = attribute_item.walk();
    let attribute = attribute_item
        .named_children(&mut cursor)
        .find(|c| c.kind() == "attribute")?;
    let mut cursor = attribute.walk();
    let path = attribute.named_children(&mut cursor).next()?;
    let last = match path.kind() {
        "identifier" => text(path, source),
        "scoped_identifier" => path
            .child_by_field_name("name")
            .map(|n| text(n, source))
            .unwrap_or_default(),
        _ => return None,
    };
    Some((text(path, source), last))
}

/// One name a `use` declaration brings in, with what its path proves.
struct UseName {
    name: String,
    loc: Location,
    /// The type the name is declared in (`Enum` in `use m::Enum::Variant`).
    qualifier: Option<String>,
    /// The module segment the path names it through (`m` in `use a::m::f`).
    module: Option<String>,
    /// The crate the path starts at, when it is another crate (`a` in
    /// `use a::m::f`); none for a `crate::`/`self::`/`super::` path.
    root: Option<String>,
    /// Whether `name` is an alias (`use a::T as U`), not the item's own name.
    alias: bool,
    /// The item's own name behind an alias (`T` in `use a::T as U`).
    original: Option<String>,
    /// The segments of the whole path, the item's own name last.
    path: Vec<String>,
    /// The path before a `*`: a module or type the file depends on, whose
    /// own name is not brought in.
    glob: bool,
}

/// Splits the segments leading to a `use` item into the type it lives in
/// (a trailing capitalized segment) and the module that holds it. A bare
/// `crate`/`super`/`self` proves nothing.
fn use_scope(prefix: &[String]) -> (Option<String>, Option<String>) {
    let mut segments = prefix.to_vec();
    let qualifier = match segments.last() {
        Some(last) if last.starts_with(|c: char| c.is_ascii_uppercase()) => segments.pop(),
        _ => None,
    };
    let module = segments
        .pop()
        .filter(|m| !matches!(m.as_str(), "crate" | "super" | "self"));
    (qualifier, module)
}

fn collect_use_names(node: Node, source: &str, out: &mut Vec<UseName>) {
    collect_use_names_at_depth(node, source, &[], out, 0);
    out.retain(|used| !used.glob);
}

fn collect_use_names_at_depth(
    node: Node,
    source: &str,
    prefix: &[String],
    out: &mut Vec<UseName>,
    depth: u32,
) {
    if depth >= MAX_TRAVERSAL_DEPTH {
        return;
    }
    let mut push = |name: String, name_node: Node, prefix: &[String], glob: bool| {
        let (qualifier, module) = use_scope(prefix);
        let root = prefix
            .first()
            .filter(|r| !matches!(r.as_str(), "crate" | "self" | "super"))
            .cloned();
        let mut path = prefix.to_vec();
        path.push(name.clone());
        out.push(UseName {
            name,
            path,
            loc: location(name_node),
            qualifier,
            module,
            root,
            alias: false,
            original: None,
            glob,
        });
    };
    match node.kind() {
        "identifier" | "type_identifier" => {
            push(text(node, source).to_string(), node, prefix, false)
        }
        // `use a::b::{self}` names the module `b`.
        "self" => {
            if let Some((name, parents)) = prefix.split_last() {
                if !matches!(name.as_str(), "crate" | "self" | "super") {
                    push(name.clone(), node, parents, false);
                }
            }
        }
        "use_wildcard" => {
            let mut full = prefix.to_vec();
            if let Some(path) = node.named_child(0) {
                full.extend(path_segments(text(path, source)));
            }
            if let Some((name, parents)) = full.split_last() {
                if !matches!(name.as_str(), "crate" | "self" | "super") {
                    push(name.clone(), node, parents, true);
                }
            }
        }
        "scoped_identifier" => {
            if let Some(name) = node.child_by_field_name("name") {
                let mut full = prefix.to_vec();
                if let Some(path) = node.child_by_field_name("path") {
                    full.extend(path_segments(text(path, source)));
                }
                push(text(name, source).to_string(), name, &full, false);
            }
        }
        "use_as_clause" => {
            // The alias is the local name; the path evidence is the real
            // item's, `original`.
            if let Some(alias) = node.child_by_field_name("alias") {
                // The item's own name and the crate its path starts at: a
                // single-segment path (`use rand as r`) names a crate, not
                // an item.
                let path = node.child_by_field_name("path");
                let written: Vec<String> = path
                    .map(|p| path_segments(text(p, source)))
                    .unwrap_or_default();
                let mut full = prefix.to_vec();
                full.extend(written);
                // `b::{self as m}` renames `b`.
                if full.len() > 1 && full.last().is_some_and(|s| s == "self") {
                    full.pop();
                }
                let (qualifier, module) = full
                    .split_last()
                    .map(|(_, parents)| use_scope(parents))
                    .unwrap_or_default();
                let original = (full.len() >= 2).then(|| full.last().cloned()).flatten();
                let root = full
                    .first()
                    .filter(|r| {
                        full.len() >= 2 && !matches!(r.as_str(), "crate" | "self" | "super")
                    })
                    .cloned();
                out.push(UseName {
                    name: text(alias, source).to_string(),
                    loc: location(alias),
                    qualifier,
                    module,
                    root,
                    alias: true,
                    original,
                    path: full,
                    glob: false,
                });
            } else if let Some(path) = node.child_by_field_name("path") {
                collect_use_names_at_depth(path, source, prefix, out, depth + 1);
            }
        }
        "use_list" => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                collect_use_names_at_depth(child, source, prefix, out, depth + 1);
            }
        }
        "scoped_use_list" => {
            if let Some(list) = node.child_by_field_name("list") {
                let mut full = prefix.to_vec();
                if let Some(path) = node.child_by_field_name("path") {
                    full.extend(path_segments(text(path, source)));
                }
                collect_use_names_at_depth(list, source, &full, out, depth + 1);
            }
        }
        _ => {}
    }
}

/// The text between a literal's quotes: `"..."`, `b"..."`, `r#"..."#`.
fn literal_body(raw: &str) -> Option<&str> {
    let start = raw.find('"')? + 1;
    let end = raw.rfind('"')?;
    raw.get(start..end)
}

/// `body` split at `format!`-style holes (`{}`, `{name:?}`), with each fixed
/// fragment's byte offset in `body`. `{{`/`}}` are escaped braces, not holes.
fn format_fragments(body: &str) -> Vec<(usize, &str)> {
    let mut fragments = Vec::new();
    let mut start = 0;
    let mut in_hole = false;
    let mut chars = body.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        match (in_hole, c) {
            (false, '{') if chars.peek().is_some_and(|&(_, n)| n == '{') => {
                chars.next();
            }
            (false, '}') if chars.peek().is_some_and(|&(_, n)| n == '}') => {
                chars.next();
            }
            (false, '{') => {
                fragments.push((start, body.get(start..i).unwrap_or_default()));
                in_hole = true;
            }
            (true, '}') => {
                start = i + 1;
                in_hole = false;
            }
            _ => {}
        }
    }
    if !in_hole {
        fragments.push((start, body.get(start..).unwrap_or_default()));
    }
    fragments
}

/// A literal fragment's source text with escapes resolved as far as matters
/// for search: quotes and backslashes kept, every other escape (`\n`,
/// `\u{..}`, a line continuation) read as a word break — except in a raw
/// string, which has none. `{{`/`}}` collapse to one brace.
fn unescape(fragment: &str, is_raw: bool) -> String {
    let mut out = String::with_capacity(fragment.len());
    let mut chars = fragment.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if !is_raw => match chars.next() {
                Some(q @ ('"' | '\'' | '\\')) => out.push(q),
                Some('u') => {
                    for n in chars.by_ref() {
                        if n == '}' {
                            break;
                        }
                    }
                    out.push(' ');
                }
                Some('x') => {
                    chars.next();
                    chars.next();
                    out.push(' ');
                }
                _ => out.push(' '),
            },
            '{' | '}' if chars.peek() == Some(&c) => {
                chars.next();
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod error_traversal_regressions {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
    use super::*;

    fn tree(source: &str) -> tree_sitter::Tree {
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_rust::LANGUAGE.into())
            .unwrap();
        parser.parse(source, None).unwrap()
    }

    #[test]
    fn an_error_beyond_the_depth_budget_falls_back_to_the_root() {
        let depth = MAX_TRAVERSAL_DEPTH as usize + 64;
        let source = format!(
            "fn nested() {{ let _ = {}1 +{}; }}",
            "(".repeat(depth),
            ")".repeat(depth)
        );
        let tree = tree(&source);
        let root = tree.root_node();
        assert!(root.has_error(), "fixture must contain a syntax error");
        assert!(
            first_error(root).is_none(),
            "a deep missing expression must not bypass the traversal budget"
        );
        let file = SourceFile {
            relative_path: "nested.rs".into(),
            contents: source,
        };
        assert!(matches!(
            RustParser.parse(&file),
            Err(ParseError::Syntax { line: 1, .. })
        ));
    }

    #[test]
    fn skipping_a_deep_subtree_still_finds_a_later_shallow_error() {
        let depth = MAX_TRAVERSAL_DEPTH as usize + 64;
        let source = format!(
            "fn nested() {{ let _ = {}1{};\nlet _ = ; }}",
            "(".repeat(depth),
            ")".repeat(depth)
        );
        let tree = tree(&source);
        let error = first_error(tree.root_node()).expect("the shallow error remains reachable");
        assert_eq!(error.start_position().row, 1);
    }

    #[test]
    fn deep_valid_input_has_no_error_node() {
        let depth = MAX_TRAVERSAL_DEPTH as usize + 64;
        let source = format!(
            "fn nested() {{ let _ = {}1{}; }}",
            "(".repeat(depth),
            ")".repeat(depth)
        );
        let tree = tree(&source);
        assert!(!tree.root_node().has_error());
        assert!(first_error(tree.root_node()).is_none());
    }
}
