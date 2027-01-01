//! AST traversal and symbol ownership shared by the JS, TS and TSX grammars.

use mct_core::{
    EntryPointHint, Location, ParsedFile, RelationKind, RelationTarget, SymbolId, SymbolKind,
    SymbolRecord, SymbolRelation, MAX_TRAVERSAL_DEPTH,
};
use mct_tree_sitter::{location, Supertype};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

mod details;
mod exports;
mod globals;
mod http;
mod imports;
mod member_functions;
mod receivers;
pub(crate) mod tests_declared;

use globals::FileGlobals;
use imports::{require_argument, string_value};

fn text<'a>(node: Node, source: &'a str) -> &'a str {
    node.utf8_text(source.as_bytes()).unwrap_or_default()
}

pub(super) struct Walker<'a> {
    source: &'a str,
    symbols: Vec<SymbolRecord>,
    relations: Vec<SymbolRelation>,
    /// Evidence for the file-level `Imports` relations (see `imports.rs`).
    relation_targets: Vec<RelationTarget>,
    /// This file's repository-relative path, the base of relative imports.
    path: &'a str,
    next_id: SymbolId,
    /// Identifiers read as values (`onclick: toggle`, `.map(card)`,
    /// `return wrapped`), as `(owner, name, location)`. [`Walker::finish`]
    /// keeps those naming a function of this file as `References`.
    value_uses: Vec<(SymbolId, String, Location)>,
    /// Names a component template reads (a Vue SFC's `{{ count }}`), with
    /// their reader: each names a file-level declaration, or nothing here.
    template_uses: Vec<(SymbolId, String, Location)>,
    /// Methods written in an object literal: a library may call them
    /// through the object (issue #475).
    object_methods: Vec<SymbolId>,
    /// Functions declared with no body (`declare function f(): void`): their
    /// code is elsewhere, so no use here never makes them dead.
    ambient_functions: Vec<SymbolId>,
    /// Locals bound by the enclosing functions (parameters, `let`/`const`
    /// values that are not functions, patterns): a value use of one of these
    /// names reads the local, never the same-named function.
    bound: HashSet<String>,
    /// Bare calls (`f()`) with no other evidence, by relation index, and
    /// whether an enclosing local binds the name: [`Walker::finish`] targets
    /// a call in this file when the name it reaches lies there.
    bare_calls: Vec<(usize, bool)>,
    /// TS type parameters declared by the enclosing declarations: a type
    /// named like one of them is that parameter, not a type to record.
    generics: HashSet<String>,
    /// The ECMAScript globals this file never binds.
    globals: FileGlobals,
    /// Declared types of the enclosing functions' locals (see `receivers`).
    local_types: receivers::Types,
    /// What each enclosing class body declares, innermost last.
    classes: Vec<receivers::ClassScope>,
    /// The class `this` is, an index into `classes`; `None` inside a
    /// non-arrow function, which binds its own `this`.
    this_class: Option<usize>,
    /// Declaration details of the symbols recorded so far (ADR-034).
    details: Vec<mct_core::SymbolDetail>,
    /// The class each enclosing class body `extends`, innermost last: what
    /// an `override` method there overrides (D8). Empty without `extends`.
    supertypes: Vec<Vec<Supertype>>,
    /// The field each class accessor declared so far stands for, by class
    /// and name: `set x()` after `get x()` adds to the same field.
    accessors: HashMap<(String, String), SymbolId>,
    /// HTTP endpoints this file uses or declares (see `http`).
    join_points: Vec<mct_core::JoinPoint>,
    /// Express routes waiting for their handler's symbol.
    routes: Vec<http::Route>,
    /// The file mentions Express: the only evidence `app.get(..)` is a route.
    mentions_express: bool,
    /// The file mentions Angular's core package, which `@Component` must
    /// be imported from for its resource URLs to be read.
    mentions_angular: bool,
}

impl<'a> Walker<'a> {
    pub(super) fn new(source: &'a str, path: &'a str) -> Self {
        Self {
            source,
            symbols: Vec::new(),
            relations: Vec::new(),
            relation_targets: Vec::new(),
            path,
            next_id: 0,
            value_uses: Vec::new(),
            template_uses: Vec::new(),
            object_methods: Vec::new(),
            ambient_functions: Vec::new(),
            bound: HashSet::new(),
            bare_calls: Vec::new(),
            generics: HashSet::new(),
            globals: FileGlobals::default(),
            local_types: receivers::Types::new(),
            classes: Vec::new(),
            this_class: None,
            details: Vec::new(),
            supertypes: Vec::new(),
            accessors: HashMap::new(),
            join_points: Vec::new(),
            routes: Vec::new(),
            mentions_express: source.contains("express"),
            mentions_angular: source.contains(crate::libraries::angular::PACKAGE),
        }
    }

    /// Reads what the whole file binds, before the walk starts, so a call
    /// to a global it never binds can be proven external.
    pub(super) fn scan_globals(&mut self, root: Node) {
        self.globals = FileGlobals::collect(root, self.source, self.path);
    }

    /// Adds globals the file's kind proves (see [`FileGlobals::declare`]).
    pub(super) fn declare_globals(&mut self, names: &'static [&'static str]) {
        self.globals.declare(names);
    }

    /// A name `owner`'s template reads: a `References` to the file-level
    /// declaration of that name, when the file has one.
    pub(super) fn push_template_use(&mut self, owner: SymbolId, name: String, loc: Location) {
        self.template_uses.push((owner, name, loc));
    }

    /// Marks the relation about to be pushed external when `name` (written
    /// bare, or as the object of `name.f(…)`) is an unbound global.
    /// Evidence for a call named by `name` (bare `f()`) or reached through
    /// `name` (`name.f()`): an ECMAScript global is external, and an
    /// imported name is defined in its module.
    fn mark_global(&mut self, name: Node, member: bool) {
        if name.kind() != "identifier" {
            return;
        }
        let name = text(name, self.source);
        let target = if self.globals.is_global(name) {
            RelationTarget {
                external: true,
                ..Default::default()
            }
        } else {
            let module = match self.globals.import_of(name) {
                Some(globals::Import::Named { module: m, .. }) if !member => m,
                Some(globals::Import::Namespace(m)) if member => m,
                Some(globals::Import::Required(m)) => m,
                _ => return,
            };
            globals::module_target(module)
        };
        self.relation_targets.push(RelationTarget {
            relation: self.relations.len(),
            ..target
        });
    }

    /// Evidence for `object.method(…)` about to be pushed: the receiver's
    /// declared type, or a member call when the receiver is a local or an
    /// expression of unproven type. `this.m()` is qualified by the enclosing
    /// class only when its body declares `m`, as a method or a field
    /// (otherwise `m` may be inherited). A name that is no local (a
    /// top-level object, an undeclared global) has no proven type, so a
    /// same-named field elsewhere is only a name coincidence: the call rules
    /// out a field, as Python's does (ADR-036).
    fn push_receiver(&mut self, object: Node, method: &str) {
        let this_class = self.this_class.and_then(|i| self.classes.get(i));
        let (qualifier, member) = match object.kind() {
            "this" => match this_class {
                Some(class)
                    if class.methods.contains(method) || class.fields.contains_key(method) =>
                {
                    (Some(class.name.clone()), false)
                }
                // Outside a class (an object-literal method, a plugin hook)
                // `this` is whatever the caller binds, so a `this.f()` call
                // proves no field of a type; the name still decides.
                None => {
                    self.relation_targets.push(RelationTarget {
                        relation: self.relations.len(),
                        not_field: true,
                        ..Default::default()
                    });
                    return;
                }
                // A member the class inherits: the call keeps its name.
                Some(_) => return,
            },
            "super" => return,
            "identifier" => {
                let name = text(object, self.source);
                match self.local_types.get(name) {
                    Some(Some(ty)) => (Some(ty.clone()), false),
                    Some(None) => (None, true),
                    None if self.bound.contains(name) => (None, true),
                    None => {
                        self.relation_targets.push(RelationTarget {
                            relation: self.relations.len(),
                            not_field: true,
                            ..Default::default()
                        });
                        return;
                    }
                }
            }
            "member_expression" => {
                let on_this = object
                    .child_by_field_name("object")
                    .is_some_and(|o| o.kind() == "this");
                let field = object
                    .child_by_field_name("property")
                    .map(|p| text(p, self.source));
                match (on_this, field, this_class) {
                    (true, Some(field), Some(class)) => match class.fields.get(field) {
                        Some(Some(ty)) => (Some(ty.clone()), false),
                        _ => (None, true),
                    },
                    _ => (None, true),
                }
            }
            "new_expression" => match receivers::constructed(object, self.source) {
                Some(ty) => (Some(ty), false),
                None => (None, true),
            },
            _ => (None, true),
        };
        self.relation_targets.push(RelationTarget {
            relation: self.relations.len(),
            qualifier,
            member,
            ..Default::default()
        });
    }

    pub(super) fn push_symbol(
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

    /// The name of `owner` when it is a function or method: the parent of a
    /// function declared in its body, as a Rust nested fn is owned by the
    /// enclosing fn. A module or class owner gives none.
    /// The parameters of `function_node`, the node that declares the
    /// function or method `id`, as variables of it (a single arrow
    /// parameter, `x => …`, included). An accessor's field gets none.
    fn push_parameters(&mut self, function_node: Node, id: SymbolId) {
        if self.enclosing_function(id).is_none() {
            return;
        }
        let list: Vec<Node> = ["parameters", "parameter"]
            .into_iter()
            .filter_map(|field| function_node.child_by_field_name(field))
            .collect();
        mct_tree_sitter::push_parameters(
            &mut self.symbols,
            &mut self.next_id,
            &self.details,
            &list,
            self.source,
            id,
        );
    }

    fn enclosing_function(&self, owner: SymbolId) -> Option<String> {
        self.symbols
            .iter()
            .rev()
            .find(|s| s.id == owner)
            .filter(|s| matches!(s.kind, SymbolKind::Function | SymbolKind::Method))
            .map(|s| s.name.clone())
    }

    /// `get x()` / `set x()` of a class: one `field` `x`, as a TS property
    /// is, declared by the first accessor and owning every accessor's body.
    /// A later accessor of the same name only extends the field's span.
    fn visit_accessor(&mut self, node: Node, class: &str, depth: u32) {
        let Some(name_node) = node.child_by_field_name("name") else {
            return;
        };
        let name = text(name_node, self.source).to_string();
        let key = (class.to_string(), name.clone());
        let id = match self.accessors.get(&key) {
            Some(&id) => {
                let end = location(node).end_line;
                if let Some(field) = self.symbols.iter_mut().find(|s| s.id == id) {
                    field.location.end_line = field.location.end_line.max(end);
                }
                id
            }
            None => {
                let id = self.push_symbol(
                    name,
                    SymbolKind::Field,
                    location(node),
                    Some(class.to_string()),
                );
                self.details
                    .push(details::function_detail(node, node, id, self.source));
                self.accessors.insert(key, id);
                if is_override_in_class(node) {
                    let supertypes = self.supertypes.last().cloned().unwrap_or_default();
                    mct_tree_sitter::push_property_overrides(
                        &mut self.relations,
                        &mut self.relation_targets,
                        id,
                        text(name_node, self.source),
                        location(name_node),
                        &supertypes,
                    );
                }
                id
            }
        };
        self.push_decorators(node, id, depth);
        self.push_parameters(node, id);
        self.visit_function_like_body(node, id, depth);
    }

    /// A constructor's parameter properties
    /// (`constructor(private store: Store)`): each is a field of the class
    /// at the parameter.
    fn push_parameter_properties(&mut self, method: Node, type_name: Option<&str>) {
        let is_constructor = method
            .child_by_field_name("name")
            .is_some_and(|n| text(n, self.source) == "constructor");
        let (true, Some(class), Some(params)) = (
            is_constructor,
            type_name,
            method.child_by_field_name("parameters"),
        ) else {
            return;
        };
        mct_tree_sitter::for_each_child(params, |param| {
            if !matches!(param.kind(), "required_parameter" | "optional_parameter")
                || !is_parameter_property(param, self.source)
            {
                return;
            }
            let Some(pattern) = param
                .child_by_field_name("pattern")
                .filter(|p| p.kind() == "identifier")
            else {
                return;
            };
            let id = self.push_symbol(
                text(pattern, self.source).to_string(),
                SymbolKind::Field,
                location(param),
                Some(class.to_string()),
            );
            self.details
                .push(details::parameter_property_detail(param, id, self.source));
        });
    }

    /// A module-level `const`/`let`/`var` binding with no function value:
    /// `const` is a `constant`, any other a `variable`, with no parent. A
    /// destructuring pattern and a `require(…)` binding (an import, as an ES
    /// `import` is) declare nothing.
    fn push_module_binding(&mut self, declarator: Node, value: Option<Node>) {
        let Some(declaration) = declarator.parent() else {
            return;
        };
        let name = declarator
            .child_by_field_name("name")
            .filter(|n| n.kind() == "identifier");
        let (true, Some(name)) = (is_module_level(declaration), name) else {
            return;
        };
        if value.is_some_and(|v| is_require(v, self.source)) {
            return;
        }
        let keyword = match declaration.child_by_field_name("kind") {
            Some(kind) => text(kind, self.source),
            None => "var",
        };
        let kind = if keyword == "const" {
            SymbolKind::Constant
        } else {
            SymbolKind::Variable
        };
        // `namespace Geo { export const ORIGIN = 0; }`: `Geo.ORIGIN` is a
        // property of the namespace object, as an enum's member is.
        let namespace = enclosing_namespace(declaration)
            .and_then(|n| n.child_by_field_name("name"))
            .map(|n| text(n, self.source).to_string());
        let kind = match namespace {
            Some(_) => SymbolKind::Field,
            None => kind,
        };
        let id = self.push_symbol(
            text(name, self.source).to_string(),
            kind,
            location(declarator),
            namespace,
        );
        self.details.push(details::binding_detail(
            declarator,
            keyword,
            id,
            self.source,
        ));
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

    /// A component rendered as an element by `owner`: `Renders`, marked
    /// top-level when the tag is a bare name (`Button`, not `UI.Button`).
    pub(super) fn push_render(&mut self, owner: SymbolId, component: String, loc: Location) {
        let relation = self.relations.len();
        let bare = !component.contains('.');
        self.push_relation(owner, RelationKind::Renders, component, loc);
        if bare {
            self.mark_top_level(relation);
        }
    }

    /// Marks relation `relation` as naming its target with no receiver
    /// (`top_level`, issue #395), when it was recorded: a deduplicated push
    /// leaves `relation` past the end and marks nothing. Targets are pushed
    /// in relation order, so the search stops at the first earlier one.
    pub(super) fn mark_top_level(&mut self, relation: usize) {
        if relation >= self.relations.len() {
            return;
        }
        let existing = self
            .relation_targets
            .iter_mut()
            .rev()
            .take_while(|t| t.relation >= relation)
            .find(|t| t.relation == relation);
        match existing {
            Some(target) => target.top_level = true,
            None => self.relation_targets.push(RelationTarget {
                relation,
                top_level: true,
                ..Default::default()
            }),
        }
    }

    /// `owner` is the innermost enclosing function/method/module (calls and
    /// imports attach to it); `type_name` is the innermost enclosing
    /// class/interface name, used as the `parent` of members declared
    /// directly inside its body.
    pub(super) fn visit_children(
        &mut self,
        node: Node,
        owner: SymbolId,
        type_name: Option<&str>,
        depth: u32,
    ) {
        mct_tree_sitter::for_each_child(node, |child| {
            self.visit(child, owner, type_name, depth + 1);
        });
    }

    /// Params + body of any function-shaped node (`function_declaration`,
    /// `method_definition`, `arrow_function`, `function_expression`) — an
    /// arrow function's body can be a single expression (`() => foo()`)
    /// rather than a `statement_block`, so the body is dispatched through
    /// `visit` (not `visit_children`) to still catch a bare top-level call.
    /// The enclosing class stops here: a function nested in a method body
    /// belongs to the method, not to the class.
    ///
    /// The function's locals join the enclosing functions' for its subtree:
    /// a JS closure sees the locals around it.
    fn visit_function_like_body(&mut self, function_node: Node, owner: SymbolId, depth: u32) {
        // An anonymous callback has no symbol: its locals are the
        // enclosing function's, as its calls are.
        let function = self.enclosing_function(owner).map(|_| owner);
        if let (Some(function), Some(body)) = (function, function_node.child_by_field_name("body"))
        {
            mct_tree_sitter::push_locals(
                &mut self.symbols,
                &mut self.next_id,
                body,
                self.source,
                &crate::locals::GRAMMAR,
                function,
                &HashSet::new(),
            );
        }
        let mut locals = self.bound.clone();
        for field in ["parameters", "parameter", "body"] {
            if let Some(part) = function_node.child_by_field_name(field) {
                collect_bindings(part, self.source, &mut locals, depth + 1);
            }
        }
        let outer = std::mem::replace(&mut self.bound, locals);
        let mut types = self.local_types.clone();
        for field in ["parameters", "parameter", "body"] {
            if let Some(part) = function_node.child_by_field_name(field) {
                receivers::locals(part, self.source, &self.generics, &mut types, depth + 1);
            }
        }
        let outer_types = std::mem::replace(&mut self.local_types, types);
        let outer_this = self.this_class;
        if matches!(
            function_node.kind(),
            "function_declaration"
                | "function_expression"
                | "generator_function"
                | "generator_function_declaration"
        ) {
            self.this_class = None;
        }
        if let Some(params) = function_node.child_by_field_name("parameters") {
            self.visit_children(params, owner, None, depth + 1);
        }
        if let Some(param) = function_node.child_by_field_name("parameter") {
            self.visit_children(param, owner, None, depth + 1);
        }
        self.visit_part(function_node, "return_type", owner, depth);
        if let Some(body) = function_node.child_by_field_name("body") {
            self.visit(body, owner, None, depth + 1);
        }
        self.bound = outer;
        self.local_types = outer_types;
        self.this_class = outer_this;
    }

    /// `depth` bounds native stack usage against adversarially deep/nested
    /// input (see `MAX_TRAVERSAL_DEPTH`) — every recursive call below passes
    /// `depth + 1`, and this early-return prunes the subtree instead of
    /// recursing further once the ceiling is hit.
    fn visit(&mut self, node: Node, owner: SymbolId, type_name: Option<&str>, depth: u32) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            return;
        }
        // A declaration's type parameters (`<T extends Base>`) are in scope
        // for its whole subtree, and only there.
        let outer_generics = self.enter_generics(node);
        self.visit_node(node, owner, type_name, depth);
        if let Some(outer) = outer_generics {
            self.generics = outer;
        }
    }

    /// Adds the type parameters `node` declares to `generics` and returns the
    /// previous set to restore, or `None` when it declares none.
    fn enter_generics(&mut self, node: Node) -> Option<HashSet<String>> {
        let params = node.child_by_field_name("type_parameters")?;
        let outer = self.generics.clone();
        mct_tree_sitter::for_each_child(params, |param| {
            if let Some(name) = param.child_by_field_name("name") {
                self.generics.insert(text(name, self.source).to_string());
            }
        });
        Some(outer)
    }

    /// Visits the `field` child of `node` (a type annotation, type
    /// arguments, an alias's value), when present.
    fn visit_part(&mut self, node: Node, field: &str, owner: SymbolId, depth: u32) {
        if let Some(part) = node.child_by_field_name(field) {
            self.visit(part, owner, None, depth + 1);
        }
    }

    /// `interface I { f: T; m(): U }`: a method signature is a `method` of
    /// `I` and a property signature a `field`, each declared once (the first
    /// overload). Only direct members count: a member of a nested object type
    /// (`opts: { x: number }`) is not one of `I`'s. Their types are walked as
    /// before, from `owner`.
    fn visit_interface_member(&mut self, node: Node, owner: SymbolId, interface: &str, depth: u32) {
        let kind = match node.kind() {
            "method_signature" => SymbolKind::Method,
            _ => SymbolKind::Field,
        };
        let name = node
            .child_by_field_name("name")
            .and_then(|n| member_name(n, self.source));
        if let Some(name) = name {
            let declared = self.symbols.iter().any(|s| {
                s.name == name && s.kind == kind && s.parent.as_deref() == Some(interface)
            });
            if !declared {
                let id = self.push_symbol(
                    name.to_string(),
                    kind,
                    location(node),
                    Some(interface.to_string()),
                );
                let detail = match kind {
                    SymbolKind::Method => details::function_detail(node, node, id, self.source),
                    _ => details::field_detail(node, id, self.source),
                };
                self.details.push(detail);
            }
        }
        self.visit_children(node, owner, Some(interface), depth + 1);
    }

    /// `enum E { A, B = f() }`: each member is a `field` of `E`, the property
    /// `E.A` the enum object has at run time (as a Java, Kotlin or PHP enum
    /// constant is a field), and a member's initializer is visited with the
    /// enum as its owner. A quoted name (`'dark-blue' = 1`) is the
    /// member's name without quotes; a computed or numeric one declares
    /// nothing.
    fn visit_enum_body(&mut self, body: Node, enum_id: SymbolId, enum_name: &str, depth: u32) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            return;
        }
        let mut cursor = body.walk();
        for member in body.named_children(&mut cursor) {
            let (name_node, value) = match member.kind() {
                "enum_assignment" => (
                    member.child_by_field_name("name"),
                    member.child_by_field_name("value"),
                ),
                _ => (Some(member), None),
            };
            if let Some(name) = name_node.and_then(|n| member_name(n, self.source)) {
                self.push_symbol(
                    name.to_string(),
                    SymbolKind::Field,
                    location(member),
                    Some(enum_name.to_string()),
                );
            }
            if let Some(value) = value {
                self.visit(value, enum_id, None, depth + 1);
            }
        }
    }

    fn visit_node(&mut self, node: Node, owner: SymbolId, type_name: Option<&str>, depth: u32) {
        match node.kind() {
            "function_declaration" | "generator_function_declaration" => {
                let name = node
                    .child_by_field_name("name")
                    .map(|n| text(n, self.source).to_string())
                    .unwrap_or_default();
                let parent = self.enclosing_function(owner);
                let id = self.push_symbol(name, SymbolKind::Function, location(node), parent);
                self.details
                    .push(details::function_detail(node, node, id, self.source));
                self.push_parameters(node, id);
                self.visit_function_like_body(node, id, depth);
            }
            // `declare function f(): void` declares `f`; an overload its
            // implementation follows is not a second one.
            "function_signature" if declares_alone(node, self.source) => {
                let name = node
                    .child_by_field_name("name")
                    .map(|n| text(n, self.source).to_string())
                    .unwrap_or_default();
                let id = self.push_symbol(name, SymbolKind::Function, location(node), None);
                self.ambient_functions.push(id);
                self.details
                    .push(details::function_detail(node, node, id, self.source));
                self.visit_children(node, id, None, depth + 1);
            }
            "class_declaration" | "abstract_class_declaration" => {
                let name = node
                    .child_by_field_name("name")
                    .map(|n| text(n, self.source).to_string())
                    .unwrap_or_default();
                let id = self.push_symbol(
                    name.clone(),
                    SymbolKind::Class,
                    location(node),
                    type_name.map(str::to_string),
                );
                self.details
                    .push(details::type_detail(node, id, self.source));
                self.push_decorators(node, id, depth);
                let mut cursor = node.walk();
                for child in node.children(&mut cursor) {
                    if child.kind() == "class_heritage" {
                        self.visit_class_heritage(child, id);
                    }
                }
                if let Some(body) = node.child_by_field_name("body") {
                    let scope = receivers::class_scope(&name, body, self.source, &self.generics);
                    self.classes.push(scope);
                    self.supertypes.push(self.extended_class(node));
                    let outer_this = self.this_class.replace(self.classes.len() - 1);
                    self.visit_children(body, owner, Some(&name), depth + 1);
                    self.this_class = outer_this;
                    self.supertypes.pop();
                    self.classes.pop();
                }
            }
            // `abstract run(): void;` declares a method of its abstract
            // class, which an `override` in a subclass overrides.
            // The same goes for a method of a `declare class`.
            "method_signature" if type_name.is_some() && is_class_accessor(node) => {
                self.visit_accessor(node, type_name.unwrap_or_default(), depth);
            }
            "abstract_method_signature" | "method_signature"
                if type_name.is_some()
                    && (node.kind() == "abstract_method_signature"
                        || (node.parent().is_some_and(|p| p.kind() == "class_body")
                            && declares_alone(node, self.source))) =>
            {
                let name = node
                    .child_by_field_name("name")
                    .map(|n| text(n, self.source).to_string())
                    .unwrap_or_default();
                let id = self.push_symbol(
                    name,
                    SymbolKind::Method,
                    location(node),
                    type_name.map(str::to_string),
                );
                self.details
                    .push(details::function_detail(node, node, id, self.source));
                self.visit_children(node, id, None, depth + 1);
            }
            "method_signature" | "property_signature"
                if node.parent().is_some_and(|p| p.kind() == "interface_body") =>
            {
                if let Some(interface) = type_name {
                    self.visit_interface_member(node, owner, interface, depth);
                }
            }
            "interface_declaration" => {
                let name = node
                    .child_by_field_name("name")
                    .map(|n| text(n, self.source).to_string())
                    .unwrap_or_default();
                let id = self.push_symbol(
                    name.clone(),
                    SymbolKind::Interface,
                    location(node),
                    type_name.map(str::to_string),
                );
                self.details
                    .push(details::type_detail(node, id, self.source));
                let mut cursor = node.walk();
                for child in node.children(&mut cursor) {
                    if child.kind() == "extends_type_clause" {
                        let mut c2 = child.walk();
                        for t in child.named_children(&mut c2) {
                            if let Some(name_node) = rightmost_name(t) {
                                self.push_relation(
                                    id,
                                    RelationKind::Extends,
                                    text(name_node, self.source).to_string(),
                                    location(t),
                                );
                            }
                        }
                    }
                }
                if let Some(body) = node.child_by_field_name("body") {
                    self.visit_children(body, owner, Some(&name), depth + 1);
                }
            }
            "type_alias_declaration" => {
                let name = node
                    .child_by_field_name("name")
                    .map(|n| text(n, self.source).to_string())
                    .unwrap_or_default();
                let id = self.push_symbol(
                    name,
                    SymbolKind::TypeAlias,
                    location(node),
                    type_name.map(str::to_string),
                );
                self.details
                    .push(details::type_detail(node, id, self.source));
                self.visit_part(node, "value", id, depth);
            }
            "enum_declaration" => {
                let name = node
                    .child_by_field_name("name")
                    .map(|n| text(n, self.source).to_string())
                    .unwrap_or_default();
                let id = self.push_symbol(
                    name.clone(),
                    SymbolKind::Enum,
                    location(node),
                    type_name.map(str::to_string),
                );
                self.details
                    .push(details::type_detail(node, id, self.source));
                if let Some(body) = node.child_by_field_name("body") {
                    self.visit_enum_body(body, id, &name, depth + 1);
                }
            }
            // `namespace Legacy { … }`: a symbol of its own, but its members
            // stay top-level (owner and parent unchanged).
            "internal_module" => {
                let name = node
                    .child_by_field_name("name")
                    .map(|n| text(n, self.source).to_string())
                    .unwrap_or_default();
                self.push_symbol(name, SymbolKind::Module, location(node), None);
                self.visit_children(node, owner, type_name, depth + 1);
            }
            "method_definition" if type_name.is_some() && is_class_accessor(node) => {
                self.visit_accessor(node, type_name.unwrap_or_default(), depth);
            }
            "method_definition" => {
                let name = node
                    .child_by_field_name("name")
                    .map(|n| text(n, self.source).to_string())
                    .unwrap_or_default();
                // An object literal is not a type: its methods are functions,
                // as in `record_commonjs_export`.
                let kind = match node.parent().map(|p| p.kind()) {
                    Some("object") => SymbolKind::Function,
                    _ => SymbolKind::Method,
                };
                let id =
                    self.push_symbol(name, kind, location(node), type_name.map(str::to_string));
                if node.parent().is_some_and(|p| p.kind() == "object") {
                    self.object_methods.push(id);
                }
                self.details
                    .push(details::function_detail(node, node, id, self.source));
                self.push_decorators(node, id, depth);
                if kind == SymbolKind::Method {
                    self.push_parameter_properties(node, type_name);
                }
                if is_override_in_class(node) {
                    if let Some(name_node) = node.child_by_field_name("name") {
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
                }
                self.push_parameters(node, id);
                self.visit_function_like_body(node, id, depth);
            }
            // JS's `field_definition` vs TS's `public_field_definition` —
            // otherwise identical shape (`property`/`name` field, optional
            // `value`). An arrow function or function expression as the
            // value is the common React-style bound-method-as-field
            // pattern (`handleClick = () => {...}`) and is recorded as a
            // Method, not a Field with an opaque value.
            "field_definition" | "public_field_definition" => {
                let name_node = node
                    .child_by_field_name("property")
                    .or_else(|| node.child_by_field_name("name"));
                let Some(name_node) = name_node else { return };
                let name = text(name_node, self.source).to_string();
                let overrides = is_override_in_class(node);
                self.visit_part(node, "type", owner, depth);
                let id = match node.child_by_field_name("value") {
                    Some(value)
                        if matches!(value.kind(), "arrow_function" | "function_expression") =>
                    {
                        let id = self.push_symbol(
                            name,
                            SymbolKind::Method,
                            location(node),
                            type_name.map(str::to_string),
                        );
                        self.details
                            .push(details::function_detail(node, value, id, self.source));
                        if overrides {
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
                        self.push_parameters(value, id);
                        self.visit_function_like_body(value, id, depth);
                        id
                    }
                    _ => {
                        let id = self.push_symbol(
                            name,
                            SymbolKind::Field,
                            location(node),
                            type_name.map(str::to_string),
                        );
                        self.details
                            .push(details::field_detail(node, id, self.source));
                        if overrides {
                            let supertypes = self.supertypes.last().cloned().unwrap_or_default();
                            mct_tree_sitter::push_property_overrides(
                                &mut self.relations,
                                &mut self.relation_targets,
                                id,
                                text(name_node, self.source),
                                location(name_node),
                                &supertypes,
                            );
                        }
                        // A plain value (`static x = make()`) runs as the field.
                        if let Some(value) = node.child_by_field_name("value") {
                            self.visit(value, id, None, depth + 1);
                        }
                        id
                    }
                };
                self.push_decorators(node, id, depth);
            }
            // `const foo = () => {...}` / `const foo = function() {...}` —
            // the arrow-function-assigned-to-variable pattern, analogous to
            // the Lua plugin's `local x = function() end` handling. Any
            // other value (including a destructuring pattern on the left,
            // e.g. `const { add } = require(...)`) just gets recursed into
            // normally, so a `require(...)` call on the right is still found.
            "variable_declarator" => {
                self.visit_part(node, "type", owner, depth);
                let value = node.child_by_field_name("value");
                if let Some(value) = value {
                    self.push_require_bindings(node, value, owner);
                }
                if !value
                    .is_some_and(|v| matches!(v.kind(), "arrow_function" | "function_expression"))
                {
                    self.push_module_binding(node, value);
                }
                let Some(value) = value else {
                    return;
                };
                let name_node = node
                    .child_by_field_name("name")
                    .filter(|n| n.kind() == "identifier");
                if let (true, Some(name_node)) = (
                    matches!(value.kind(), "arrow_function" | "function_expression"),
                    name_node,
                ) {
                    let parent = type_name
                        .map(str::to_string)
                        .or_else(|| self.enclosing_function(owner));
                    let id = self.push_symbol(
                        text(name_node, self.source).to_string(),
                        SymbolKind::Function,
                        location(node),
                        parent,
                    );
                    self.details
                        .push(details::function_detail(node, value, id, self.source));
                    self.push_parameters(value, id);
                    self.visit_function_like_body(value, id, depth);
                    return;
                }
                self.visit(value, owner, type_name, depth + 1);
            }
            // A function/arrow not caught by the more specific cases above
            // (variable_declarator, field_definition, export value,
            // CommonJS export assignment) — e.g. an inline callback
            // (`setTimeout(function() {...})`) or a JSX event handler
            // (`onClick={() => foo()}`). No symbol to record, but calls
            // inside it still attach to whatever function currently owns
            // this scope.
            "arrow_function" | "function_expression" | "generator_function" => {
                self.visit_function_like_body(node, owner, depth);
            }
            "call_expression" => {
                if let Some(function) = node.child_by_field_name("function") {
                    self.join_points
                        .extend(http::use_of(node, function, owner, self.source));
                    if self.mentions_express {
                        self.routes
                            .extend(http::route_of(node, function, self.source));
                    }
                    match function.kind() {
                        // Dynamic `import("./x")`: a literal path is a
                        // static dependency like a `require`.
                        "import" => {
                            if let Some(spec) = require_argument(node, self.source) {
                                self.push_module_import(owner, &spec, location(node));
                            }
                        }
                        "identifier" => {
                            let name = text(function, self.source);
                            if name == "require" {
                                if let Some(module) = require_argument(node, self.source) {
                                    // A builtin is recorded once, as external,
                                    // under its own spec name.
                                    let named_by_spec =
                                        self.push_module_import(owner, &module, location(node));
                                    if !named_by_spec {
                                        self.push_relation(
                                            owner,
                                            RelationKind::Imports,
                                            module,
                                            location(node),
                                        );
                                    }
                                }
                            } else {
                                self.push_identifier_call(function, owner);
                            }
                        }
                        // `super(…)` runs the extended class's constructor,
                        // like `new Base()`.
                        "super" => {
                            if let Some(base) = named_superclass(node) {
                                if let Some(name) = rightmost_name(base) {
                                    self.mark_global(base, false);
                                    self.push_relation(
                                        owner,
                                        RelationKind::Calls,
                                        text(name, self.source).to_string(),
                                        location(function),
                                    );
                                }
                            }
                        }
                        "member_expression" => self.push_member_call(function, owner),
                        _ => {}
                    }
                    // A bare callee is already the `Calls` above, not a value.
                    if function.kind() != "identifier" {
                        self.visit(function, owner, type_name, depth + 1);
                    }
                }
                self.visit_part(node, "type_arguments", owner, depth);
                if let Some(arguments) = node.child_by_field_name("arguments") {
                    if !self.visit_test_case(node, arguments, owner, type_name, depth) {
                        self.visit_children(arguments, owner, type_name, depth + 1);
                    }
                }
            }
            "pair" if self.visit_function_property(node, owner, depth) => {}
            "new_expression" => {
                if let Some(constructor) = node.child_by_field_name("constructor") {
                    if let Some(name_node) = rightmost_name(constructor) {
                        self.mark_global(constructor, false);
                        let relation = self.relations.len();
                        self.push_relation(
                            owner,
                            RelationKind::Calls,
                            text(name_node, self.source).to_string(),
                            location(name_node),
                        );
                        if constructor.kind() == "identifier" {
                            self.mark_top_level(relation);
                        }
                    }
                    if constructor.kind() != "identifier" {
                        self.visit(constructor, owner, type_name, depth + 1);
                    }
                }
                self.visit_part(node, "type_arguments", owner, depth);
                if let Some(arguments) = node.child_by_field_name("arguments") {
                    self.visit_children(arguments, owner, type_name, depth + 1);
                }
            }
            "import_statement" => {
                if let Some(spec) = node
                    .child_by_field_name("source")
                    .and_then(|source| string_value(source, self.source))
                {
                    self.push_module_import(owner, &spec, location(node));
                }
                let module = node
                    .child_by_field_name("source")
                    .and_then(|source| globals::module_ref(self.path, text(source, self.source)));
                let package = node
                    .child_by_field_name("source")
                    .and_then(|source| string_value(source, self.source))
                    .and_then(|spec| imports::bare_package(&spec));
                let mut cursor = node.walk();
                for child in node.named_children(&mut cursor) {
                    if child.kind() == "import_clause" {
                        self.visit_import_clause(
                            child,
                            owner,
                            module.as_deref(),
                            package.as_deref(),
                        );
                    }
                }
            }
            "jsx_opening_element" | "jsx_self_closing_element" => {
                if let Some(name) = node.child_by_field_name("name") {
                    let component = text(name, self.source);
                    // Lowercase single names and namespaced names denote
                    // intrinsic/custom DOM elements. Member expressions are
                    // component values even with a lowercase namespace.
                    let is_component = name.kind() == "member_expression"
                        || (name.kind() == "identifier"
                            && component
                                .chars()
                                .next()
                                .is_some_and(|first| !first.is_ascii_lowercase()));
                    if is_component {
                        // Retain qualification: UI.Button must not resolve
                        // to an unrelated local Button by discarding UI.
                        self.push_render(owner, component.to_string(), location(name));
                    }
                }
                // Attribute expressions still contain ordinary calls and
                // nested JSX; neither the tag name nor the closing tag
                // produces a second reference.
                let name = node.child_by_field_name("name").map(|n| n.id());
                mct_tree_sitter::for_each_child(node, |child| {
                    if Some(child.id()) != name {
                        self.visit(child, owner, type_name, depth + 1);
                    }
                });
            }
            // An identifier reaching here is read as a value: callees,
            // declared names and import/export names are handled by their
            // own arms. Bindings (parameters, patterns, `catch (e)`) are not.
            "identifier" | "shorthand_property_identifier" => {
                let name = text(node, self.source);
                // `import("./x")` masked to one name (see `crate::repair`).
                if let Some(spec) = name.strip_prefix("import").and_then(quoted) {
                    self.push_module_import(owner, spec, location(node));
                } else if !is_binding(node) && !self.bound.contains(name) {
                    self.value_uses
                        .push((owner, name.to_string(), location(node)));
                }
            }
            "jsx_closing_element" => {}
            // A TS type named in an annotation, generic argument, alias or
            // `as` cast (`props: ReviewPanelProps`, `useState<Problem>`) is a
            // use of that type, never of a field or an enum member (those are
            // named as `T["f"]` / `E.M`). Declared names are read by their
            // own arms.
            "type_identifier" => {
                let name = text(node, self.source);
                if !self.generics.contains(name) {
                    let relation = self.relations.len();
                    self.push_relation(
                        owner,
                        RelationKind::References,
                        name.to_string(),
                        location(node),
                    );
                    if self.relations.len() > relation {
                        // `Paid` in `State.Paid` names a member of `State`.
                        let qualified = node
                            .parent()
                            .is_some_and(|p| p.kind() == "nested_type_identifier");
                        self.relation_targets.push(RelationTarget {
                            relation,
                            not_field: true,
                            top_level: !qualified,
                            ..Default::default()
                        });
                    }
                }
            }
            // A class's, field's or method's decorators are calls from that
            // symbol (`push_decorators`); a parameter's are from its method.
            "decorator" => {
                let decorates_parameter = node.parent().is_some_and(|p| {
                    matches!(p.kind(), "required_parameter" | "optional_parameter")
                });
                if decorates_parameter {
                    self.push_decorator(node, owner, depth);
                }
            }
            "export_statement" => self.visit_export_statement(node, owner, type_name, depth),
            // `x instanceof Marker` uses the class on its right.
            "binary_expression" => {
                if node
                    .child_by_field_name("operator")
                    .is_some_and(|op| text(op, self.source) == "instanceof")
                {
                    if let Some(class) = node.child_by_field_name("right") {
                        let name = rightmost_name(class).map(|n| text(n, self.source));
                        if let Some(name) = name.filter(|n| !self.bound.contains(*n)) {
                            let relation = self.relations.len();
                            self.push_relation(
                                owner,
                                RelationKind::References,
                                name.to_string(),
                                location(class),
                            );
                            if class.kind() == "identifier" {
                                self.mark_top_level(relation);
                            }
                        }
                    }
                }
                self.visit_children(node, owner, type_name, depth + 1);
            }
            "assignment_expression" => {
                self.visit_assignment_expression(node, owner, type_name, depth)
            }
            _ => self.visit_children(node, owner, type_name, depth + 1),
        }
    }

    /// `calls f` for a callee written as a bare name, `f`.
    /// A bare name is never a property (JavaScript has no implicit `this`),
    /// so a field is never its target.
    fn push_identifier_call(&mut self, function: Node, owner: SymbolId) {
        let evidence = self.relation_targets.len();
        self.mark_global(function, false);
        let written = text(function, self.source);
        // `import { render as draw }`: `draw(…)` calls the export `render`.
        let name = self.globals.imported_name(written).unwrap_or(written);
        let index = self.relations.len();
        self.push_relation(
            owner,
            RelationKind::Calls,
            name.to_string(),
            location(function),
        );
        if self.relations.len() == index {
            return;
        }
        match self.relation_targets.get_mut(evidence) {
            Some(target) => {
                target.not_field = true;
                target.top_level = true;
            }
            None => {
                self.bare_calls.push((index, self.bound.contains(written)));
                self.relation_targets.push(RelationTarget {
                    relation: index,
                    not_field: true,
                    top_level: true,
                    ..Default::default()
                });
            }
        }
    }

    /// `calls m` for a callee written as a member, `x.m`, with the
    /// receiver's evidence.
    fn push_member_call(&mut self, function: Node, owner: SymbolId) {
        let Some(property) = function.child_by_field_name("property") else {
            return;
        };
        // location(property), not location(node): a chained call
        // (`a.f(x).f(y)`) has its outer and inner call_expression both start
        // at `a`, which would make two same-named chained calls collide into
        // one indistinguishable row.
        if let Some(object) = function.child_by_field_name("object") {
            if object.kind() == "identifier"
                && self
                    .globals
                    .is_library_call(text(object, self.source), text(property, self.source))
            {
                // A utility library's own function, never the project's.
                self.relation_targets.push(RelationTarget {
                    relation: self.relations.len(),
                    external: true,
                    ..Default::default()
                });
                self.push_relation(
                    owner,
                    RelationKind::Calls,
                    text(property, self.source).to_string(),
                    location(property),
                );
                return;
            }
            let evidence = self.relation_targets.len();
            self.mark_global(object, true);
            if self.relation_targets.len() == evidence {
                self.push_receiver(object, text(property, self.source));
            }
        }
        self.push_relation(
            owner,
            RelationKind::Calls,
            text(property, self.source).to_string(),
            location(property),
        );
    }

    /// The decorators of the class, field or method `node`, each a call from
    /// `id`: its own (a JS method's, any field's, an unexported class's) and
    /// the ones just before it in an `export` (a class's) or, in
    /// TypeScript, in the class body (a method's).
    fn push_decorators(&mut self, node: Node, id: SymbolId, depth: u32) {
        let mut decorators: Vec<Node> = Vec::new();
        if node
            .parent()
            .is_some_and(|p| matches!(p.kind(), "class_body" | "export_statement"))
        {
            let mut before = node.prev_named_sibling();
            while let Some(d) = before.filter(|d| d.kind() == "decorator") {
                decorators.push(d);
                before = d.prev_named_sibling();
            }
            decorators.reverse();
        }
        decorators.extend(
            node.named_children(&mut node.walk())
                .filter(|c| c.kind() == "decorator"),
        );
        for decorator in decorators {
            self.push_decorator(decorator, id, depth);
        }
    }

    /// A decorator is a function called with what it decorates: `@f` and
    /// `@x.f` call `f`, and `@f(…)` is the call it spells.
    fn push_decorator(&mut self, decorator: Node, owner: SymbolId, depth: u32) {
        let Some(expression) = decorator.named_child(0) else {
            return;
        };
        match expression.kind() {
            "identifier" => self.push_identifier_call(expression, owner),
            "member_expression" => {
                self.push_member_call(expression, owner);
                self.visit(expression, owner, None, depth + 1);
            }
            _ => {
                if expression.kind() == "call_expression" {
                    self.push_component_resources(expression, owner);
                }
                self.visit(expression, owner, None, depth + 1);
            }
        }
    }

    /// An Angular `@Component(…)`'s template and stylesheet URLs, each an
    /// `Imports` from `owner` pinned to the file's path and language (see
    /// [`crate::libraries::angular`]).
    fn push_component_resources(&mut self, call: Node, owner: SymbolId) {
        use crate::libraries::angular;
        let imported = call
            .child_by_field_name("function")
            .filter(|f| f.kind() == "identifier")
            .and_then(|f| self.globals.import_of(text(f, self.source)));
        let is_component = matches!(
            imported,
            Some(globals::Import::Named { module, name }) if module == "core" && name == "Component"
        );
        if !self.mentions_angular || !is_component {
            return;
        }
        for (url, node) in angular::resource_urls(call, self.source) {
            let local = if url.starts_with(['/', '.']) {
                url
            } else {
                format!("./{url}")
            };
            let Some(path) = mct_core::resolve_url_reference_path(self.path, &local) else {
                continue;
            };
            let Some((name, language)) = angular::linked_module(&path) else {
                continue;
            };
            let relation = self.relations.len();
            self.push_relation(owner, RelationKind::Imports, name, location(node));
            if self.relations.len() == relation {
                continue;
            }
            self.relation_targets.push(RelationTarget {
                relation,
                path: Some(path),
                kind: Some(SymbolKind::Module),
                language: Some(language.to_string()),
                ..Default::default()
            });
        }
    }

    /// The class `class_node` extends (`Base` for `extends ns.Base<T>`), as
    /// the one supertype an `override` method can override.
    fn extended_class(&self, class_node: Node) -> Vec<Supertype> {
        let mut cursor = class_node.walk();
        let heritage = class_node
            .children(&mut cursor)
            .find(|c| c.kind() == "class_heritage");
        let Some(heritage) = heritage else {
            return Vec::new();
        };
        let mut cursor = heritage.walk();
        let extends = heritage
            .named_children(&mut cursor)
            .find(|c| c.kind() == "extends_clause");
        let Some(extends) = extends else {
            return Vec::new();
        };
        let mut cursor = extends.walk();
        let base = extends
            .named_children(&mut cursor)
            .find(|v| v.kind() != "type_arguments")
            .and_then(rightmost_name);
        base.map(|name| Supertype {
            name: text(name, self.source).to_string(),
            external: false,
        })
        .into_iter()
        .collect()
    }

    /// `class Foo extends Base implements A, B` — in JS grammar
    /// `class_heritage` wraps the superclass expression directly (JS has no
    /// `implements`); in TS grammar it wraps `extends_clause`/
    /// `implements_clause` children instead. Both shapes are handled here
    /// since either can appear depending on which grammar parsed the file.
    fn visit_class_heritage(&mut self, heritage: Node, class_id: SymbolId) {
        let mut cursor = heritage.walk();
        for child in heritage.named_children(&mut cursor) {
            match child.kind() {
                "extends_clause" => {
                    let mut c2 = child.walk();
                    for value in child.named_children(&mut c2) {
                        if value.kind() == "type_arguments" {
                            continue;
                        }
                        if let Some(name_node) = rightmost_name(value) {
                            self.push_relation(
                                class_id,
                                RelationKind::Extends,
                                text(name_node, self.source).to_string(),
                                location(value),
                            );
                        }
                    }
                }
                "implements_clause" => {
                    let mut c2 = child.walk();
                    for value in child.named_children(&mut c2) {
                        if let Some(name_node) = rightmost_name(value) {
                            self.push_relation(
                                class_id,
                                RelationKind::Implements,
                                text(name_node, self.source).to_string(),
                                location(value),
                            );
                        }
                    }
                }
                _ => {
                    if let Some(name_node) = rightmost_name(child) {
                        self.push_relation(
                            class_id,
                            RelationKind::Extends,
                            text(name_node, self.source).to_string(),
                            location(child),
                        );
                    }
                }
            }
        }
    }

    /// Keeps the value uses that name a function, class or enum declared in
    /// this file, except a use of its own name from itself or, for a type,
    /// from one of its members (`setTimeout(tick)` inside `tick`), which does
    /// not make it reachable. Those, and the bare calls
    /// naming a function, class or binding the file declares outside any
    /// type, reach this file's declaration: nothing nearer binds the name. A
    /// bare call to a local reaches this file too, with no symbol, unless
    /// the file also declares the name, which the local then shadows.
    pub(super) fn finish(mut self) -> ParsedFile {
        let functions: HashSet<String> = self
            .symbols
            .iter()
            .filter(|s| {
                s.kind == SymbolKind::Function
                    || (s.parent.is_none()
                        && matches!(s.kind, SymbolKind::Class | SymbolKind::Enum))
            })
            .map(|s| s.name.clone())
            .collect();
        // A function's own nested functions are outside any type too: their
        // parent is a function or method, never a class or interface.
        let callables: HashSet<&str> = self
            .symbols
            .iter()
            .filter(|s| matches!(s.kind, SymbolKind::Function | SymbolKind::Method))
            .map(|s| s.name.as_str())
            .collect();
        let types: HashSet<&str> = self
            .symbols
            .iter()
            .filter(|s| {
                matches!(
                    s.kind,
                    SymbolKind::Class
                        | SymbolKind::Interface
                        | SymbolKind::Enum
                        | SymbolKind::TypeAlias
                )
            })
            .map(|s| s.name.as_str())
            .collect();
        let outside_types = |parent: Option<&str>| {
            parent.is_none_or(|p| callables.contains(p) && !types.contains(p))
        };
        let file_level: HashSet<String> = self
            .symbols
            .iter()
            .filter(|s| match s.kind {
                SymbolKind::Function | SymbolKind::Class => outside_types(s.parent.as_deref()),
                // A function's local is not a file-level binding.
                SymbolKind::Constant | SymbolKind::Variable => s.parent.is_none(),
                _ => false,
            })
            .map(|s| s.name.clone())
            .collect();
        let mut same_file: Vec<(usize, bool)> = std::mem::take(&mut self.bare_calls)
            .into_iter()
            .filter(|&(i, local)| {
                self.relations
                    .get(i)
                    .is_some_and(|r| file_level.contains(&r.to_name) != local)
            })
            .collect();
        for (owner, name, loc) in std::mem::take(&mut self.value_uses) {
            let own_name = self
                .symbols
                .get(owner as usize)
                .is_some_and(|s| s.name == name || s.parent.as_deref() == Some(name.as_str()));
            // `x instanceof Marker` already recorded this use at its own arm.
            let recorded = self.relations.iter().any(|r| {
                r.from == owner
                    && r.kind == RelationKind::References
                    && r.to_name == name
                    && r.location == loc
            });
            if functions.contains(&name) && !own_name && !recorded {
                same_file.push((self.relations.len(), false));
                self.push_relation(owner, RelationKind::References, name, loc);
            }
        }
        for (owner, name, loc) in std::mem::take(&mut self.template_uses) {
            if file_level.contains(&name) {
                same_file.push((self.relations.len(), false));
                self.push_relation(owner, RelationKind::References, name, loc);
            }
        }
        // A bare call already carries its `not_field` target; a value use
        // (a bare name too) gets one here. A call to a local holds a value,
        // not a member: only a function of this file can be its target,
        // never a method of a class or an interface
        // (`function f({ onSaved }: Props) { onSaved(x) }`).
        for (relation, local) in same_file {
            let path = Some(self.path.to_string());
            match self
                .relation_targets
                .iter_mut()
                .find(|t| t.relation == relation)
            {
                Some(target) => {
                    target.path = path;
                    if local {
                        target.kind = Some(SymbolKind::Function);
                    }
                }
                None => self.relation_targets.push(RelationTarget {
                    relation,
                    path,
                    not_field: true,
                    top_level: true,
                    ..Default::default()
                }),
            }
        }
        self.join_points
            .extend(http::resolve(self.routes, &self.symbols));
        ParsedFile {
            symbols: self.symbols,
            relations: self.relations,
            relation_targets: self.relation_targets,
            symbol_details: self.details,
            join_points: self.join_points,
            entry_points: self
                .object_methods
                .into_iter()
                .map(|symbol| EntryPointHint {
                    symbol,
                    framework: "javascript".to_string(),
                    rule: "object-literal-callback".to_string(),
                    evidence: "method of an object literal; a library may call it through \
                               the object, never by name in this project"
                        .to_string(),
                    requires: None,
                })
                .chain(
                    self.ambient_functions
                        .into_iter()
                        .map(|symbol| EntryPointHint {
                            symbol,
                            framework: "typescript".to_string(),
                            rule: "ambient-declaration".to_string(),
                            evidence: "declared with no body; its code is outside this file"
                                .to_string(),
                            requires: None,
                        }),
                )
                .collect(),
            ..Default::default()
        }
    }
}

/// Whether `declaration` is in the file itself or in the block of a
/// `namespace`, `declare module` or `declare global`.
fn is_module_level(declaration: Node) -> bool {
    let mut parent = declaration.parent();
    while let Some(p) = parent {
        match p.kind() {
            "export_statement" | "ambient_declaration" => parent = p.parent(),
            "statement_block" => {
                return p.parent().is_some_and(|g| {
                    matches!(
                        g.kind(),
                        "internal_module" | "module" | "ambient_declaration"
                    )
                })
            }
            kind => return kind == "program",
        }
    }
    false
}

/// The `namespace` whose block holds `declaration` directly.
fn enclosing_namespace(declaration: Node) -> Option<Node> {
    let mut parent = declaration.parent()?;
    while matches!(parent.kind(), "export_statement" | "statement_block") {
        parent = parent.parent()?;
    }
    (parent.kind() == "internal_module").then_some(parent)
}

/// Whether the signature `node` (a function's or a class method's) is the
/// one declaration of its name: the first of its overloads, with no
/// implementation after them.
fn declares_alone(node: Node, source: &str) -> bool {
    // The statement among its siblings: `export declare function …`.
    let mut statement = node;
    while let Some(p) = statement
        .parent()
        .filter(|p| matches!(p.kind(), "export_statement" | "ambient_declaration"))
    {
        statement = p;
    }
    let same_name = |sibling: Node| {
        let mut inner = sibling;
        while matches!(inner.kind(), "export_statement" | "ambient_declaration") {
            let Some(declaration) = inner
                .child_by_field_name("declaration")
                .or_else(|| inner.named_child(0))
            else {
                break;
            };
            inner = declaration;
        }
        let name = |n: Node| n.child_by_field_name("name").map(|n| text(n, source));
        (name(inner) == name(node)).then_some(inner.kind())
    };
    let mut before = statement.prev_named_sibling();
    while let Some(comment) = before.filter(|n| n.kind() == "comment") {
        before = comment.prev_named_sibling();
    }
    if before.and_then(same_name) == Some(node.kind()) {
        return false;
    }
    let mut after = statement.next_named_sibling();
    while let Some(n) = after {
        match (n.kind(), same_name(n)) {
            ("comment", _) => {}
            (_, Some(kind)) if kind == node.kind() => {}
            (_, other) => return other.is_none(),
        }
        after = n.next_named_sibling();
    }
    true
}

/// The text between the first pair of equal quotes of `("./x")`.
fn quoted(call: &str) -> Option<&str> {
    let rest = call.trim_start().strip_prefix('(')?.trim_start();
    let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    rest[1..].split_once(quote).map(|(spec, _)| spec)
}

/// True when `node` (an identifier) declares a local instead of reading a
/// value: a parameter, a destructuring target, a `catch` parameter, a
/// declarator's or an overload signature's name, or a `for … in/of` variable.
fn is_binding(node: Node) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    let is_field = |field: &str| {
        parent
            .child_by_field_name(field)
            .is_some_and(|n| n.id() == node.id())
    };
    match parent.kind() {
        "formal_parameters" | "array_pattern" | "object_pattern" | "rest_pattern" => true,
        "required_parameter" | "optional_parameter" => is_field("pattern"),
        "assignment_pattern" => is_field("left"),
        "pair_pattern" => is_field("value"),
        "arrow_function" => is_field("parameter"),
        "catch_clause" => is_field("parameter"),
        "variable_declarator" | "function_signature" => is_field("name"),
        "for_in_statement" => is_field("left"),
        _ => false,
    }
}

/// Adds the locals `node` binds to `out`, without entering nested functions
/// or classes (their locals are their own). A declarator whose value is a
/// function (`const away = () => {}`) declares a `Function` symbol, not a
/// local that hides one.
fn collect_bindings(node: Node, source: &str, out: &mut HashSet<String>, depth: u32) {
    if depth >= MAX_TRAVERSAL_DEPTH {
        return;
    }
    match node.kind() {
        "identifier" if is_binding(node) && !declares_function(node) => {
            out.insert(text(node, source).to_string());
        }
        "shorthand_property_identifier_pattern" => {
            out.insert(text(node, source).to_string());
        }
        "arrow_function"
        | "function_expression"
        | "function_declaration"
        | "generator_function"
        | "generator_function_declaration"
        | "method_definition"
        | "class_declaration"
        | "class" => {}
        _ => mct_tree_sitter::for_each_child(node, |child| {
            collect_bindings(child, source, out, depth + 1);
        }),
    }
}

/// True for the name of `const name = () => {}` / `= function () {}`.
fn declares_function(name: Node) -> bool {
    name.parent().is_some_and(|parent| {
        parent.kind() == "variable_declarator"
            && parent
                .child_by_field_name("value")
                .is_some_and(|v| matches!(v.kind(), "arrow_function" | "function_expression"))
    })
}

/// Innermost identifier-like name of a (possibly dotted/generic/called)
/// type or value expression: `Foo` -> `Foo`, `ns.Foo` -> `Foo`,
/// `Foo<T>` -> `Foo`, `Mixin(Base)` -> `Mixin`. Used for `extends`/
/// `implements` targets and `export default <expr>`.
/// A member's name as written: an identifier, or a string's text without
/// its quotes (`'dark-blue'`). A computed or numeric name is none.
pub(crate) fn member_name<'a>(node: Node, source: &'a str) -> Option<&'a str> {
    match node.kind() {
        "property_identifier" => Some(text(node, source)),
        "string" => node
            .named_child(0)
            .filter(|f| f.kind() == "string_fragment")
            .map(|f| text(f, source)),
        _ => None,
    }
}

/// Whether `method` carries `override` and belongs to a class declaration,
/// whose `extends` the walker recorded; a class expression's methods are
/// left out, since the enclosing declaration's supertype isn't theirs.
/// Whether a method or field is declared `override` directly in the body of
/// a class declaration.
/// `get x()` / `set x()` in a class body: an accessor of the property `x`.
/// An object literal's accessor stays a function, as its methods do.
fn is_class_accessor(method: Node) -> bool {
    let in_class = method.parent().is_some_and(|p| p.kind() == "class_body");
    let mut cursor = method.walk();
    let accessor = method
        .children(&mut cursor)
        .any(|c| matches!(c.kind(), "get" | "set"));
    in_class && accessor
}

fn is_override_in_class(method: Node) -> bool {
    let in_declaration = method
        .parent()
        .and_then(|body| body.parent())
        .is_some_and(|class| {
            matches!(
                class.kind(),
                "class_declaration" | "abstract_class_declaration"
            )
        });
    let mut cursor = method.walk();
    let has_override = method
        .children(&mut cursor)
        .any(|c| c.kind() == "override_modifier");
    in_declaration && has_override
}

/// Whether `value` is `require("m")` or a member of it (`require("m").x`).
fn is_require(value: Node, source: &str) -> bool {
    match value.kind() {
        "call_expression" => value
            .child_by_field_name("function")
            .is_some_and(|f| f.kind() == "identifier" && text(f, source) == "require"),
        "member_expression" => value
            .child_by_field_name("object")
            .is_some_and(|o| is_require(o, source)),
        _ => false,
    }
}

/// Whether a constructor parameter also declares a property of the class
/// (`private store: Store`, `readonly id: string`): it carries an
/// accessibility keyword or `readonly`.
fn is_parameter_property(param: Node, source: &str) -> bool {
    let mut cursor = param.walk();
    let found = param.children(&mut cursor).any(|c| {
        matches!(c.kind(), "accessibility_modifier" | "readonly") || text(c, source) == "readonly"
    });
    found
}

/// The base expression of the class declaration around `node` (`Base` for
/// `extends Base`, `ns.Base` for `extends ns.Base<T>`). `None` inside a class expression,
/// which records no class, or for a base the source doesn't name
/// (`extends mix(A)` returns a class the parser can't know).
fn named_superclass(node: Node) -> Option<Node> {
    let mut body = node.parent();
    while let Some(n) = body {
        if n.kind() == "class_body" {
            break;
        }
        body = n.parent();
    }
    let class = body?.parent()?;
    if !matches!(
        class.kind(),
        "class_declaration" | "abstract_class_declaration"
    ) {
        return None;
    }
    let mut cursor = class.walk();
    let heritage = class
        .children(&mut cursor)
        .find(|c| c.kind() == "class_heritage")?;
    // TS wraps the base in `extends_clause`; JS's heritage holds it directly.
    let mut cursor = heritage.walk();
    let first = heritage.named_children(&mut cursor).next()?;
    let base = if first.kind() == "extends_clause" {
        let mut cursor = first.walk();
        let value = first
            .named_children(&mut cursor)
            .find(|v| v.kind() != "type_arguments")?;
        value
    } else {
        first
    };
    matches!(base.kind(), "identifier" | "member_expression").then_some(base)
}

fn rightmost_name(node: Node) -> Option<Node> {
    match node.kind() {
        "identifier"
        | "type_identifier"
        | "property_identifier"
        | "shorthand_property_identifier" => Some(node),
        "member_expression" => node
            .child_by_field_name("property")
            .and_then(rightmost_name),
        "generic_type" => node.child_by_field_name("name").and_then(rightmost_name),
        "nested_type_identifier" => node.child_by_field_name("name").and_then(rightmost_name),
        "call_expression" => node
            .child_by_field_name("function")
            .and_then(rightmost_name),
        _ => None,
    }
}
