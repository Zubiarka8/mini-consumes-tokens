//! `LanguageParser` implementation for C++, via `tree-sitter-cpp`.
//!
//! The one case this parser is built around: a class/function is routinely
//! **declared** in a `.h`/`.hpp` header and **defined** in a separate `.cpp`
//! file (`ReturnType ClassName::method(...) { ... }`). Each file is parsed in
//! isolation (see [`mct_core::LanguageParser::parse`]), so there is no way to
//! merge them into one database row here — that only happens if both sides
//! emit a [`SymbolRecord`] with the *exact same* `name` and `parent`.
//! `declarator_name_and_parent` below exists specifically to pull `name` and
//! `parent` apart from a `qualified_identifier` (`ClassName::method`) the
//! same way the in-class declaration would produce them, so
//! `find_symbol`/`find_references` correlate the two by name+parent — see
//! `tests/index_integration.rs` for the header/definition-split assertions.

use mct_core::{
    LanguageParser, Location, ParseError, ParsedFile, RelationKind, RelationTarget, SourceFile,
    SymbolDetail, SymbolId, SymbolKind, SymbolRecord, SymbolRelation, MAX_TRAVERSAL_DEPTH,
};
use std::collections::{HashMap, HashSet};

use mct_tree_sitter::{find_child, first_error, location, recover_c_macros, Supertype};
use tree_sitter::{Node, Parser};

mod details;
mod http_routes;
mod literals;
mod locals;
mod receivers;
mod tokens;

pub use tokens::CppTokenSource;

pub struct CppParser;

impl LanguageParser for CppParser {
    fn language_id(&self) -> &'static str {
        "cpp"
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        &["cpp", "cc", "cxx", "hpp", "hh", "h"]
    }

    fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError> {
        let mut parser = Parser::new();
        #[allow(clippy::expect_used)]
        // SAFETY: `tree_sitter_cpp::LANGUAGE` is a statically linked grammar
        // compiled into this binary; `set_language` only fails on an ABI
        // mismatch between the grammar and this `tree-sitter` version, which
        // Cargo.lock pins at build time — it never depends on the content of
        // an indexed repo.
        parser
            .set_language(&tree_sitter_cpp::LANGUAGE.into())
            .expect("tree-sitter-cpp grammar is statically valid");

        let tree = parser
            .parse(&file.contents, None)
            .ok_or_else(|| ParseError::Syntax {
                path: file.relative_path.clone(),
                line: 1,
                message: "tree-sitter produced no parse tree".to_string(),
            })?;
        let tree = recover_c_macros(&mut parser, &file.contents, tree);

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
        walker.opens_std = opens_std(root, &file.contents, 0);
        walker.visit_children(root, Ctx::file(module_id), 0);
        let mut parsed = walker.finish();
        parsed.literals = literals::collect(root, &file.contents);
        mct_core::add_qualified_aliases(&mut parsed, "");
        Ok(parsed)
    }
}

fn module_name_for(relative_path: &str) -> String {
    let file_name = relative_path.rsplit('/').next().unwrap_or(relative_path);
    // Strip whichever of the 6 registered extensions is present, in one
    // pass (a header and its source share this file-root pseudo-symbol
    // naming, though only the real name/parent match on symbols matters
    // for header/definition correlation, not this one).
    for ext in [".cpp", ".cxx", ".hpp", ".cc", ".hh", ".h"] {
        if let Some(stripped) = file_name.strip_suffix(ext) {
            return stripped.to_string();
        }
    }
    file_name.to_string()
}

fn text<'a>(node: Node, source: &'a str) -> &'a str {
    node.utf8_text(source.as_bytes()).unwrap_or_default()
}

/// Where the walk currently is.
#[derive(Clone, Copy)]
struct Ctx<'s> {
    /// Innermost enclosing function/method, or the file's module: calls
    /// and includes attach to it.
    owner: SymbolId,
    /// Innermost enclosing class/struct/union/enum or namespace, used as
    /// `parent` for what is declared directly inside it.
    scope: Option<Scope<'s>>,
    /// Inside a function body: declarations here are locals (not symbols),
    /// only their initializers matter.
    local: bool,
}

#[derive(Clone, Copy)]
struct Scope<'s> {
    name: &'s str,
    /// A class/struct/union (members are methods/fields) rather than a
    /// namespace (members are free functions/variables).
    is_type: bool,
}

impl<'s> Ctx<'s> {
    fn file(module_id: SymbolId) -> Self {
        Ctx {
            owner: module_id,
            scope: None,
            local: false,
        }
    }

    fn parent(&self) -> Option<String> {
        self.scope.map(|s| s.name.to_string())
    }

    fn in_type(&self) -> bool {
        self.scope.is_some_and(|s| s.is_type)
    }

    fn function_kind(&self) -> SymbolKind {
        if self.in_type() {
            SymbolKind::Method
        } else {
            SymbolKind::Function
        }
    }

    fn variable_kind(&self) -> SymbolKind {
        if self.in_type() {
            SymbolKind::Field
        } else {
            SymbolKind::Variable
        }
    }

    fn with_scope(self, name: &'s str, is_type: bool) -> Self {
        Ctx {
            scope: Some(Scope { name, is_type }),
            local: false,
            ..self
        }
    }

    fn in_body_of(self, function: SymbolId) -> Self {
        Ctx {
            owner: function,
            scope: None,
            local: true,
        }
    }
}

struct Walker<'a> {
    source: &'a str,
    symbols: Vec<SymbolRecord>,
    relations: Vec<SymbolRelation>,
    relation_targets: Vec<RelationTarget>,
    details: Vec<SymbolDetail>,
    /// This file's repository-relative path, the base of quoted includes.
    path: &'a str,
    next_id: SymbolId,
    /// Namespace names opened so far in this file (innermost segment), so
    /// an out-of-line `ns::fn()` definition is told apart from a
    /// `Class::method()` one.
    namespaces: HashSet<&'a str>,
    /// The bases of each enclosing class definition, innermost last.
    supertypes: Vec<Vec<Supertype>>,
    /// The base names of each class defined in this file, by its
    /// unqualified name, for an out-of-line constructor's mem-initializers.
    /// `None` when two classes of that name list different bases.
    class_bases: HashMap<&'a str, Option<Vec<String>>>,
    /// Whether this file opens namespace `std` (to specialize a template),
    /// so a `std::` call may reach a declaration of the file's own.
    opens_std: bool,
    /// Types named in a declaration (`Widget w;`, `void f(Point p)`), with
    /// the declaring owner, the written type and where it is written.
    /// `finish` pins one to this file when the file declares that type.
    type_uses: Vec<(SymbolId, String, bool, Location)>,
    /// The type parameters of each enclosing `template<...>`, innermost
    /// last: `T` in `template <typename T>` names no declared type.
    template_params: Vec<Vec<&'a str>>,
    /// Declared types of a function's variables, by the function node, for
    /// the receivers of its calls (see `receivers`).
    receiver_types: HashMap<usize, receivers::Types>,
    /// HTTP endpoints this file uses, and routes waiting for their handler
    /// (see `http_routes`).
    join_points: Vec<mct_core::JoinPoint>,
    routes: Vec<http_routes::Route>,
    crow: bool,
    httplib: bool,
}

impl<'a> Walker<'a> {
    fn new(source: &'a str, path: &'a str) -> Self {
        Self {
            source,
            path,
            symbols: Vec::new(),
            relations: Vec::new(),
            relation_targets: Vec::new(),
            details: Vec::new(),
            next_id: 0,
            namespaces: HashSet::new(),
            supertypes: Vec::new(),
            class_bases: HashMap::new(),
            opens_std: false,
            type_uses: Vec::new(),
            template_params: Vec::new(),
            receiver_types: HashMap::new(),
            join_points: Vec::new(),
            routes: Vec::new(),
            httplib: http_routes::mentions_httplib(source),
            crow: http_routes::mentions_crow(source),
        }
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
    ) {
        mct_tree_sitter::push_relation(&mut self.relations, from, kind, to_name, loc);
    }

    fn visit_children(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let mut cursor = node.walk();
        let children: Vec<Node<'a>> = node.children(&mut cursor).collect();
        for child in children {
            self.visit(child, ctx, depth + 1);
        }
    }

    fn visit(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            return;
        }
        match node.kind() {
            "namespace_definition" => {
                let body = node.child_by_field_name("body");
                // An anonymous namespace only gives its contents internal
                // linkage; they stay file-level, with no named scope.
                let Some(name_node) = node.child_by_field_name("name") else {
                    if let Some(body) = body {
                        self.visit_children(body, ctx, depth + 1);
                    }
                    return;
                };
                let name = text(name_node, self.source);
                self.namespaces
                    .insert(name.rsplit("::").next().unwrap_or(name));
                self.push_symbol(
                    name.to_string(),
                    SymbolKind::Module,
                    location(node),
                    ctx.parent(),
                );
                if let Some(body) = body {
                    self.visit_children(body, ctx.with_scope(name, false), depth + 1);
                }
            }
            "class_specifier" | "struct_specifier" | "union_specifier" => {
                self.visit_class(node, ctx, depth);
            }
            "enum_specifier" => {
                // Only a definition (with a body) declares the enum; `enum
                // Color c;` merely uses it.
                let (Some(name_node), Some(body)) = (
                    node.child_by_field_name("name"),
                    node.child_by_field_name("body"),
                ) else {
                    return;
                };
                let (name, parent) = split_qualified(name_node, self.source, ctx.parent());
                let id = self.push_symbol(name.clone(), SymbolKind::Enum, location(node), parent);
                self.details
                    .push(details::type_detail(node, id, self.source));
                let mut cursor = body.walk();
                let enumerators: Vec<Node> = body.named_children(&mut cursor).collect();
                for enumerator in enumerators {
                    if enumerator.kind() != "enumerator" {
                        continue;
                    }
                    if let Some(n) = enumerator.child_by_field_name("name") {
                        self.push_symbol(
                            text(n, self.source).to_string(),
                            SymbolKind::Constant,
                            location(enumerator),
                            Some(name.clone()),
                        );
                    }
                    if let Some(value) = enumerator.child_by_field_name("value") {
                        self.visit(value, ctx, depth + 1);
                    }
                }
            }
            // `using Name = Type;`
            "alias_declaration" => {
                if !ctx.local {
                    if let Some(name_node) = node.child_by_field_name("name") {
                        let id = self.push_symbol(
                            text(name_node, self.source).to_string(),
                            SymbolKind::TypeAlias,
                            location(node),
                            ctx.parent(),
                        );
                        self.details
                            .push(details::alias_detail(node, id, self.source));
                        if let Some(target) = node.child_by_field_name("type") {
                            self.push_descriptor_type_use(id, target);
                        }
                    }
                } else if let Some(target) = node.child_by_field_name("type") {
                    self.push_descriptor_type_use(ctx.owner, target);
                }
            }
            // `typedef Type Name, *NamePtr;`
            "type_definition" => {
                if let Some(ty) = node.child_by_field_name("type") {
                    self.visit(ty, ctx, depth + 1);
                }
                if ctx.local {
                    return;
                }
                let mut cursor = node.walk();
                let declarators: Vec<Node> = node
                    .children_by_field_name("declarator", &mut cursor)
                    .collect();
                for declarator in declarators {
                    if let Some(name_node) = type_declarator_identifier(declarator) {
                        let id = self.push_symbol(
                            text(name_node, self.source).to_string(),
                            SymbolKind::TypeAlias,
                            location(node),
                            ctx.parent(),
                        );
                        self.details
                            .push(details::alias_detail(node, id, self.source));
                    }
                }
            }
            // A function/method *definition* (has a body). The declarator
            // may be wrapped (`int* Foo::bar()` → pointer_declarator around
            // the function_declarator) and its own name may be a bare
            // identifier (free function / in-class definition) or a
            // `qualified_identifier` (`ClassName::method`, the out-of-line
            // definition half of the header/source split).
            "function_definition" => {
                let Some(func_declarator) = node
                    .child_by_field_name("declarator")
                    .and_then(find_function_declarator)
                else {
                    self.visit_children(node, ctx, depth + 1);
                    return;
                };
                let (name, parent, kind) =
                    self.function_identity(func_declarator.child_by_field_name("declarator"), ctx);
                let constructor_of = parent
                    .as_deref()
                    .is_some_and(|p| p.rsplit("::").next() == Some(name.as_str()))
                    .then(|| name.clone());
                let id = self.push_symbol(name, kind, location(node), parent);
                self.details.push(details::function_detail(
                    node,
                    func_declarator,
                    id,
                    self.source,
                ));
                self.push_overrides(id, func_declarator, ctx);
                self.push_type_use(ctx.owner, node);
                self.push_parameter_type_uses(id, func_declarator);
                self.push_parameters(func_declarator.child_by_field_name("parameters"), id);
                if let Some(body) = node.child_by_field_name("body") {
                    self.push_locals(body, id);
                }
                let inner = ctx.in_body_of(id);
                if let Some(params) = func_declarator.child_by_field_name("parameters") {
                    self.visit_children(params, inner, depth + 1);
                }
                // Constructor initializer lists (`: base_(make())`) and the
                // body both run inside the function.
                let mut cursor = node.walk();
                let rest: Vec<Node<'a>> = node
                    .children(&mut cursor)
                    .filter(|c| {
                        matches!(
                            c.kind(),
                            "field_initializer_list" | "compound_statement" | "try_statement"
                        )
                    })
                    .collect();
                for child in rest {
                    if child.kind() == "field_initializer_list" {
                        if let Some(class) = &constructor_of {
                            self.push_constructor_initializer_calls(id, child, class, ctx);
                        }
                    }
                    self.visit_children(child, inner, depth + 1);
                }
            }
            // Prototype-only forms: a class member declared but not defined
            // (`field_declaration`, inside a `class`/`struct` body) or a
            // free function/variable declared at namespace scope
            // (`declaration`). Both can hold more than one comma-separated
            // declarator (`int a, b;`). Inside a function body they are
            // locals — `std::lock_guard lock(m);` even parses like a
            // function prototype — so only their initializers are walked.
            "field_declaration" | "declaration" => {
                self.push_type_use(ctx.owner, node);
                let mut cursor = node.walk();
                let declarators: Vec<Node<'a>> = node
                    .children_by_field_name("declarator", &mut cursor)
                    .collect();
                let mut lambdas = Vec::new();
                if node.kind() == "declaration" && !ctx.in_type() {
                    for declarator in &declarators {
                        if let Some((name_node, lambda)) = named_lambda(*declarator) {
                            self.push_named_lambda(
                                node,
                                *declarator,
                                name_node,
                                lambda,
                                ctx,
                                depth,
                            );
                            lambdas.push(declarator.id());
                        }
                    }
                }
                if !ctx.local {
                    for declarator in &declarators {
                        if lambdas.contains(&declarator.id()) {
                            continue;
                        }
                        if let Some(value) = declarator.child_by_field_name("value") {
                            // `int (*handler)(int) = on_event;` stores the
                            // function: a use of it.
                            self.reference_function_value(value, ctx.owner);
                        }
                        let func_declarator = find_function_declarator(*declarator)
                            .filter(|f| !declares_function_pointer(*f));
                        if let Some(func_declarator) = func_declarator {
                            let (name, parent, kind) = self.function_identity(
                                func_declarator.child_by_field_name("declarator"),
                                ctx,
                            );
                            let id = self.push_symbol(name, kind, location(node), parent);
                            self.details.push(details::function_detail(
                                node,
                                func_declarator,
                                id,
                                self.source,
                            ));
                            self.push_overrides(id, func_declarator, ctx);
                            self.push_parameter_type_uses(id, func_declarator);
                        } else if let Some(name_node) = plain_declarator_identifier(*declarator)
                            .or_else(|| function_pointer_identifier(*declarator))
                        {
                            let kind = if !ctx.in_type()
                                && declares_constant(node, *declarator, self.source)
                            {
                                SymbolKind::Constant
                            } else {
                                ctx.variable_kind()
                            };
                            let id = self.push_symbol(
                                text(name_node, self.source).to_string(),
                                kind,
                                location(*declarator),
                                ctx.parent(),
                            );
                            self.details.push(details::variable_detail(
                                node,
                                *declarator,
                                id,
                                self.source,
                            ));
                        }
                    }
                }
                // Initializers (`= make()`, `x(make())`, `{a, b}`), default
                // member initializers and an inline type definition
                // (`struct { ... } x;`) can all contain calls or symbols. A
                // named lambda's body was walked as its own.
                let mut cursor = node.walk();
                let rest: Vec<Node<'a>> = node
                    .children(&mut cursor)
                    .filter(|c| !lambdas.contains(&c.id()))
                    .collect();
                for child in rest {
                    self.visit(child, ctx, depth + 1);
                }
            }
            // A macro: object-like is a `constant`, function-like a
            // `function` (as Rust's `macro_rules!`). The preprocessor knows
            // no namespace or class, so it has no parent. An include guard
            // only stops a second inclusion and is no symbol.
            "preproc_def" | "preproc_function_def" if !is_include_guard(node, self.source) => {
                if let Some(name) = node.child_by_field_name("name") {
                    let kind = if node.kind() == "preproc_function_def" {
                        SymbolKind::Function
                    } else {
                        SymbolKind::Constant
                    };
                    self.push_symbol(
                        text(name, self.source).to_string(),
                        kind,
                        directive_location(node),
                        None,
                    );
                }
            }
            "preproc_include" => {
                if let Some(path_node) = node.child_by_field_name("path") {
                    let raw = text(path_node, self.source);
                    // Quoted (`"Invoice.h"`) is a local, in-repo header;
                    // angle-bracketed (`<vector>`) is a system/external one
                    // — recorded the same way (Imports is the only fitting
                    // `RelationKind`), but its name will simply never match
                    // a file in this repo's index, so it naturally never
                    // resolves to a local symbol (see `mct-index`'s
                    // by-name relation resolution) instead of needing a
                    // separate "external dependency" concept here.
                    let name = if let Some(stripped) =
                        raw.strip_prefix('"').and_then(|s| s.strip_suffix('"'))
                    {
                        self.push_include_target(ctx.owner, stripped, location(node));
                        stripped.to_string()
                    } else {
                        raw.trim_start_matches('<')
                            .trim_end_matches('>')
                            .to_string()
                    };
                    self.push_relation(ctx.owner, RelationKind::Imports, name, location(node));
                }
            }
            "call_expression" => {
                if let Some(function) = node.child_by_field_name("function") {
                    if self.httplib {
                        self.join_points.extend(http_routes::use_of(
                            node,
                            function,
                            ctx.owner,
                            self.source,
                        ));
                        self.routes
                            .extend(http_routes::route_of(node, function, self.source));
                    }
                    if self.crow {
                        self.routes
                            .extend(http_routes::crow_route_of(node, function, self.source));
                    }
                    if let Some(name_node) = callee_identifier(function) {
                        // location(name_node), not location(node): a chained
                        // call (`a.f(x).f(y)`) has its outer and inner
                        // call_expression both start at `a`, which would make
                        // two same-named chained calls collide into one
                        // indistinguishable row.
                        let relation = self.relations.len();
                        self.push_call(ctx.owner, name_node, function);
                        self.push_receiver_target(relation, node, function);
                    }
                    self.visit(function, ctx, depth + 1);
                }
                if let Some(arguments) = node.child_by_field_name("arguments") {
                    self.reference_function_arguments(arguments, ctx.owner);
                    self.visit_children(arguments, ctx, depth + 1);
                }
            }
            // `new T(...)` runs a constructor of `T` exactly as `T(...)` does
            // ([expr.new]), so it is the same `calls T`. A built-in type
            // (`new int[4]`) names no constructor.
            "template_declaration" => {
                let names = node
                    .child_by_field_name("parameters")
                    .map(|list| template_parameter_names(list, self.source))
                    .unwrap_or_default();
                self.template_params.push(names);
                self.visit_children(node, ctx, depth + 1);
                self.template_params.pop();
            }
            // `(Marker*)p`
            "cast_expression" => {
                if let Some(target) = node.child_by_field_name("type") {
                    self.push_descriptor_type_use(ctx.owner, target);
                }
                self.visit_children(node, ctx, depth + 1);
            }
            // `static_cast<Marker*>(p)` and the other three named casts.
            "template_function" => {
                let named_cast = node.child_by_field_name("name").is_some_and(|n| {
                    matches!(
                        text(n, self.source),
                        "static_cast" | "dynamic_cast" | "reinterpret_cast" | "const_cast"
                    )
                });
                if let Some(arguments) =
                    node.child_by_field_name("arguments").filter(|_| named_cast)
                {
                    let mut cursor = arguments.walk();
                    let targets: Vec<Node<'a>> = arguments.named_children(&mut cursor).collect();
                    for target in targets {
                        self.push_descriptor_type_use(ctx.owner, target);
                    }
                }
                self.visit_children(node, ctx, depth + 1);
            }
            "new_expression" => {
                if let Some(written) = node.child_by_field_name("type") {
                    if let Some(name_node) = constructed_type_name(written) {
                        self.push_call(ctx.owner, name_node, written);
                    }
                }
                self.visit_children(node, ctx, depth + 1);
            }
            _ => self.visit_children(node, ctx, depth + 1),
        }
    }

    /// Each argument of a call that is a bare name of a function of this
    /// file is a `References` relation from `owner`: the function is passed
    /// as a callback (`std::transform(a, b, out, dbl)`). A parameter of an
    /// enclosing function with that name shadows it; a variable or an
    /// unknown name is no function and records nothing.
    fn reference_function_arguments(&mut self, arguments: Node<'a>, owner: SymbolId) {
        let mut cursor = arguments.walk();
        let values: Vec<Node<'a>> = arguments.named_children(&mut cursor).collect();
        for value in values {
            self.reference_function_value(value, owner);
        }
    }

    /// A `References` relation from `owner` when `value` is the bare name of
    /// a function this file declares (a callback argument, a function
    /// pointer's initializer), unless a parameter of an enclosing function
    /// shadows it.
    fn reference_function_value(&mut self, value: Node<'a>, owner: SymbolId) {
        if value.kind() != "identifier" {
            return;
        }
        let name = text(value, self.source);
        let is_function = self
            .symbols
            .iter()
            .any(|s| s.name == name && s.kind == SymbolKind::Function);
        if is_function && !is_enclosing_parameter(value, name, self.source) {
            self.push_relation(
                owner,
                RelationKind::References,
                name.to_string(),
                location(value),
            );
        }
    }

    /// A `calls` relation from `owner` to `name_node`, the callee or the
    /// constructed type as `written` in the source. D9: only the standard
    /// library declares in `std`, so a `std::`-qualified name is external.
    fn push_call(&mut self, owner: SymbolId, name_node: Node<'a>, written: Node<'a>) {
        let relation = self.relations.len();
        self.push_relation(
            owner,
            RelationKind::Calls,
            text(name_node, self.source).to_string(),
            location(name_node),
        );
        if self.relations.len() > relation
            && !self.opens_std
            && is_std_qualified(written, self.source)
        {
            self.relation_targets.push(RelationTarget {
                relation,
                external: true,
                ..Default::default()
            });
        }
    }

    /// `x.m()` / `p->m()` on a variable the enclosing function declares with
    /// one class: the call is that class's (a `std::` type's is external).
    /// A receiver that is not a plain variable, an undeclared name, `auto`,
    /// a template parameter or a name declared with two types adds nothing.
    fn push_receiver_target(&mut self, relation: usize, call: Node<'a>, function: Node<'a>) {
        if self.relations.len() == relation
            || self
                .relation_targets
                .last()
                .is_some_and(|t| t.relation == relation)
            || function.kind() != "field_expression"
        {
            return;
        }
        let Some(receiver) = function
            .child_by_field_name("argument")
            .filter(|a| a.kind() == "identifier")
        else {
            return;
        };
        let mut scope = call.parent();
        while let Some(node) = scope {
            if node.kind() == "function_definition" {
                break;
            }
            scope = node.parent();
        }
        let Some(function_node) = scope else { return };
        let source = self.source;
        let declared = self
            .receiver_types
            .entry(function_node.id())
            .or_insert_with(|| receivers::declared_types(function_node, source))
            .get(text(receiver, source))
            .cloned();
        match declared {
            Some(receivers::Declared::Std) => self.relation_targets.push(RelationTarget {
                relation,
                external: true,
                ..Default::default()
            }),
            Some(receivers::Declared::Class(class))
                if !self.template_params.iter().flatten().any(|p| *p == class) =>
            {
                self.relation_targets.push(RelationTarget {
                    relation,
                    qualifier: Some(class),
                    kind: Some(SymbolKind::Method),
                    ..Default::default()
                });
            }
            _ => {}
        }
    }

    /// A mem-initializer of constructor `id` of `class` that names a base
    /// of the class runs that base's constructor ([class.base.init]), and
    /// one that names the class delegates to another of its constructors:
    /// either is `calls`, as `Base(1)` would be, restricted to a
    /// constructor declared in that class. Any other name is a
    /// member. The bases are the enclosing class's for an in-class
    /// constructor, or those of the class defined earlier in this file for
    /// an out-of-line one; without that definition nothing tells a base
    /// from a member, so the initializers give no call.
    fn push_constructor_initializer_calls(
        &mut self,
        id: SymbolId,
        list: Node<'a>,
        class: &str,
        ctx: Ctx<'a>,
    ) {
        let bases: Vec<String> = if ctx.in_type() {
            self.supertypes
                .last()
                .map(|s| s.iter().map(|b| b.name.clone()).collect())
                .unwrap_or_default()
        } else {
            match self.class_bases.get(class) {
                Some(Some(bases)) => bases.clone(),
                _ => return,
            }
        };
        let mut cursor = list.walk();
        let initializers: Vec<Node<'a>> = list
            .named_children(&mut cursor)
            .filter(|c| c.kind() == "field_initializer")
            .collect();
        for initializer in initializers {
            let Some(written) = initializer.named_child(0) else {
                continue;
            };
            let tail = qualified_tail(written);
            let name_node = if tail.kind() == "template_method" {
                tail.child_by_field_name("name").unwrap_or(tail)
            } else {
                tail
            };
            if name_node.kind() != "field_identifier" {
                continue;
            }
            let name = text(name_node, self.source);
            if name == class || bases.iter().any(|b| b == name) {
                let relation = self.relations.len();
                self.push_call(id, name_node, written);
                // Unless it is external, the target is a constructor,
                // declared in that class.
                if self.relations.len() > relation
                    && self
                        .relation_targets
                        .last()
                        .is_none_or(|t| t.relation != relation)
                {
                    self.relation_targets.push(RelationTarget {
                        relation,
                        qualifier: Some(name.to_string()),
                        kind: Some(SymbolKind::Method),
                        ..Default::default()
                    });
                }
            }
        }
    }

    fn visit_class(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let body = node.child_by_field_name("body");
        let name_node = node.child_by_field_name("name");
        // A forward declaration (`class Writer;`), an elaborated type use
        // (`struct Foo* p`) or a `friend class X;` declares nothing new.
        let Some(body) = body else {
            return;
        };
        let kind = match node.kind() {
            "class_specifier" => SymbolKind::Class,
            _ => SymbolKind::Struct,
        };
        // An out-of-line nested class definition (`class Outer::Inner {`)
        // belongs to `Outer`, like the in-class declaration would.
        let (name, parent) = match name_node {
            Some(n) => split_qualified(n, self.source, ctx.parent()),
            None => (String::new(), ctx.parent()),
        };
        let id = self.push_symbol(name, kind, location(node), parent);
        self.details
            .push(details::type_detail(node, id, self.source));

        // `base_class_clause` is a direct child, not a named field —
        // every C++ base (`public`/`private`/`protected`) is genuine
        // inheritance (unlike C#, there's no syntactic "implements"
        // to split out: interfaces are just abstract base classes),
        // so every entry becomes Extends regardless of access.
        let mut supertypes = Vec::new();
        if let Some(bases) = find_child(node, "base_class_clause") {
            let mut cursor = bases.walk();
            let bases: Vec<Node> = bases.children(&mut cursor).collect();
            for base in bases {
                if matches!(
                    base.kind(),
                    "type_identifier" | "qualified_identifier" | "template_type"
                ) {
                    let name_node = if base.kind() == "qualified_identifier" {
                        qualified_tail(base)
                    } else {
                        base
                    };
                    // `Base<T>` and `ns::Base<T>` declare their members
                    // under `Base`.
                    let class_name = if name_node.kind() == "template_type" {
                        name_node.child_by_field_name("name").unwrap_or(name_node)
                    } else {
                        name_node
                    };
                    supertypes.push(Supertype {
                        name: text(class_name, self.source).to_string(),
                        external: false,
                    });
                    self.push_relation(
                        id,
                        RelationKind::Extends,
                        text(name_node, self.source).to_string(),
                        location(base),
                    );
                }
            }
        }
        // Members hang off the class's own unqualified name.
        let scope_name = name_node.map_or("", |n| last_segment_text(n, self.source));
        let base_names: Vec<String> = supertypes.iter().map(|s| s.name.clone()).collect();
        self.class_bases
            .entry(scope_name)
            .and_modify(|known| {
                if known.as_ref() != Some(&base_names) {
                    *known = None;
                }
            })
            .or_insert_with(|| Some(base_names));
        self.supertypes.push(supertypes);
        self.visit_children(body, ctx.with_scope(scope_name, true), depth + 1);
        self.supertypes.pop();
    }

    /// D8: a member function declared `override` in a class body gets one
    /// `Overrides` relation per base of that class. C++ has no root class,
    /// and `override` can't be written on an out-of-line definition.
    fn push_overrides(&mut self, id: SymbolId, func_declarator: Node, ctx: Ctx) {
        if !ctx.in_type() || !has_override_specifier(func_declarator, self.source) {
            return;
        }
        // A destructor overrides the base's, whose name differs (`~Base`).
        let Some(name_node) = func_declarator
            .child_by_field_name("declarator")
            .filter(|n| n.kind() != "destructor_name")
        else {
            return;
        };
        let supertypes = self.supertypes.last().cloned().unwrap_or_default();
        mct_tree_sitter::push_overrides(
            &mut self.relations,
            &mut self.relation_targets,
            id,
            text(name_node, self.source),
            location(name_node),
            &supertypes,
            &[],
        );
    }

    /// Name, parent and kind of a function from its declarator's name
    /// node. An unqualified name takes the enclosing scope; a qualified
    /// one (`Class::method`, `ns::Class::method`, `Tmpl<T>::method`,
    /// `ns::free_fn`) takes its innermost scope segment, template
    /// arguments dropped, so it matches the in-class/in-namespace
    /// declaration. It is a method unless that segment is a namespace
    /// opened earlier in this file.
    fn function_identity(
        &self,
        name_node: Option<Node>,
        ctx: Ctx,
    ) -> (String, Option<String>, SymbolKind) {
        let Some(node) = name_node else {
            return (String::new(), ctx.parent(), ctx.function_kind());
        };
        if node.kind() != "qualified_identifier" {
            return (
                text(node, self.source).to_string(),
                ctx.parent(),
                ctx.function_kind(),
            );
        }
        let (name, parent) = split_qualified(node, self.source, ctx.parent());
        let kind = match parent.as_deref() {
            Some(p) if self.namespaces.contains(p) => SymbolKind::Function,
            _ => SymbolKind::Method,
        };
        (name, parent, kind)
    }

    /// `auto f = [](int x) { … };`: the `Function` `f`, of the enclosing
    /// namespace, or owned by the enclosing function in a body, whose body
    /// holds the lambda's calls.
    fn push_named_lambda(
        &mut self,
        declaration: Node<'a>,
        declarator: Node<'a>,
        name_node: Node<'a>,
        lambda: Node<'a>,
        ctx: Ctx<'a>,
        depth: u32,
    ) {
        let parent = if ctx.local {
            self.symbols
                .iter()
                .find(|s| s.id == ctx.owner)
                .map(|s| s.name.clone())
        } else {
            ctx.parent()
        };
        let id = self.push_symbol(
            text(name_node, self.source).to_string(),
            SymbolKind::Function,
            location(declarator),
            parent,
        );
        self.details.push(details::lambda_detail(
            declaration,
            declarator,
            lambda,
            id,
            self.source,
        ));
        self.push_parameters(lambda.child_by_field_name("declarator"), id);
        if let Some(body) = lambda.child_by_field_name("body") {
            self.push_locals(body, id);
        }
        self.visit_children(lambda, ctx.in_body_of(id), depth + 1);
    }

    /// The parameters `list` writes as variables of the function `function`.
    fn push_parameters(&mut self, list: Option<Node>, function: SymbolId) {
        let list: Vec<Node> = list.into_iter().collect();
        mct_tree_sitter::push_parameters(
            &mut self.symbols,
            &mut self.next_id,
            &self.details,
            &list,
            self.source,
            function,
        );
    }

    /// The locals of `body` as variables of the function `function`.
    fn push_locals(&mut self, body: Node, function: SymbolId) {
        mct_tree_sitter::push_locals(
            &mut self.symbols,
            &mut self.next_id,
            body,
            self.source,
            &locals::GRAMMAR,
            function,
            &Default::default(),
        );
    }

    /// The class, struct, enum or alias a declaration's type names
    /// (`Widget` in `Widget w;`, `shop::Cart` in `shop::Cart* c`), as a
    /// `References` relation from `owner`. A built-in type (`int`), `auto`
    /// and an inline `struct { ... }` name none.
    fn push_type_use(&mut self, owner: SymbolId, declaration: Node<'a>) {
        if let Some(written) = declaration.child_by_field_name("type") {
            self.push_written_type(owner, written);
        }
    }

    /// The type a `type_descriptor` (a cast's or an alias's target) names.
    fn push_descriptor_type_use(&mut self, owner: SymbolId, descriptor: Node<'a>) {
        if descriptor.kind() == "type_descriptor" {
            self.push_type_use(owner, descriptor);
        }
    }

    /// A written type and, through a worklist, the types in its template
    /// arguments (`Box<Tag>`, `std::vector<std::pair<Row, int>>`).
    fn push_written_type(&mut self, owner: SymbolId, written: Node<'a>) {
        let mut pending = vec![written];
        while let Some(written) = pending.pop() {
            let tail = qualified_tail(written);
            if tail.kind() == "template_type" {
                if let Some(arguments) = tail.child_by_field_name("arguments") {
                    let mut cursor = arguments.walk();
                    pending.extend(
                        arguments
                            .named_children(&mut cursor)
                            .filter(|a| a.kind() == "type_descriptor")
                            .filter_map(|a| a.child_by_field_name("type")),
                    );
                }
            }
            let Some(name_node) = constructed_type_name(written) else {
                continue;
            };
            let name = text(name_node, self.source);
            if self.template_params.iter().flatten().any(|p| *p == name) {
                continue;
            }
            let std = !self.opens_std && is_std_qualified(written, self.source);
            self.type_uses
                .push((owner, name.to_string(), std, location(name_node)));
        }
    }

    /// The types the parameters of function `owner` name. Only a real
    /// function's declarator counts: in a body, `std::lock_guard g(m);`
    /// parses as a prototype whose "parameter" `m` is a value.
    fn push_parameter_type_uses(&mut self, owner: SymbolId, func_declarator: Node<'a>) {
        let Some(params) = func_declarator.child_by_field_name("parameters") else {
            return;
        };
        let mut cursor = params.walk();
        let params: Vec<Node<'a>> = params
            .named_children(&mut cursor)
            .filter(|p| {
                matches!(
                    p.kind(),
                    "parameter_declaration" | "optional_parameter_declaration"
                )
            })
            .collect();
        for param in params {
            self.push_type_use(owner, param);
        }
    }

    fn finish(mut self) -> ParsedFile {
        self.join_points.extend(http_routes::resolve(
            std::mem::take(&mut self.routes),
            &self.symbols,
        ));
        // A type this file declares once is the one a declaration here
        // names: the target is pinned to this file and to that kind, never
        // a constructor or function of the same name. A `std::` type is the
        // standard library's. Any other type gives no relation: no target
        // field limits a by-name match to types, so `fs::path` would
        // resolve to a method `path` of another file.
        for (owner, name, std, loc) in std::mem::take(&mut self.type_uses) {
            let mut declared = self.symbols.iter().filter(|s| {
                s.name == name
                    && matches!(
                        s.kind,
                        SymbolKind::Class
                            | SymbolKind::Struct
                            | SymbolKind::Enum
                            | SymbolKind::TypeAlias
                    )
            });
            let pinned = match (declared.next(), declared.next()) {
                (Some(declared), None) => Some(declared.kind),
                _ => None,
            };
            if !std && pinned.is_none() {
                continue;
            }
            let relation = self.relations.len();
            self.push_relation(owner, RelationKind::References, name, loc);
            if self.relations.len() == relation {
                continue;
            }
            if std {
                self.relation_targets.push(RelationTarget {
                    relation,
                    external: true,
                    ..Default::default()
                });
            } else if let Some(kind) = pinned {
                self.relation_targets.push(RelationTarget {
                    relation,
                    path: Some(self.path.to_string()),
                    kind: Some(kind),
                    ..Default::default()
                });
            }
        }
        ParsedFile {
            symbols: self.symbols,
            relations: self.relations,
            relation_targets: self.relation_targets,
            symbol_details: self.details,
            join_points: self.join_points,
            ..Default::default()
        }
    }

    /// `#include "dir/x.h"` depends on the file `x.h` next to the including
    /// file (the compiler tries that directory first): an `Imports` relation
    /// to that file's `Module` symbol, pinned to its exact path so the
    /// header is never confused with its same-named source file. A quoted
    /// include found only through an include path (`-I`) resolves to no
    /// file here and stays unresolved; an `<angle>` include proves nothing.
    /// MSVC also reads `\` as a separator (`#include "util\math.h"`).
    fn push_include_target(&mut self, owner: SymbolId, spec: &str, loc: Location) {
        let spec = spec.replace('\\', "/");
        let Some(resolved) = mct_core::resolve_reference_path(self.path, &format!("./{spec}"))
        else {
            return;
        };
        let file = resolved.rsplit('/').next().unwrap_or(&resolved);
        let name = module_name_for(file);
        if name.is_empty() {
            return;
        }
        // Tried under include directories only as written: a spec climbing
        // with `..` or absolute is left to the file-relative path alone.
        let include_spec = (!spec.starts_with('/')
            && spec
                .split('/')
                .all(|seg| !seg.is_empty() && seg != "." && seg != ".."))
        .then(|| spec.clone());
        let relation = self.relations.len();
        self.push_relation(owner, RelationKind::Imports, name, loc);
        self.relation_targets.push(RelationTarget {
            relation,
            path: Some(resolved),
            kind: Some(SymbolKind::Module),
            include_spec,
            ..Default::default()
        });
    }
}

/// A preprocessor directive's span. Its node runs through the line break
/// that ends it, so it ends at column 0 of the next line; the directive
/// still ends on its own last line.
fn directive_location(node: Node) -> Location {
    let mut loc = location(node);
    let end = node.end_position();
    if end.column == 0 && end.row > node.start_position().row {
        loc.end_line = Some(end.row as u32);
    }
    loc
}

/// Descends through declarator wrappers (`int* foo()` → `pointer_declarator`
/// around the real `function_declarator`) to find the actual function
/// signature node, or `None` if this declarator is a plain variable/field
/// (no function signature to unwrap).
pub(crate) fn find_function_declarator(node: Node) -> Option<Node> {
    match node.kind() {
        "function_declarator" => Some(node),
        "pointer_declarator"
        | "array_declarator"
        | "parenthesized_declarator"
        | "init_declarator" => node
            .child_by_field_name("declarator")
            .and_then(find_function_declarator),
        "reference_declarator" => node.named_child(0).and_then(find_function_declarator),
        _ => None,
    }
}

/// Same unwrapping as `find_function_declarator`, but for the non-function
/// (field/variable) case — returns the identifier actually being declared.
/// The name and lambda of `f = [](…) { … }` (or `f{[] { … }}`), when the
/// declarator is a plain name initialized with exactly a lambda.
pub(crate) fn named_lambda(declarator: Node) -> Option<(Node, Node)> {
    if declarator.kind() != "init_declarator" {
        return None;
    }
    let name = declarator
        .child_by_field_name("declarator")
        .filter(|d| d.kind() == "identifier")?;
    let value = declarator.child_by_field_name("value")?;
    let lambda = if value.kind() == "initializer_list" && value.named_child_count() == 1 {
        value.named_child(0)?
    } else {
        value
    };
    (lambda.kind() == "lambda_expression").then_some((name, lambda))
}

/// Whether `function_declarator` declares a pointer to a function
/// (`int (*handler)(int)`), a variable, rather than a function: its name is
/// parenthesized.
pub(crate) fn declares_function_pointer(function_declarator: Node) -> bool {
    function_declarator
        .child_by_field_name("declarator")
        .is_some_and(|d| d.kind() == "parenthesized_declarator")
}

/// The variable a function-pointer declarator names: `handler` in
/// `int (*handler)(int) = f`.
fn function_pointer_identifier(declarator: Node) -> Option<Node> {
    let function =
        find_function_declarator(declarator).filter(|f| declares_function_pointer(*f))?;
    let inner = function.child_by_field_name("declarator")?.named_child(0)?;
    plain_declarator_identifier(inner)
}

fn plain_declarator_identifier(node: Node) -> Option<Node> {
    match node.kind() {
        "identifier" | "field_identifier" => Some(node),
        "pointer_declarator" | "array_declarator" | "init_declarator" => node
            .child_by_field_name("declarator")
            .and_then(plain_declarator_identifier),
        "reference_declarator" => node.named_child(0).and_then(plain_declarator_identifier),
        _ => None,
    }
}

/// Whether a namespace-scope declarator names a value that can't change.
/// `const`/`constexpr` on the declaration fixes a plain name or an array
/// (`const int A`, `const int C[]`); a pointer is fixed only by its own
/// `const` (`char* const q`), since `const char* p` can be repointed, or by
/// `constexpr`. A reference is a binding, not a value, and `constinit` only
/// fixes the initialization, so neither is a constant.
fn declares_constant(declaration: Node, declarator: Node, source: &str) -> bool {
    let qualified = |node: Node, wanted: &[&str]| {
        let mut cursor = node.walk();
        let found = node
            .children(&mut cursor)
            .any(|c| c.kind() == "type_qualifier" && wanted.contains(&text(c, source)));
        found
    };
    let constexpr = qualified(declaration, &["constexpr"]);
    let target = if declarator.kind() == "init_declarator" {
        declarator.child_by_field_name("declarator")
    } else {
        Some(declarator)
    };
    match target.map(|t| (t.kind(), t)) {
        Some(("identifier" | "array_declarator", _)) => {
            constexpr || qualified(declaration, &["const"])
        }
        Some(("pointer_declarator", pointer)) => constexpr || qualified(pointer, &["const"]),
        _ => false,
    }
}

/// The name a `typedef` introduces (`typedef int Id;`, `typedef T* Ptr;`).
fn type_declarator_identifier(node: Node) -> Option<Node> {
    match node.kind() {
        "type_identifier" | "primitive_type" => Some(node),
        "pointer_declarator" | "array_declarator" | "function_declarator" => node
            .child_by_field_name("declarator")
            .and_then(type_declarator_identifier),
        "reference_declarator" => node.named_child(0).and_then(type_declarator_identifier),
        _ => None,
    }
}

/// Splits a possibly-qualified name into `(name, parent)`: `label` →
/// (`label`, `fallback`); `Class::method`, `ns::Class::method` and
/// `Tmpl<T>::method` → (`method`, `Class`/`Tmpl`) — the innermost scope
/// segment, template arguments dropped, which is what the in-class
/// declaration of the same member records as its parent. That is how the
/// header and source halves of a split definition line up by name+parent.
pub(crate) fn split_qualified(
    node: Node,
    source: &str,
    fallback: Option<String>,
) -> (String, Option<String>) {
    if node.kind() != "qualified_identifier" {
        return (last_segment_text(node, source).to_string(), fallback);
    }
    let mut scope = node.child_by_field_name("scope");
    let mut current = node;
    while let Some(inner) = current
        .child_by_field_name("name")
        .filter(|n| n.kind() == "qualified_identifier")
    {
        scope = inner.child_by_field_name("scope").or(scope);
        current = inner;
    }
    let name = current
        .child_by_field_name("name")
        .map(|n| last_segment_text(n, source).to_string())
        .unwrap_or_default();
    let parent = scope
        .map(|s| last_segment_text(s, source).to_string())
        .filter(|s| !s.is_empty())
        .or(fallback);
    (name, parent)
}

/// The unqualified, template-argument-free text of a name node:
/// `Tmpl<K, V>` → `Tmpl`, `a::b::C` → `C`, anything else verbatim.
fn last_segment_text<'s>(node: Node, source: &'s str) -> &'s str {
    match node.kind() {
        "template_type" | "template_function" => node
            .child_by_field_name("name")
            .map_or("", |n| last_segment_text(n, source)),
        "qualified_identifier" => last_segment_text(qualified_tail(node), source),
        _ => text(node, source),
    }
}

/// Rightmost name in a possibly-nested `qualified_identifier`
/// (`A::B::C` → `C`), used for base-class names and qualified call targets.
/// Whether a function declarator ends in the `override` virt-specifier.
fn has_override_specifier(func_declarator: Node, source: &str) -> bool {
    let mut cursor = func_declarator.walk();
    let found = func_declarator
        .children(&mut cursor)
        .any(|c| c.kind() == "virtual_specifier" && text(c, source) == "override");
    found
}

/// Whether `node` is `#define X` with no value as the first item of the
/// `#ifndef X` block: the include guard idiom.
fn is_include_guard(node: Node, source: &str) -> bool {
    if node.kind() != "preproc_def" || node.child_by_field_name("value").is_some() {
        return false;
    }
    let Some(block) = node
        .parent()
        .filter(|p| p.kind() == "preproc_ifdef")
        .filter(|p| p.child(0).is_some_and(|c| c.kind() == "#ifndef"))
    else {
        return false;
    };
    let Some(guarded) = block.child_by_field_name("name") else {
        return false;
    };
    let first_item = block
        .named_children(&mut block.walk())
        .find(|c| c.kind() != "comment" && c.id() != guarded.id());
    first_item.is_some_and(|c| c.id() == node.id())
        && node
            .child_by_field_name("name")
            .is_some_and(|n| text(n, source) == text(guarded, source))
}

/// The names a `template<...>` parameter list declares as types:
/// `typename T`, `class U = int`, `typename... Ts` and `template <class>
/// class C`.
fn template_parameter_names<'s>(list: Node, source: &'s str) -> Vec<&'s str> {
    let mut cursor = list.walk();
    let params: Vec<Node> = list.named_children(&mut cursor).collect();
    params
        .into_iter()
        .filter_map(|param| match param.kind() {
            "type_parameter_declaration" | "variadic_type_parameter_declaration" => {
                let mut inner = param.walk();
                let name = param
                    .named_children(&mut inner)
                    .find(|c| c.kind() == "type_identifier");
                name
            }
            "optional_type_parameter_declaration" => param.child_by_field_name("name"),
            "template_template_parameter_declaration" => {
                let mut inner = param.walk();
                let name = param
                    .named_children(&mut inner)
                    .filter(|c| c.kind() == "type_parameter_declaration")
                    .last()
                    .and_then(|c| {
                        let mut cursor = c.walk();
                        let name = c
                            .named_children(&mut cursor)
                            .find(|n| n.kind() == "type_identifier");
                        name
                    });
                name
            }
            _ => None,
        })
        .map(|name| text(name, source))
        .collect()
}

fn qualified_tail(node: Node) -> Node {
    if node.kind() == "qualified_identifier" {
        if let Some(name) = node.child_by_field_name("name") {
            return qualified_tail(name);
        }
    }
    node
}

/// The function/method name being invoked: a bare `identifier`/
/// `operator_name`, the `field` of `receiver.Name(...)`/`receiver->Name(...)`,
/// or the tail of a qualified call (`Base::method()`, `std::max(...)`).
fn callee_identifier(function: Node) -> Option<Node> {
    match function.kind() {
        "identifier" | "operator_name" | "destructor_name" | "field_identifier" => Some(function),
        "field_expression" => function.child_by_field_name("field"),
        "qualified_identifier" => template_name(qualified_tail(function)),
        "template_function" => function
            .child_by_field_name("name")
            .map(qualified_tail)
            .and_then(template_name),
        _ => None,
    }
}

/// The class name a `new` expression constructs: `Widget`, the tail of
/// `shop::Cart`, or `Box` for `Box<int>`. `None` for a built-in type.
fn constructed_type_name(written: Node) -> Option<Node> {
    let tail = qualified_tail(written);
    match tail.kind() {
        "type_identifier" => Some(tail),
        "template_type" => tail
            .child_by_field_name("name")
            .filter(|name| name.kind() == "type_identifier"),
        _ => None,
    }
}

/// `f` for `f<T>` (the tail of `std::to_string<int>`), any other name as is.
fn template_name(node: Node) -> Option<Node> {
    if node.kind() == "template_function" {
        return node.child_by_field_name("name");
    }
    Some(node)
}

/// Whether a callee is written through namespace `std` (`std::sort`,
/// `::std::move`, `std::chrono::now`), which a program may not add
/// declarations to ([namespace.std]).
fn is_std_qualified(function: Node, source: &str) -> bool {
    let callee = if function.kind() == "template_function" {
        function.child_by_field_name("name").unwrap_or(function)
    } else {
        function
    };
    if callee.kind() != "qualified_identifier" {
        return false;
    }
    let scope = callee.child_by_field_name("scope").or_else(|| {
        callee
            .child_by_field_name("name")
            .filter(|name| name.kind() == "qualified_identifier")
            .and_then(|name| name.child_by_field_name("scope"))
    });
    scope.is_some_and(|scope| text(scope, source) == "std")
}

/// Whether the file opens namespace `std` anywhere (`namespace std {`, or
/// `namespace std::chrono {`), as a `std::hash` specialization does.
fn opens_std(node: Node, source: &str, depth: u32) -> bool {
    if depth >= MAX_TRAVERSAL_DEPTH {
        return false;
    }
    if node.kind() == "namespace_definition"
        && node
            .child_by_field_name("name")
            .is_some_and(|name| text(name, source).split("::").any(|s| s.trim() == "std"))
    {
        return true;
    }
    let mut cursor = node.walk();
    let found = node
        .named_children(&mut cursor)
        .any(|child| opens_std(child, source, depth + 1));
    found
}

/// Whether `name` is a parameter of a function enclosing `node`.
fn is_enclosing_parameter(node: Node, name: &str, source: &str) -> bool {
    let mut current = node.parent();
    while let Some(ancestor) = current {
        if ancestor.kind() == "function_definition" {
            let mut declarator = ancestor.child_by_field_name("declarator");
            while let Some(d) = declarator {
                if d.kind() == "function_declarator" {
                    return d
                        .child_by_field_name("parameters")
                        .is_some_and(|params| declares_identifier(params, name, source));
                }
                declarator = d.child_by_field_name("declarator");
            }
        }
        current = ancestor.parent();
    }
    false
}

/// Whether an `identifier` named `name` appears under `node`.
fn declares_identifier(node: Node, name: &str, source: &str) -> bool {
    if node.kind() == "identifier" && text(node, source) == name {
        return true;
    }
    let mut cursor = node.walk();
    let children: Vec<Node> = node.named_children(&mut cursor).collect();
    children
        .into_iter()
        .any(|child| declares_identifier(child, name, source))
}
