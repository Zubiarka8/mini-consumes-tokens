//! `LanguageParser` implementation for C#, via `tree-sitter-c-sharp`.

use mct_core::{
    LanguageParser, Location, ParseError, ParsedFile, RelationKind, RelationTarget, SourceFile,
    SymbolDetail, SymbolId, SymbolKind, SymbolRecord, SymbolRelation, MAX_TRAVERSAL_DEPTH,
};
use mct_tree_sitter::{find_child, location, Supertype};
use merge::Merge;
use std::collections::HashMap;

use tree_sitter::Node;

mod aliases;
mod condition;
mod conditional;
mod details;
mod http_routes;
mod literals;
mod locals;
mod merge;
mod overload;
mod receivers;
mod tokens;

pub use tokens::CSharpTokenSource;

pub struct CSharpParser;

impl LanguageParser for CSharpParser {
    fn language_id(&self) -> &'static str {
        "csharp"
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        &["cs"]
    }

    fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError> {
        let source = file.contents.as_str();
        let mut merged = Merge::new(source);
        // One reading is all there is without a directive.
        let several = source.contains('#');
        conditional::parse_branches(source, |tree, text| {
            let root = tree.root_node();
            let by_reference = if several {
                details::by_reference(root, text)
            } else {
                HashMap::new()
            };
            merged.add(read(root, text, &file.relative_path), &by_reference)
        })
        .and_then(|readings| merged.finish(&readings))
        .map_err(|failure| ParseError::Syntax {
            path: file.relative_path.clone(),
            line: failure.line,
            message: failure.message.to_string(),
        })
    }
}

/// What one error-free tree of `source` holds.
fn read(root: Node, source: &str, relative_path: &str) -> ParsedFile {
    let module_name = module_name_for(relative_path);
    let mut walker = Walker::new(source, file_end_line(root));
    let mut module_location = location(root);
    module_location.end_line = Some(walker.file_end);
    let module_id = walker.push_symbol(module_name, SymbolKind::Module, module_location, None);
    walker.visit_children(root, module_id, None, 0);
    walker.push_type_uses(root, module_id, 0);
    let mut parsed = walker.finish();
    parsed.literals = literals::collect(root, source);
    mct_core::add_qualified_aliases(&mut parsed, "");
    parsed
}

fn module_name_for(relative_path: &str) -> String {
    relative_path
        .rsplit('/')
        .next()
        .unwrap_or(relative_path)
        .trim_end_matches(".cs")
        .to_string()
}

/// The file's last line. The root node of a file ending in a newline ends
/// at column 0 of the (empty) line after the last one.
fn file_end_line(root: Node) -> u32 {
    let end = root.end_position();
    if end.column == 0 && end.row > 0 {
        end.row as u32
    } else {
        end.row as u32 + 1
    }
}

fn text<'a>(node: Node, source: &'a str) -> &'a str {
    node.utf8_text(source.as_bytes()).unwrap_or_default()
}

struct Walker<'a> {
    source: &'a str,
    /// `using Alias = Target;` aliases this file declares: alias → target.
    aliases: HashMap<String, String>,
    /// Symbols only this file can name: its `using` aliases (issue #446).
    file_scoped: Vec<SymbolId>,
    file_end: u32,
    symbols: Vec<SymbolRecord>,
    relations: Vec<SymbolRelation>,
    relation_targets: Vec<RelationTarget>,
    details: Vec<SymbolDetail>,
    next_id: SymbolId,
    /// Declared types of the enclosing member's locals (see `receivers`).
    locals: receivers::Types,
    /// The enclosing types, innermost last: what `this` declares.
    classes: Vec<receivers::ClassScope>,
    /// The `using static NS.Type;` of this file: `(namespace, type)`.
    static_usings: Vec<(String, String)>,
    /// Bare calls of a name a `using static` may bring in: `(relation, name)`,
    /// decided in `finish` once every declaration and every `using static` of
    /// the file is known.
    static_calls: Vec<(usize, String)>,
    /// What an `override` member of each enclosing type can override,
    /// innermost last (D8).
    supertypes: Vec<Vec<Supertype>>,
    /// Classes holding the program's `static Main` (see `main_hint`).
    entry_points: Vec<mct_core::EntryPointHint>,
    /// HTTP endpoints this file declares or uses, and minimal-API routes
    /// waiting for their handler (see `http_routes`).
    join_points: Vec<mct_core::JoinPoint>,
    routes: Vec<http_routes::Route>,
    web: bool,
    refit: bool,
}

impl<'a> Walker<'a> {
    fn new(source: &'a str, file_end: u32) -> Self {
        Self {
            source,
            aliases: HashMap::new(),
            file_scoped: Vec::new(),
            file_end,
            symbols: Vec::new(),
            relations: Vec::new(),
            relation_targets: Vec::new(),
            details: Vec::new(),
            next_id: 0,
            locals: receivers::Types::new(),
            classes: Vec::new(),
            static_usings: Vec::new(),
            static_calls: Vec::new(),
            supertypes: Vec::new(),
            entry_points: Vec::new(),
            join_points: Vec::new(),
            routes: Vec::new(),
            web: http_routes::mentions_web(source),
            refit: http_routes::mentions_refit(source),
        }
    }

    /// A `references` relation for every type named in a declaration or an
    /// expression: the `type` (or `returns`) of a field, property, parameter,
    /// local, cast, `typeof`, `catch`… and the right side of `is`/`as`. It
    /// comes from the innermost symbol whose lines hold the type. The type
    /// of a `new` (already a call, unlike its type arguments), a base type
    /// (already `extends`/`implements`) and a type parameter add nothing.
    fn push_type_uses(&mut self, node: Node, module: SymbolId, depth: u32) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            return;
        }
        let typed = match node.kind() {
            "base_list" => None,
            "object_creation_expression" => {
                node.child_by_field_name("type").and_then(type_arguments)
            }
            "method_declaration" => node.child_by_field_name("returns"),
            "union_declaration" => node.child_by_field_name("cases"),
            "is_expression" | "as_expression" => node.child_by_field_name("right"),
            // `o is Marker` parses as a constant pattern: a type or a
            // constant, either way a name that is used.
            "constant_pattern" => node
                .named_child(0)
                .filter(|c| matches!(c.kind(), "identifier" | "generic_name")),
            kind if TYPED_NODES.contains(&kind) => node.child_by_field_name("type"),
            _ => None,
        };
        if let Some(ty) = typed {
            let mut names = Vec::new();
            collect_type_names(ty, &mut names, 0);
            // `o is Color.Red` reads as a type, and may be a constant of one.
            if node.kind() == "is_expression" {
                names.extend(
                    ty.child_by_field_name("qualifier")
                        .filter(|q| q.kind() == "identifier"),
                );
            }
            for name_node in names {
                let name = text(name_node, self.source);
                if is_type_parameter(name_node, name, self.source) {
                    continue;
                }
                let owner = self.enclosing_symbol(name_node, module);
                self.push_relation(
                    owner,
                    RelationKind::References,
                    name.to_string(),
                    location(name_node),
                );
            }
        }
        let mut cursor = node.walk();
        let children: Vec<Node> = node.named_children(&mut cursor).collect();
        for child in children {
            if child.kind() == "base_list" {
                continue;
            }
            self.push_type_uses(child, module, depth + 1);
        }
    }

    /// The innermost symbol (the smallest line range) holding `node`'s
    /// line, else the file's module. A member's local is never it: its
    /// member owns what its line holds.
    fn enclosing_symbol(&self, node: Node, module: SymbolId) -> SymbolId {
        let line = node.start_position().row as u32 + 1;
        self.symbols
            .iter()
            .filter(|s| s.id != module)
            .filter(|s| !(s.kind == SymbolKind::Variable && s.parent.is_some()))
            .filter(|s| {
                s.location.line <= line && line <= s.location.end_line.unwrap_or(s.location.line)
            })
            .min_by_key(|s| s.location.end_line.unwrap_or(s.location.line) - s.location.line)
            .map_or(module, |s| s.id)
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

    fn field_text(&self, node: Node, field: &str) -> String {
        node.child_by_field_name(field)
            .map(|n| text(n, self.source).to_string())
            .unwrap_or_default()
    }

    /// `owner` is the innermost enclosing symbol calls attach to (a
    /// member, a type for anything directly in its body, or the file
    /// module); `type_name` is the innermost enclosing
    /// class/interface/struct/record/enum/namespace name, used as `parent`
    /// for members declared directly inside it. Every `method_declaration`
    /// — including each overload — gets its own `SymbolRecord` row, so
    /// overloads are never collapsed.
    ///
    /// A file-scoped `namespace X;` holds the declarations after it.
    fn visit_children(&mut self, node: Node, owner: SymbolId, type_name: Option<&str>, depth: u32) {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "file_scoped_namespace_declaration" {
                let name = self.field_text(child, "name");
                let mut loc = location(child);
                loc.end_line = Some(self.file_end);
                self.push_symbol(
                    name.clone(),
                    SymbolKind::Module,
                    loc,
                    type_name.map(str::to_string),
                );
                self.visit_children(child, owner, Some(&name), depth + 1);
                continue;
            }
            self.visit(child, owner, type_name, depth + 1);
        }
    }

    fn visit(&mut self, node: Node, owner: SymbolId, type_name: Option<&str>, depth: u32) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            return;
        }
        let parent = type_name.map(str::to_string);
        match node.kind() {
            "namespace_declaration" => {
                let name = self.field_text(node, "name");
                self.push_symbol(name.clone(), SymbolKind::Module, location(node), parent);
                if let Some(body) = node.child_by_field_name("body") {
                    self.visit_children(body, owner, Some(&name), depth + 1);
                }
            }
            "class_declaration"
            | "interface_declaration"
            | "struct_declaration"
            | "record_declaration"
            | "union_declaration"
            | "enum_declaration" => {
                self.visit_type(node, type_name, depth);
            }
            "delegate_declaration" => {
                let name = self.field_text(node, "name");
                let id = self.push_symbol(name, SymbolKind::TypeAlias, location(node), parent);
                self.details
                    .push(details::method_detail(node, id, self.source));
                self.visit_attributes(node, id, type_name, depth);
            }
            "method_declaration"
            | "constructor_declaration"
            | "destructor_declaration"
            | "operator_declaration"
            | "conversion_operator_declaration" => {
                let name = match node.kind() {
                    "destructor_declaration" => format!("~{}", self.field_text(node, "name")),
                    "operator_declaration" => {
                        format!("operator {}", self.field_text(node, "operator"))
                    }
                    // `implicit operator Result<T>` → `operator Result`.
                    "conversion_operator_declaration" => {
                        let target = node
                            .child_by_field_name("type")
                            .and_then(|t| type_base_name(t, self.source))
                            .unwrap_or_else(|| self.field_text(node, "type"));
                        format!("operator {target}")
                    }
                    _ => self.field_text(node, "name"),
                };
                let id = self.push_symbol(name, SymbolKind::Method, location(node), parent);
                self.details
                    .push(details::method_detail(node, id, self.source));
                if self.web && node.kind() == "method_declaration" {
                    self.join_points
                        .extend(http_routes::declarations(node, self.source, id));
                }
                if self.refit && node.kind() == "method_declaration" {
                    self.join_points
                        .extend(http_routes::refit_use(node, self.source, id));
                }
                if node.kind() == "method_declaration" && has_override_modifier(node, self.source) {
                    if let Some(name_node) = node.child_by_field_name("name") {
                        let supertypes = self.supertypes.last().cloned().unwrap_or_default();
                        mct_tree_sitter::push_overrides(
                            &mut self.relations,
                            &mut self.relation_targets,
                            id,
                            text(name_node, self.source),
                            location(name_node),
                            &supertypes,
                            &OBJECT_METHODS,
                        );
                    }
                }
                self.visit_callable(node, id, type_name, depth);
            }
            // A local function (in a method body or among top-level
            // statements) is a plain function with no owning type; its
            // Local lambda bindings own their calls, like local functions.
            // A top-level statement's locals are the program's variables.
            "local_declaration_statement" if has_named_lambda(node) || is_top_level(node) => {
                self.visit_local_declaration(node, owner, type_name, depth);
            }
            // A local function belongs to its enclosing callable.
            "local_function_statement" => {
                let name = self.field_text(node, "name");
                let enclosing = self
                    .symbols
                    .iter()
                    .find(|s| s.id == owner)
                    .filter(|s| matches!(s.kind, SymbolKind::Method | SymbolKind::Function))
                    .map(|s| s.name.clone());
                let id = self.push_symbol(name, SymbolKind::Function, location(node), enclosing);
                self.details
                    .push(details::method_detail(node, id, self.source));
                self.visit_callable(node, id, None, depth);
            }
            // A property (`Name { get; set; }`) is ONE symbol, not two —
            // the accessors are walked into using the property's own id as
            // owner, so a custom getter/setter's calls attach to the
            // property, and get/set are never indexed as separate
            // unrelated methods. Same for an indexer (named `this`) and an
            // event with `add`/`remove` accessors. An expression body
            // (`=> …`) or initializer (`= …`) is the `value` field.
            "property_declaration" | "indexer_declaration" | "event_declaration" => {
                let name = if node.kind() == "indexer_declaration" {
                    "this".to_string()
                } else {
                    self.field_text(node, "name")
                };
                let name_location = node
                    .child_by_field_name("name")
                    .map_or_else(|| location(node), location);
                let id = self.push_symbol(name.clone(), SymbolKind::Field, location(node), parent);
                self.details
                    .push(details::member_detail(node, id, self.source));
                if has_override_modifier(node, self.source) {
                    let supertypes = self.supertypes.last().cloned().unwrap_or_default();
                    mct_tree_sitter::push_property_overrides(
                        &mut self.relations,
                        &mut self.relation_targets,
                        id,
                        &name,
                        name_location,
                        &supertypes,
                    );
                }
                self.visit_attributes(node, id, type_name, depth);
                if let Some(params) = node.child_by_field_name("parameters") {
                    self.visit_children(params, id, type_name, depth + 1);
                }
                if let Some(accessors) = node.child_by_field_name("accessors") {
                    let mut cursor = accessors.walk();
                    for accessor in accessors.children(&mut cursor) {
                        if let Some(body) = accessor.child_by_field_name("body") {
                            self.visit_children(body, id, type_name, depth + 1);
                        }
                    }
                }
                if let Some(value) = node.child_by_field_name("value") {
                    self.visit(value, id, type_name, depth + 1);
                }
            }
            // One field symbol per declarator (`int a, b;`); an
            // initializer's calls attach to its field.
            "field_declaration" | "event_field_declaration" => {
                if let Some(variable_declaration) = find_child(node, "variable_declaration") {
                    let mut cursor = variable_declaration.walk();
                    let declarators: Vec<Node> = variable_declaration
                        .children(&mut cursor)
                        .filter(|n| n.kind() == "variable_declarator")
                        .collect();
                    for declarator in declarators {
                        let Some(name_node) = declarator.child_by_field_name("name") else {
                            continue;
                        };
                        let kind = if node.kind() == "field_declaration"
                            && has_modifier(node, self.source, "const")
                        {
                            SymbolKind::Constant
                        } else {
                            SymbolKind::Field
                        };
                        let id = self.push_symbol(
                            text(name_node, self.source).to_string(),
                            kind,
                            location(declarator),
                            parent.clone(),
                        );

                        self.details
                            .push(details::field_detail(node, declarator, id, self.source));
                        // A field-like `override event` (a plain field
                        // can't be `override`).
                        if node.kind() == "event_field_declaration"
                            && has_override_modifier(node, self.source)
                        {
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
                        self.visit_attributes(node, id, type_name, depth);
                        let mut cursor = declarator.walk();
                        for child in declarator.named_children(&mut cursor) {
                            if child.id() != name_node.id() {
                                self.visit(child, id, type_name, depth + 1);
                            }
                        }
                    }
                }
            }
            "using_directive" => {
                self.record_static_using(node);
                self.record_using_alias(node, type_name);
                self.push_namespace_import(owner, node);
                // `using Alias = A.B;` names no imported `Alias`: only the
                // namespace import above records it.
                let path = node
                    .named_child(0)
                    .filter(|_| aliases::alias_parts(node).is_none());
                if let Some(path) = path {
                    if let Some(last) = last_identifier(path) {
                        self.push_relation(
                            owner,
                            RelationKind::Imports,
                            text(last, self.source).to_string(),
                            location(node),
                        );
                    }
                }
            }
            // `[Name(args)]` refers to the class `NameAttribute` (C#
            // resolves the suffixed name first), so that is the target;
            // calls in the arguments attach to the attributed symbol.
            "attribute" => {
                if let Some(name) = node
                    .child_by_field_name("name")
                    .and_then(|n| type_base_name(n, self.source))
                {
                    let target = if name.ends_with("Attribute") {
                        name
                    } else {
                        format!("{name}Attribute")
                    };
                    self.push_relation(owner, RelationKind::References, target, location(node));
                }
                if let Some(args) = find_child(node, "attribute_argument_list") {
                    self.visit_children(args, owner, type_name, depth + 1);
                }
            }
            // `extension(Helper h) { … }`: `h` is in scope in every member.
            "extension_declaration" => {
                let outer_locals = self.locals.clone();
                if let Some(receiver) = find_child(node, "receiver_parameter") {
                    receivers::locals(receiver, self.source, &mut self.locals, depth + 1);
                    if let Some(name) = receiver.child_by_field_name("name") {
                        self.push_symbol(
                            text(name, self.source).to_string(),
                            SymbolKind::Variable,
                            location(name),
                            parent,
                        );
                    }
                }
                self.visit_children(node, owner, type_name, depth + 1);
                self.locals = outer_locals;
            }
            "invocation_expression" => {
                if let Some(function) = node.child_by_field_name("function") {
                    if self.web {
                        self.join_points.extend(http_routes::use_of(
                            node,
                            function,
                            owner,
                            self.source,
                        ));
                        self.routes
                            .extend(http_routes::route_of(node, function, self.source));
                    }
                    if let Some(name_node) = callee_identifier(function) {
                        let name = text(name_node, self.source);
                        // `nameof(x)` is an operator, not a call: the compiler
                        // resolves `x`, so it is a use of what it names.
                        if name == "nameof" && function.kind() == "identifier" {
                            let named = node
                                .child_by_field_name("arguments")
                                .and_then(|a| a.named_child(0))
                                .and_then(|a| a.named_child(0))
                                .and_then(callee_identifier);
                            if let Some(named) = named {
                                self.push_relation(
                                    owner,
                                    RelationKind::References,
                                    text(named, self.source).to_string(),
                                    location(named),
                                );
                            }
                        } else {
                            if function.kind() == "identifier"
                                && !self.static_usings.is_empty()
                                && !self.classes.is_empty()
                                && self.classes.iter().all(|c| {
                                    !c.opaque
                                        && !c.methods.contains(name)
                                        && !c.fields.contains_key(name)
                                })
                                && !self.locals.contains_key(name)
                                && !declares_local_function(node, name, self.source)
                            {
                                self.static_calls
                                    .push((self.relations.len(), name.to_string()));
                            }
                            let type_qualifier = self.push_receiver(function, name);
                            // location(name_node), not location(node): a
                            // chained call (`a.F(x).F(y)`) has its outer and
                            // inner invocation_expression both start at `a`,
                            // which would make two same-named chained calls
                            // collide into one indistinguishable row.
                            self.push_relation(
                                owner,
                                RelationKind::Calls,
                                name.to_string(),
                                location(name_node),
                            );
                            if let Some(qualifier) = type_qualifier {
                                self.push_type_qualifier(owner, qualifier);
                            }
                        }
                    }
                    self.visit(function, owner, type_name, depth + 1);
                }
                if let Some(arguments) = node.child_by_field_name("arguments") {
                    self.visit_children(arguments, owner, type_name, depth + 1);
                }
            }
            // `new T(…)` calls T's constructor: recorded as a call to the
            // type's bare name, as `T(…)` is in languages without `new`.
            // A type is never a field, so a same-named field is no target.
            "object_creation_expression" => {
                if let Some(type_node) = node.child_by_field_name("type") {
                    // `new Alias()` constructs the alias's target; only a
                    // bare name can be an alias (`new M.Money()` is not).
                    let aliased = (type_node.kind() == "identifier")
                        .then(|| self.alias_target(text(type_node, self.source)))
                        .flatten()
                        .map(str::to_string);
                    let external = aliased.as_deref().is_some_and(is_framework_name);
                    let name = aliased
                        .map(|target| base_of(&target).to_string())
                        .or_else(|| type_base_name(type_node, self.source));
                    if let Some(name) = name {
                        self.relation_targets.push(RelationTarget {
                            relation: self.relations.len(),
                            not_field: true,
                            external,
                            ..Default::default()
                        });
                        self.push_relation(owner, RelationKind::Calls, name, location(type_node));
                    }
                }
                self.visit_children(node, owner, type_name, depth + 1);
            }
            _ => self.visit_children(node, owner, type_name, depth + 1),
        }
    }

    /// A class, interface, struct, record (`record struct` is a Struct)
    /// or enum: the symbol, its attributes, base list, primary-constructor
    /// parameters and body. Members hang off `name`; anything else in the
    /// body (and a primary constructor's defaults) attaches to the type.
    fn visit_type(&mut self, node: Node, type_name: Option<&str>, depth: u32) {
        let kind = match node.kind() {
            "class_declaration" => SymbolKind::Class,
            "interface_declaration" => SymbolKind::Interface,
            // A `union` is compiled to a struct.
            "struct_declaration" | "union_declaration" => SymbolKind::Struct,
            "enum_declaration" => SymbolKind::Enum,
            _ if find_child(node, "struct").is_some() => SymbolKind::Struct,
            _ => SymbolKind::Class,
        };
        let name = self.field_text(node, "name");
        let id = self.push_symbol(
            name.clone(),
            kind,
            location(node),
            type_name.map(str::to_string),
        );
        self.details
            .push(details::type_detail(node, id, self.source));
        if let Some(hint) = main_hint(node, id, kind, self.source) {
            self.entry_points.push(hint);
        }
        self.visit_attributes(node, id, type_name, depth);
        if kind != SymbolKind::Enum {
            if let Some(base_list) = find_child(node, "base_list") {
                self.visit_base_list(base_list, id, kind, type_name, depth);
            }
        }
        if let Some(params) = find_child(node, "parameter_list") {
            if node.kind() == "record_declaration" {
                self.push_positional_properties(node, params, &name);
            }
            self.visit_children(params, id, Some(&name), depth + 1);
        }
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        self.classes
            .push(receivers::class_scope(&name, node, self.source));
        self.supertypes
            .push(override_supertypes(node, kind, self.source));
        let outer_locals = std::mem::take(&mut self.locals);
        if kind == SymbolKind::Enum {
            let mut cursor = body.walk();
            for member in body.named_children(&mut cursor) {
                if member.kind() == "enum_member_declaration" {
                    let member_name = self.field_text(member, "name");
                    self.push_symbol(
                        member_name,
                        SymbolKind::Constant,
                        location(member),
                        Some(name.clone()),
                    );
                }
            }
        } else {
            self.visit_children(body, id, Some(&name), depth + 1);
        }
        self.locals = outer_locals;
        self.classes.pop();
        self.supertypes.pop();
    }

    /// A record's positional parameters (`record Point(int X)`): each is a
    /// public property the compiler generates, so a `Field` of the record,
    /// unless the body declares a member of that name, which replaces it.
    /// A class or struct primary-constructor parameter is no member.
    fn push_positional_properties(&mut self, record: Node, params: Node, record_name: &str) {
        let declared = record
            .child_by_field_name("body")
            .map(|body| member_names(body, self.source))
            .unwrap_or_default();
        let mut cursor = params.walk();
        let parameters: Vec<Node> = params
            .named_children(&mut cursor)
            .filter(|p| p.kind() == "parameter")
            .collect();
        for param in parameters {
            let Some(name_node) = param.child_by_field_name("name") else {
                continue;
            };
            let name = text(name_node, self.source).to_string();
            if declared.contains(&name) {
                continue;
            }
            let id = self.push_symbol(
                name,
                SymbolKind::Field,
                location(param),
                Some(record_name.to_string()),
            );
            self.details
                .push(details::positional_property_detail(param, id, self.source));
        }
    }

    /// `base_list` is unified in this grammar — C# doesn't syntactically
    /// distinguish "extends" from "implements", both are one
    /// comma-separated list after `:`. Heuristic (AST-only, no type
    /// resolution): an interface's bases are all Extends, a struct's all
    /// Implements; for a class or record the base class, when present, must
    /// come first, so entry 0 is Extends unless it is named like an
    /// interface (`IFoo`, the .NET convention), and the rest are
    /// Implements. Targets are bare names (`Entity<Sku>` → `Entity`,
    /// `System.Exception` → `Exception`) so they match the definition.
    fn visit_base_list(
        &mut self,
        base_list: Node,
        id: SymbolId,
        kind: SymbolKind,
        type_name: Option<&str>,
        depth: u32,
    ) {
        let mut cursor = base_list.walk();
        let entries: Vec<Node> = base_list.named_children(&mut cursor).collect();
        let mut first = true;
        for entry in entries {
            let type_node = match entry.kind() {
                // `: Base(x, y)` after a primary constructor.
                "primary_constructor_base_type" | "argument_list" => {
                    if let Some(args) = find_child(entry, "argument_list")
                        .or((entry.kind() == "argument_list").then_some(entry))
                    {
                        self.visit_children(args, id, type_name, depth + 1);
                    }
                    entry.child_by_field_name("type")
                }
                _ => Some(entry),
            };
            let Some(type_node) = type_node else {
                continue;
            };
            let Some(base) = type_base_name(type_node, self.source) else {
                continue;
            };
            let relation_kind = match kind {
                SymbolKind::Interface => RelationKind::Extends,
                SymbolKind::Struct => RelationKind::Implements,
                _ if first && !looks_like_interface(&base) => RelationKind::Extends,
                _ => RelationKind::Implements,
            };
            first = false;
            // An `Extends` entry is a base class; every other entry is an
            // interface. Neither is a constructor spelled like it.
            let target_kind = match relation_kind {
                RelationKind::Extends if kind != SymbolKind::Interface => SymbolKind::Class,
                _ => SymbolKind::Interface,
            };
            self.relation_targets.push(RelationTarget {
                relation: self.relations.len(),
                kind: Some(target_kind),
                ..Default::default()
            });
            self.push_relation(id, relation_kind, base, location(type_node));
        }
    }

    /// Attributes, parameters and body of a method-like member.
    ///
    /// Its locals' declared types are known while its body is walked; a
    /// local function also sees the enclosing member's.
    fn visit_local_declaration(
        &mut self,
        node: Node,
        owner: SymbolId,
        type_name: Option<&str>,
        depth: u32,
    ) {
        let Some(variables) = find_child(node, "variable_declaration") else {
            return;
        };
        let mut cursor = variables.walk();
        for part in variables.named_children(&mut cursor) {
            let lambda = (part.kind() == "variable_declarator")
                .then(|| bound_lambda(part))
                .flatten();
            let (Some(lambda), Some(name)) = (lambda, part.child_by_field_name("name")) else {
                if part.kind() == "variable_declarator" && is_top_level(node) {
                    self.push_top_level_variable(node, part);
                }
                self.visit(part, owner, type_name, depth + 1);
                continue;
            };
            let id = self.push_symbol(
                text(name, self.source).to_string(),
                SymbolKind::Function,
                location(part),
                None,
            );
            self.details
                .push(details::lambda_detail(part, lambda, id, self.source));
            self.visit_callable(lambda, id, type_name, depth + 1);
        }
    }

    /// A top-level statement's `var x = …;` is a `Variable` and its `const
    /// int X = …;` a `Constant`, with no parent. Its initializer's calls
    /// stay the program's (the file module's), as every top-level call is.
    fn push_top_level_variable(&mut self, statement: Node, declarator: Node) {
        let Some(name) = declarator.child_by_field_name("name") else {
            return;
        };
        let kind = if has_modifier(statement, self.source, "const") {
            SymbolKind::Constant
        } else {
            SymbolKind::Variable
        };
        self.push_symbol(
            text(name, self.source).to_string(),
            kind,
            location(declarator),
            None,
        );
    }

    fn visit_callable(&mut self, node: Node, id: SymbolId, type_name: Option<&str>, depth: u32) {
        let mut locals = self.locals.clone();
        let mut cursor = node.walk();
        for part in node.named_children(&mut cursor) {
            receivers::locals(part, self.source, &mut locals, depth + 1);
        }
        let outer_locals = std::mem::replace(&mut self.locals, locals);
        self.visit_callable_parts(node, id, type_name, depth);
        self.locals = outer_locals;
    }

    fn visit_callable_parts(
        &mut self,
        node: Node,
        id: SymbolId,
        type_name: Option<&str>,
        depth: u32,
    ) {
        self.visit_attributes(node, id, type_name, depth);
        // A lambda or anonymous method may write no parameter list node
        // (`x => …`); its parameters still precede its body.
        let params: Vec<Node> = match node.child_by_field_name("parameters") {
            Some(list) => vec![list],
            None if matches!(
                node.kind(),
                "lambda_expression" | "anonymous_method_expression"
            ) =>
            {
                vec![node]
            }
            None => Vec::new(),
        };
        mct_tree_sitter::push_parameters(
            &mut self.symbols,
            &mut self.next_id,
            &self.details,
            &params,
            self.source,
            id,
        );
        if let Some(params) = node.child_by_field_name("parameters") {
            self.visit_children(params, id, type_name, depth + 1);
        }
        // A constructor's `: base(…)` / `: this(…)` initializer calls a
        // constructor of the enclosing type or of its base class.
        if let Some(init) = find_child(node, "constructor_initializer") {
            self.push_initializer_call(node, init, id, type_name);
            self.visit_children(init, id, type_name, depth + 1);
        }
        let body = node.child_by_field_name("body").or_else(|| {
            (node.kind() == "anonymous_method_expression")
                .then(|| find_child(node, "block"))
                .flatten()
        });
        if let Some(body) = body {
            mct_tree_sitter::push_locals(
                &mut self.symbols,
                &mut self.next_id,
                body,
                self.source,
                &locals::GRAMMAR,
                id,
                &Default::default(),
            );
            self.visit_children(body, id, type_name, depth + 1);
        }
    }

    /// `: this(…)` → the enclosing type's constructor; `: base(…)` → a
    /// constructor declared in the base list's first entry (C# requires the
    /// base class first; an interface there has no constructor to match),
    /// or `object`'s, external, with no base list.
    fn push_initializer_call(
        &mut self,
        constructor: Node,
        init: Node,
        id: SymbolId,
        type_name: Option<&str>,
    ) {
        let mut cursor = init.walk();
        let keyword = init
            .children(&mut cursor)
            .find(|c| matches!(c.kind(), "this" | "base"))
            .map(|c| c.kind());
        let target = match keyword {
            Some("this") => type_name.map(str::to_string),
            Some("base") => {
                let Some(declaration) = constructor.parent().and_then(|list| list.parent()) else {
                    return;
                };
                match find_child(declaration, "base_list") {
                    Some(list) => {
                        let mut cursor = list.walk();
                        let first = list.named_children(&mut cursor).next();
                        let type_node = match first {
                            Some(e) if e.kind() == "primary_constructor_base_type" => {
                                e.child_by_field_name("type")
                            }
                            other => other,
                        };
                        type_node.and_then(|t| type_base_name(t, self.source))
                    }
                    None => {
                        self.relation_targets.push(RelationTarget {
                            relation: self.relations.len(),
                            external: true,
                            ..Default::default()
                        });
                        self.push_relation(
                            id,
                            RelationKind::Calls,
                            "object".into(),
                            location(init),
                        );
                        return;
                    }
                }
            }
            _ => None,
        };
        let Some(name) = target else { return };
        self.relation_targets.push(RelationTarget {
            relation: self.relations.len(),
            qualifier: Some(name.clone()),
            kind: Some(SymbolKind::Method),
            ..Default::default()
        });
        self.push_relation(id, RelationKind::Calls, name, location(init));
    }

    fn visit_attributes(&mut self, node: Node, id: SymbolId, type_name: Option<&str>, depth: u32) {
        let mut cursor = node.walk();
        let lists: Vec<Node> = node
            .children(&mut cursor)
            .filter(|n| n.kind() == "attribute_list")
            .collect();
        for list in lists {
            self.visit_children(list, id, type_name, depth + 1);
        }
    }

    /// The receiver evidence of the call `function` names `method` on: its
    /// receiver's declared type as the qualifier, or a member call when that
    /// type is not proven. A bare call, `base.M()`, `this.M()` on a method
    /// the class does not declare (it may be inherited) and a lowercase name
    /// that is no local or field (a namespace) record nothing.
    ///
    /// Returns the receiver when it is a capitalized name that is no local
    /// or field (`Helpers.F()`): a type the call also uses.
    fn push_receiver<'t>(&mut self, function: Node<'t>, method: &str) -> Option<Node<'t>> {
        let receiver = match function.kind() {
            "member_access_expression" => function.child_by_field_name("expression"),
            "member_binding_expression" => null_conditional_receiver(function),
            _ => return None,
        };
        let mut type_qualifier = None;
        let class = self.classes.last();
        let typed = |ty: Option<String>| {
            let member = ty.is_none();
            (ty, member)
        };
        let (qualifier, member) = match receiver.map(|r| (r, r.kind())) {
            Some((_, "this")) => match class {
                Some(class) if class.methods.contains(method) => (Some(class.name.clone()), false),
                _ => return None,
            },
            Some((_, "base")) => return None,
            Some((r, "identifier")) => {
                let name = text(r, self.source);
                match self
                    .locals
                    .get(name)
                    .or_else(|| class.and_then(|c| c.fields.get(name)))
                {
                    Some(ty) => typed(ty.clone()),
                    // `Alias.M()`: the alias names its target type.
                    None if self.alias_target(name).is_some() => {
                        type_qualifier = Some(r);
                        (
                            self.alias_target(name).map(|t| base_of(t).to_string()),
                            false,
                        )
                    }
                    None if name.starts_with(char::is_uppercase) => {
                        type_qualifier = Some(r);
                        (Some(name.to_string()), false)
                    }
                    None => return None,
                }
            }
            // `System.Console.M()`: a fully qualified name of the framework
            // is the BCL's, never a same-named method of the repository.
            Some((r, "member_access_expression" | "alias_qualified_name"))
                if is_qualified_framework_path(text(r, self.source)) =>
            {
                self.relation_targets.push(RelationTarget {
                    relation: self.relations.len(),
                    external: true,
                    ..Default::default()
                });
                return None;
            }
            // `this.f.M()`: the field's declared type.
            Some((r, "member_access_expression"))
                if r.child_by_field_name("expression")
                    .is_some_and(|e| e.kind() == "this") =>
            {
                let field = r.child_by_field_name("name").map(|n| text(n, self.source));
                typed(
                    field
                        .and_then(|f| class.and_then(|c| c.fields.get(f)))
                        .cloned()
                        .flatten(),
                )
            }
            Some((r, "object_creation_expression")) => {
                typed(receivers::constructed(r, self.source))
            }
            Some((r, "predefined_type" | "generic_name")) => {
                typed(receivers::named_type(r, self.source))
            }
            _ => (None, true),
        };
        self.relation_targets.push(RelationTarget {
            relation: self.relations.len(),
            qualifier,
            member,
            ..Default::default()
        });
        type_qualifier
    }

    /// `references` the type a static call names (`Helpers` in
    /// `Helpers.F()`). `static` is a class-only modifier, so only a `class`
    /// is its target, never a method or field named like it.
    fn push_type_qualifier(&mut self, owner: SymbolId, qualifier: Node) {
        // `Alias.M()` uses the alias's target (`JsonSerializer`).
        let aliased = self
            .alias_target(text(qualifier, self.source))
            .map(str::to_string);
        let external = aliased.as_deref().is_some_and(is_framework_name);
        let name = aliased.map_or_else(
            || text(qualifier, self.source).to_string(),
            |target| base_of(&target).to_string(),
        );
        let relation = self.relations.len();
        self.push_relation(owner, RelationKind::References, name, location(qualifier));
        self.relation_targets.push(RelationTarget {
            relation,
            external,
            kind: Some(SymbolKind::Class),
            ..Default::default()
        });
    }

    /// `using static NS.Type;` (not an alias): the type and its namespace.
    fn record_static_using(&mut self, node: Node) {
        let mut cursor = node.walk();
        if !node.children(&mut cursor).any(|c| c.kind() == "static") {
            return;
        }
        let mut cursor = node.walk();
        let Some(path) = node
            .named_children(&mut cursor)
            .last()
            .filter(|path| aliases::is_name(*path))
        else {
            return;
        };
        let name: String = text(path, self.source).split_whitespace().collect();
        if name.contains('<') {
            return;
        }
        if let Some((namespace, ty)) = name.rsplit_once('.') {
            self.static_usings
                .push((namespace.to_string(), ty.to_string()));
        }
    }

    fn finish(mut self) -> ParsedFile {
        self.join_points.extend(http_routes::resolve(
            std::mem::take(&mut self.routes),
            &self.symbols,
        ));
        // A bare call reaches the one type a lone `using static` names (or
        // the framework), unless the file declares a method of that name:
        // with several `using static` the type is unknown, and a class with
        // a base list or a `partial` one was left out when the call was seen.
        if let [(namespace, ty)] = self.static_usings.as_slice() {
            let (namespace, ty) = (namespace.clone(), ty.clone());
            for (relation, name) in std::mem::take(&mut self.static_calls) {
                let declared = self.symbols.iter().any(|s| {
                    s.name == name && matches!(s.kind, SymbolKind::Method | SymbolKind::Function)
                });
                if declared || self.relation_targets.iter().any(|t| t.relation == relation) {
                    continue;
                }
                self.relation_targets
                    .push(if is_framework_name(&namespace) {
                        RelationTarget {
                            relation,
                            external: true,
                            ..Default::default()
                        }
                    } else {
                        RelationTarget {
                            relation,
                            qualifier: Some(ty.clone()),
                            target_module: Some(namespace.clone()),
                            kind: Some(SymbolKind::Method),
                            ..Default::default()
                        }
                    });
            }
        }
        ParsedFile {
            symbols: self.symbols,
            relations: self.relations,
            relation_targets: self.relation_targets,
            symbol_details: self.details,
            join_points: self.join_points,
            entry_points: self.entry_points,
            file_scoped: self.file_scoped,
            ..Default::default()
        }
    }

    /// `using A.B;` depends on the namespace `A.B`, which is not a file: the
    /// `Imports` relation targets the `Module` symbols named `A.B` that every
    /// file declaring that namespace holds, so it resolves only when a
    /// single file declares it (otherwise it is ambiguous over those
    /// files). `System`/`Microsoft` namespaces are the BCL and external.
    /// A `using static` names a type, not a namespace, and records nothing.
    fn push_namespace_import(&mut self, owner: SymbolId, node: Node) {
        let mut cursor = node.walk();
        if node.children(&mut cursor).any(|c| c.kind() == "static") {
            return;
        }
        // `using Alias = A.B;` names its target last.
        let mut cursor = node.walk();
        let Some(path) = node
            .named_children(&mut cursor)
            .last()
            .filter(|path| aliases::is_name(*path))
        else {
            return;
        };
        let name: String = text(path, self.source).split_whitespace().collect();
        // A generic type alias (`using L = List<string>;`) is no namespace.
        if name.is_empty() || name.contains('<') {
            return;
        }
        let external = is_framework_name(&name);
        let relation = self.relations.len();
        self.push_relation(owner, RelationKind::Imports, name, location(node));
        self.relation_targets.push(RelationTarget {
            relation,
            kind: Some(SymbolKind::Module),
            external,
            ..Default::default()
        });
    }
}

/// Whether a local function called `name` is declared in the member that
/// contains `node` (a bare call of it is the local function, never a
/// `using static` member).
fn declares_local_function(node: Node, name: &str, source: &str) -> bool {
    let mut member = node;
    while let Some(parent) = member.parent() {
        if parent.kind() == "declaration_list" {
            break;
        }
        member = parent;
    }
    fn found(node: Node, name: &str, source: &str, depth: u32) -> bool {
        if depth >= mct_core::MAX_TRAVERSAL_DEPTH {
            return false;
        }
        if node.kind() == "local_function_statement"
            && node
                .child_by_field_name("name")
                .is_some_and(|n| text(n, source) == name)
        {
            return true;
        }
        let mut cursor = node.walk();
        let any = node
            .named_children(&mut cursor)
            .any(|child| found(child, name, source, depth + 1));
        any
    }
    found(member, name, source, 0)
}

/// The method/member name being invoked: a bare `identifier`, a generic
/// method's name (`Render<T>(…)` → `Render`), or the `name` of a
/// `member_access_expression` (`receiver.Name(...)`) or of the
/// `member_binding_expression` in a null-conditional call (`x?.Name(…)`).
fn callee_identifier(function: Node) -> Option<Node> {
    match function.kind() {
        "identifier" => Some(function),
        "generic_name" => find_child(function, "identifier"),
        "member_access_expression" | "member_binding_expression" => function
            .child_by_field_name("name")
            .and_then(callee_identifier),
        _ => None,
    }
}

/// `x` for the `.M` of `x?.M()`, which the grammar nests as `x ?(.M())`: the
/// condition of the innermost `?` that has the binding on its right.
fn null_conditional_receiver(binding: Node) -> Option<Node> {
    let mut child = binding;
    while let Some(parent) = child.parent() {
        if parent.kind() == "conditional_access_expression" {
            let condition = parent.child_by_field_name("condition")?;
            if condition != child {
                return Some(condition);
            }
        }
        child = parent;
    }
    None
}

/// A type reference's bare name: `Foo`, `Foo<T>` → `Foo`, `A.B.Foo` →
/// `Foo`, `global::Foo` → `Foo`. `None` for predefined, tuple, array and
/// other types that have no single declared name.
pub(crate) fn type_base_name(node: Node, source: &str) -> Option<String> {
    match node.kind() {
        "identifier" => Some(text(node, source).to_string()),
        "generic_name" => find_child(node, "identifier").map(|n| text(n, source).to_string()),
        "qualified_name" | "alias_qualified_name" => node
            .child_by_field_name("name")
            .and_then(|n| type_base_name(n, source)),
        _ => None,
    }
}

/// Names of the properties and fields `body` declares directly.
fn member_names(body: Node, source: &str) -> std::collections::HashSet<String> {
    let mut names = std::collections::HashSet::new();
    let mut cursor = body.walk();
    for member in body.named_children(&mut cursor) {
        match member.kind() {
            "property_declaration" => {
                if let Some(name) = member.child_by_field_name("name") {
                    names.insert(text(name, source).to_string());
                }
            }
            "field_declaration" => {
                if let Some(variables) = find_child(member, "variable_declaration") {
                    let mut inner = variables.walk();
                    for declarator in variables.named_children(&mut inner) {
                        if let Some(name) = declarator.child_by_field_name("name") {
                            names.insert(text(name, source).to_string());
                        }
                    }
                }
            }
            _ => {}
        }
    }
    names
}

/// `IFoo`: an `I`, an upper-case letter, then a lower-case one — the .NET
/// naming convention for interfaces (`IO` or `ID` alone don't match).
/// The methods of `System.Object` a subclass can override.
const OBJECT_METHODS: [&str; 3] = ["Equals", "GetHashCode", "ToString"];

/// What an `override` method of `node` can override: the base class, which
/// C# requires first in the base list. A struct has no base class, only
/// the root `ValueType`; a class with no base list has `object`. When the
/// first entry is named like an interface (`IShape`), the syntax can't
/// tell whether it is the base class, so it and `object` are both
/// candidates. An interface or enum overrides nothing.
fn override_supertypes(node: Node, kind: SymbolKind, source: &str) -> Vec<Supertype> {
    let root = |name: &str| Supertype {
        name: name.to_string(),
        external: true,
    };
    match kind {
        SymbolKind::Interface | SymbolKind::Enum => return Vec::new(),
        SymbolKind::Struct => return vec![root("ValueType")],
        _ => {}
    }
    let first = find_child(node, "base_list").and_then(|list| {
        let mut cursor = list.walk();
        let entry = list.named_children(&mut cursor).next()?;
        let type_node = if entry.kind() == "primary_constructor_base_type" {
            entry.child_by_field_name("type")?
        } else {
            entry
        };
        type_base_name(type_node, source)
    });
    match first {
        Some(base) if looks_like_interface(&base) => vec![
            Supertype {
                name: base,
                external: false,
            },
            root("object"),
        ],
        Some(base) => vec![Supertype {
            name: base,
            external: false,
        }],
        None => vec![root("object")],
    }
}

/// Whether `declaration`'s modifiers include `override`.
fn has_override_modifier(declaration: Node, source: &str) -> bool {
    has_modifier(declaration, source, "override")
}

fn has_modifier(declaration: Node, source: &str, modifier: &str) -> bool {
    let mut cursor = declaration.walk();
    let found = declaration
        .children(&mut cursor)
        .any(|c| c.kind() == "modifier" && text(c, source) == modifier);
    found
}

fn looks_like_interface(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next() == Some('I')
        && chars.next().is_some_and(char::is_uppercase)
        && chars.next().is_some_and(char::is_lowercase)
}

/// Last identifier in a `using` path: the bare name, or a `qualified_name`'s
/// `name` field (`using System.Math;` → `Math`).
fn last_identifier(node: Node) -> Option<Node> {
    match node.kind() {
        "identifier" => Some(node),
        "qualified_name" => node.child_by_field_name("name").and_then(last_identifier),
        _ => None,
    }
}

/// Declarations and expressions whose `type` field names a type.
const TYPED_NODES: [&str; 21] = [
    "variable_declaration",
    "parameter",
    "receiver_parameter",
    "property_declaration",
    "indexer_declaration",
    "event_declaration",
    "delegate_declaration",
    "operator_declaration",
    "conversion_operator_declaration",
    "local_function_statement",
    "cast_expression",
    "typeof_expression",
    "sizeof_expression",
    "default_expression",
    "catch_declaration",
    "declaration_pattern",
    "type_pattern",
    "recursive_pattern",
    "foreach_statement",
    "type_parameter_constraint",
    "declaration_expression",
];

/// The identifiers a type names: `Row` in `List<Row>?`, `Money` in
/// `a.b.Money` (its last segment). Built-in keywords are no identifiers.
fn collect_type_names<'a>(node: Node<'a>, out: &mut Vec<Node<'a>>, depth: u32) {
    if depth >= MAX_TRAVERSAL_DEPTH {
        return;
    }
    match node.kind() {
        "identifier" => out.push(node),
        "qualified_name" => {
            if let Some(name) = node.child_by_field_name("name") {
                collect_type_names(name, out, depth + 1);
            }
        }
        "generic_name" => {
            let mut cursor = node.walk();
            let children: Vec<Node> = node.named_children(&mut cursor).collect();
            for child in children {
                collect_type_names(child, out, depth + 1);
            }
        }
        // Not the name of the element: `(Row First, int)` names `Row`.
        "tuple_element" => {
            if let Some(ty) = node.child_by_field_name("type") {
                collect_type_names(ty, out, depth + 1);
            }
        }
        "type_argument_list" | "nullable_type" | "array_type" | "tuple_type" | "ref_type"
        | "scoped_type" | "pointer_type" | "union_case_list" => {
            let mut cursor = node.walk();
            let children: Vec<Node> = node.named_children(&mut cursor).collect();
            for child in children {
                if child.kind() != "array_rank_specifier" {
                    collect_type_names(child, out, depth + 1);
                }
            }
        }
        _ => {}
    }
}

/// The `<…>` of `List<Row>` or `A.B.List<Row>`.
fn type_arguments(node: Node) -> Option<Node> {
    match node.kind() {
        "generic_name" => find_child(node, "type_argument_list"),
        "qualified_name" | "alias_qualified_name" => {
            node.child_by_field_name("name").and_then(type_arguments)
        }
        _ => None,
    }
}

/// Whether `name` is a type parameter (`<T>`) of a declaration enclosing
/// `node`.
fn is_type_parameter(node: Node, name: &str, source: &str) -> bool {
    let mut current = node.parent();
    while let Some(ancestor) = current {
        let mut cursor = ancestor.walk();
        let lists: Vec<Node> = ancestor
            .named_children(&mut cursor)
            .filter(|c| c.kind() == "type_parameter_list")
            .collect();
        for list in lists {
            let mut inner = list.walk();
            let declares = list
                .named_children(&mut inner)
                .any(|p| p.kind() == "type_parameter" && text(p, source).trim() == name);
            if declares {
                return true;
            }
        }
        current = ancestor.parent();
    }
    false
}

/// A class or struct declaring `static ... Main(...)` holds the program's
/// entry point, which no source line calls: a possible entry point, never a
/// proven one (a project can name another with `StartupObject`).
fn main_hint(
    node: Node,
    id: SymbolId,
    kind: SymbolKind,
    source: &str,
) -> Option<mct_core::EntryPointHint> {
    if !matches!(kind, SymbolKind::Class | SymbolKind::Struct) {
        return None;
    }
    let body = node.child_by_field_name("body")?;
    let mut cursor = body.walk();
    let has_main = body.named_children(&mut cursor).any(|member| {
        member.kind() == "method_declaration"
            && member
                .child_by_field_name("name")
                .is_some_and(|name| text(name, source) == "Main")
            && {
                let mut inner = member.walk();
                let is_static = member
                    .children(&mut inner)
                    .any(|m| m.kind() == "modifier" && text(m, source) == "static");
                is_static
            }
    });
    has_main.then(|| mct_core::EntryPointHint {
        symbol: id,
        framework: "dotnet".to_string(),
        rule: "static-main".to_string(),
        evidence: "static Main method of this type".to_string(),
        requires: None,
    })
}

/// The lambda or anonymous method a local declarator is bound to
/// (`twice = x => …`), not one nested deeper in its initializer.
pub(crate) fn bound_lambda(declarator: Node) -> Option<Node> {
    let mut cursor = declarator.walk();
    let found = declarator.named_children(&mut cursor).find(|c| {
        matches!(
            c.kind(),
            "lambda_expression" | "anonymous_method_expression"
        )
    });
    found
}

/// Whether the `local_declaration_statement` is a top-level statement of
/// the program, not a local of some member or local function.
fn is_top_level(declaration: Node) -> bool {
    declaration
        .parent()
        .is_some_and(|parent| parent.kind() == "global_statement")
}

fn has_named_lambda(declaration: Node) -> bool {
    find_child(declaration, "variable_declaration").is_some_and(|variables| {
        let mut cursor = variables.walk();
        let found = variables
            .named_children(&mut cursor)
            .any(|d| d.kind() == "variable_declarator" && bound_lambda(d).is_some());
        found
    })
}

/// A name under `System` or `Microsoft` (`System.Text.Json.JsonSerializer`,
/// `global::System.IO`): the framework, never the repository.
fn is_framework_name(name: &str) -> bool {
    let name = name.strip_prefix("global::").unwrap_or(name);
    let root = name.split('.').next().unwrap_or_default();
    matches!(root, "System" | "Microsoft")
}

/// A dotted name of identifiers only (`System.Console`,
/// `global::System.Math`) whose root is `System` or `Microsoft` and that has
/// at least two segments: a type of the framework, named in full. A call or
/// an index in the chain, or a one-segment name, is not.
fn is_qualified_framework_path(written: &str) -> bool {
    let path = written.strip_prefix("global::").unwrap_or(written);
    let mut segments = path.split('.');
    let all_names = path.split('.').all(|segment| {
        let mut chars = segment.chars();
        chars.next().is_some_and(|c| c.is_alphabetic() || c == '_')
            && chars.all(|c| c.is_alphanumeric() || c == '_')
    });
    all_names && path.contains('.') && is_framework_name(segments.next().unwrap_or_default())
}

/// The last segment of a dotted name without type arguments:
/// `System.Collections.Generic.List<string>` → `List`.
fn base_of(name: &str) -> &str {
    let name = name.split('<').next().unwrap_or(name);
    name.rsplit(['.', ':']).next().unwrap_or(name)
}
