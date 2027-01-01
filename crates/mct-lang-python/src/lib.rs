//! `LanguageParser` implementation for Python, via `tree-sitter-python`.
//!
//! Nothing here is known to `mct-core`, `mct-index`, or `mct-mcp-server` —
//! this crate is the entire integration surface for Python support.

use std::collections::{HashMap, HashSet};

use mct_core::{
    LanguageParser, Location, ParseError, ParsedFile, RelationKind, RelationTarget, SourceFile,
    SymbolId, SymbolKind, SymbolRecord, SymbolRelation, MAX_TRAVERSAL_DEPTH,
};
use mct_tree_sitter::{first_error, location, Supertype};
use tree_sitter::{Node, Parser};

mod details;
mod http_routes;
mod libraries;
mod literals;
mod locals;
mod receivers;
mod scope;
mod tokens;

use scope::ModuleScope;

pub use tokens::PythonTokenSource;

pub struct PythonParser;

impl LanguageParser for PythonParser {
    fn language_id(&self) -> &'static str {
        "python"
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        &["py", "pyi"]
    }

    fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError> {
        let mut parser = Parser::new();
        #[allow(clippy::expect_used)]
        // SAFETY: `tree_sitter_python::LANGUAGE` is a statically linked
        // grammar compiled into this binary; `set_language` only fails on an
        // ABI mismatch between the grammar and this `tree-sitter` version,
        // which Cargo.lock pins at build time — it never depends on the
        // content of an indexed repo.
        parser
            .set_language(&tree_sitter_python::LANGUAGE.into())
            .expect("tree-sitter-python grammar is statically valid");

        let tree = parser
            .parse(&file.contents, None)
            .ok_or_else(|| ParseError::Syntax {
                path: file.relative_path.clone(),
                line: 1,
                message: "tree-sitter produced no parse tree".to_string(),
            })?;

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
        walker.scope = ModuleScope::collect(root, &file.contents);
        walker.classes = receivers::class_names(root, &file.contents, &walker.scope);
        walker.attributes = receivers::AttributeFacts::collect(
            root,
            &file.contents,
            &walker.scope,
            &walker.classes,
        );
        let mut module_location = location(root);
        // The root node of a file ending in a newline ends at column 0 of
        // the (empty) line after the last one; the file's last line is the
        // one before that.
        let end = root.end_position();
        if end.column == 0 && end.row > 0 {
            module_location.end_line = Some(end.row as u32);
        }
        let module_id = walker.push_symbol(module_name, SymbolKind::Module, module_location, None);
        walker.lexical.push(Lexical {
            declared: locals::Declared::of(root, &file.contents),
            ..Default::default()
        });
        walker.visit_children(root, module_id, None, 0);
        walker.push_global_bindings();
        let mut parsed = walker.finish();
        parsed.literals = literals::collect(root, &file.contents);
        mct_core::add_qualified_aliases(
            &mut parsed,
            &mct_core::path_module(&file.relative_path, &[".pyi", ".py"], &["__init__"], None),
        );
        Ok(parsed)
    }
}

fn module_name_for(relative_path: &str) -> String {
    mct_tree_sitter::module_name(relative_path, &[".pyi", ".py"])
}

fn text<'a>(node: Node, source: &'a str) -> &'a str {
    node.utf8_text(source.as_bytes()).unwrap_or_default()
}

#[derive(Default)]
struct Walker<'a> {
    source: &'a str,
    /// This file's repository-relative path, the base of relative imports.
    path: &'a str,
    symbols: Vec<SymbolRecord>,
    /// `(parent, name)` of every symbol recorded so far.
    declared: HashSet<(Option<String>, String)>,
    relations: Vec<SymbolRelation>,
    relation_targets: Vec<RelationTarget>,
    next_id: SymbolId,
    /// What this module binds, for bare-name evidence.
    scope: ModuleScope,
    /// Declaration details of the symbols recorded so far (ADR-034).
    details: Vec<mct_core::SymbolDetail>,
    /// The candidate supertypes of each enclosing class, innermost last.
    supertypes: Vec<Vec<Supertype>>,
    /// Class names a receiver can be typed by (D5).
    classes: HashSet<String>,
    /// What the file states about attribute types (D5).
    attributes: receivers::AttributeFacts,
    /// The enclosing classes' own methods, innermost last (D5).
    class_scopes: Vec<receivers::ClassScope>,
    /// The enclosing functions' bindings, innermost last (D5).
    frames: Vec<receivers::Frame>,
    /// The enclosing functions' names, innermost last; `None` for a class
    /// body, whose `def`s are methods of the class.
    functions: Vec<Option<String>>,
    /// The scopes around the code being walked, innermost last: the module,
    /// then each function, class body, lambda or class-body comprehension.
    lexical: Vec<Lexical<'a>>,
    /// The next `def` is a `@property` getter: a `field`, not a method.
    property_getter: bool,
    /// The properties each class of this file declares, `(class, name)`
    /// to its `field`: what `@name.setter` adds an accessor to.
    properties: HashMap<(String, String), SymbolId>,
    /// HTTP endpoints this file declares or uses (see `http_routes`).
    join_points: Vec<mct_core::JoinPoint>,
    /// Functions a library may call by convention (see `libraries::cffi`).
    entry_points: Vec<mct_core::EntryPointHint>,
    /// Start bytes of the names already considered as value uses, so a
    /// name its enclosing construct records is not recorded again.
    value_uses: HashSet<usize>,
    /// What functions bind in the module through a `global` statement.
    global_bindings: Vec<(String, Location)>,
    /// The file names a web framework: the evidence a decorator is a route.
    web_framework: bool,
}

/// One scope a bare name can be looked up in.
#[derive(Default)]
struct Lexical<'a> {
    /// The function or class; empty for the module, a lambda and a
    /// comprehension.
    name: &'a str,
    class_body: bool,
    declared: locals::Declared<'a>,
}

impl Lexical<'_> {
    fn defines(&self, name: &str) -> bool {
        self.declared.functions.contains(name) || self.declared.classes.contains(name)
    }

    /// The parent the symbol of `name`, defined here, was recorded with. A
    /// class in a function has none.
    fn member_parent(&self, name: &str) -> Option<String> {
        let recorded = self.class_body || !self.declared.classes.contains(name);
        (recorded && !self.name.is_empty()).then(|| self.name.to_string())
    }
}

/// What a decorated `def` is to a property (see `Walker::property_role`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum PropertyRole {
    Getter,
    Accessor(SymbolId),
}

/// The methods `object` defines, the only ones a class with no base can
/// override (CPython 3.14, `dir(object)`).
const OBJECT_METHODS: [&str; 23] = [
    "__class_getitem__",
    "__delattr__",
    "__dir__",
    "__eq__",
    "__format__",
    "__ge__",
    "__getattribute__",
    "__getstate__",
    "__gt__",
    "__hash__",
    "__init__",
    "__init_subclass__",
    "__le__",
    "__lt__",
    "__ne__",
    "__new__",
    "__reduce__",
    "__reduce_ex__",
    "__repr__",
    "__setattr__",
    "__sizeof__",
    "__str__",
    "__subclasshook__",
];

impl<'a> Walker<'a> {
    fn new(source: &'a str, path: &'a str) -> Self {
        Self {
            source,
            path,
            web_framework: http_routes::mentions_framework(source),
            ..Self::default()
        }
    }

    fn push_symbol(
        &mut self,
        name: String,
        kind: SymbolKind,
        location: Location,
        parent: Option<String>,
    ) -> SymbolId {
        self.declared.insert((parent.clone(), name.clone()));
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

    /// `owner` is the innermost enclosing function/method/module (calls and
    /// imports attach to it); `class_name` is the enclosing `class` name, so
    /// a `def` found directly in its body is recorded as a Method with that
    /// parent rather than a bare Function.
    fn visit_children(
        &mut self,
        node: Node,
        owner: SymbolId,
        class_name: Option<&str>,
        depth: u32,
    ) {
        mct_tree_sitter::for_each_child(node, |child| {
            self.visit(child, owner, class_name, depth + 1);
        });
    }

    fn visit(&mut self, node: Node, owner: SymbolId, class_name: Option<&str>, depth: u32) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            return;
        }
        match node.kind() {
            "decorated_definition" => {
                let definition = node.child_by_field_name("definition");
                let role = match (definition, class_name) {
                    (Some(definition), Some(class)) => self.property_role(node, definition, class),
                    _ => None,
                };
                let target_id = match (role, definition) {
                    // `@x.setter def x(…)`: one more accessor of the
                    // property `x`, whose body the property owns.
                    (Some(PropertyRole::Accessor(id)), Some(definition)) => {
                        let end = location(definition).end_line;
                        if let Some(property) = self.symbols.iter_mut().find(|s| s.id == id) {
                            property.location.end_line = property.location.end_line.max(end);
                        }
                        // `value` of a setter: the property's own details
                        // are its getter's, which has no such parameter.
                        let detail = details::function_detail(definition, true, id, self.source);
                        self.push_parameters(definition, id, &[detail]);
                        self.visit_function_scope(definition, id, class_name, depth + 1);
                        Some(id)
                    }
                    _ => {
                        self.property_getter = role == Some(PropertyRole::Getter);
                        let id = definition.and_then(|definition| {
                            self.visit_definition(definition, owner, class_name, depth + 1)
                        });
                        self.property_getter = false;
                        id
                    }
                };
                if let (Some(id), Some(definition), Some(_)) = (target_id, definition, class_name) {
                    if definition.kind() == "function_definition" && self.has_override(node) {
                        self.push_overrides(id, definition);
                    }
                }
                if let (Some(id), Some(definition)) = (target_id, definition) {
                    self.entry_points.extend(libraries::cffi::def_extern_hint(
                        node,
                        definition,
                        self.source,
                        id,
                    ));
                }
                let mut cursor = node.walk();
                for decorator in node.children(&mut cursor) {
                    if let (true, Some(id), "decorator") =
                        (self.web_framework, target_id, decorator.kind())
                    {
                        self.join_points.extend(http_routes::declarations(
                            decorator,
                            self.source,
                            id,
                        ));
                    }
                    if decorator.kind() == "decorator"
                        && !self.is_accessor_decorator(decorator, role)
                    {
                        if let Some(expr) = decorator.named_child(0) {
                            if let Some(name) = expr_name(expr, self.source) {
                                // `@cache_page(60)` names `cache_page`.
                                let named = named_by(expr);
                                let name = self.imported_name(named, name);
                                self.push_use_evidence(named);
                                if !self.reaches_own_attribute(named) {
                                    self.rule_out_field();
                                }
                                self.push_relation(
                                    target_id.unwrap_or(owner),
                                    RelationKind::References,
                                    name,
                                    location(decorator),
                                );
                            }
                            // `@router.get("/")` uses `router` too.
                            // `@x.setter` before `def x` names an older `x`.
                            let own_name = definition
                                .and_then(|d| d.child_by_field_name("name"))
                                .map(|n| text(n, self.source));
                            let object = named_by(expr).child_by_field_name("object");
                            if object.is_some_and(|o| Some(text(o, self.source)) != own_name) {
                                self.visit(
                                    named_by(expr),
                                    target_id.unwrap_or(owner),
                                    class_name,
                                    depth + 1,
                                );
                            }
                            // Decorator arguments run in the enclosing scope:
                            // `@renderer(fmt_name("csv"))` calls `fmt_name`
                            // from `owner`, not from the decorated symbol.
                            if expr.kind() == "call" {
                                if let Some(arguments) = expr.child_by_field_name("arguments") {
                                    self.visit_children(arguments, owner, class_name, depth + 1);
                                }
                            }
                        }
                    }
                }
            }
            "function_definition" | "class_definition" => {
                self.visit_definition(node, owner, class_name, depth);
            }
            // PEP 695 `type Name[T] = ...`.
            "type_alias_statement" => {
                if let Some(name) = node
                    .child_by_field_name("left")
                    .and_then(|left| first_identifier(left, depth))
                {
                    let name = text(name, self.source).to_string();
                    let id = self.push_symbol(
                        name,
                        SymbolKind::TypeAlias,
                        location(node),
                        class_name.map(str::to_string),
                    );
                    self.details
                        .push(details::type_detail(node, id, self.source));
                    if let Some(aliased) = node.child_by_field_name("right") {
                        self.push_annotation_references(aliased, id, depth + 1);
                    }
                }
            }
            "import_statement" => {
                let mut cursor = node.walk();
                for child in node.named_children(&mut cursor) {
                    self.visit_import_name(child, owner);
                }
            }
            "import_from_statement" => {
                let module_child_id = node.child_by_field_name("module_name").map(|n| n.id());
                if let Some(module_node) = node.child_by_field_name("module_name") {
                    self.visit_from_module(module_node, owner);
                }
                let mut cursor = node.walk();
                for child in node.named_children(&mut cursor) {
                    if Some(child.id()) == module_child_id {
                        continue;
                    }
                    let module = node
                        .child_by_field_name("module_name")
                        .and_then(|m| from_module(m, self.source));
                    // `from m import x as y` imports `x`; `y` is only the
                    // local name.
                    let imported = match child.kind() {
                        "aliased_import" => child.child_by_field_name("name").unwrap_or(child),
                        _ => child,
                    };
                    for (name, loc) in import_names(imported, self.source) {
                        // `from m import x` names an `x` of module `m`,
                        // whatever else binds `x` later.
                        if let Some(module) = module {
                            self.push_target(RelationTarget {
                                module: Some(module.to_string()),
                                ..Default::default()
                            });
                        }
                        self.push_relation(owner, RelationKind::Imports, name, loc);
                    }
                }
            }
            "call" => {
                if let Some(function) = node.child_by_field_name("function") {
                    self.join_points.extend(http_routes::use_of(
                        node,
                        function,
                        owner,
                        self.source,
                    ));
                    if let Some((name, name_node)) = expr_name_node(function, self.source) {
                        if !self.push_receiver_evidence(function) {
                            self.push_use_evidence(function);
                            if !self.reaches_own_attribute(function) {
                                self.rule_out_field();
                            }
                        }
                        let name = self.imported_name(function, name);
                        self.push_relation(owner, RelationKind::Calls, name, location(name_node));
                    }
                    self.visit(function, owner, class_name, depth + 1);
                }
                if let Some(arguments) = node.child_by_field_name("arguments") {
                    self.push_value_references(arguments, owner, depth + 1);
                    self.visit_children(arguments, owner, class_name, depth + 1);
                }
            }
            "typed_parameter" | "typed_default_parameter" => {
                if let Some(ty) = node.child_by_field_name("type") {
                    self.push_annotation_references(ty, owner, depth + 1);
                }
                self.visit_children(node, owner, class_name, depth + 1);
            }
            "augmented_assignment" => {
                self.push_dunder_all(node, owner);
                self.visit_children(node, owner, class_name, depth + 1);
            }
            "assignment" => {
                if let Some(ty) = node.child_by_field_name("type") {
                    self.push_annotation_references(ty, owner, depth + 1);
                }
                self.push_dunder_all(node, owner);
                // `f = lambda …` declares `f`, and the lambda's body is its.
                let owner = self.push_lambda_binding(node).unwrap_or_else(|| {
                    self.push_bindings(node, depth);
                    owner
                });
                self.push_self_fields(node, depth);
                if let Some(right) = node.child_by_field_name("right") {
                    self.push_value_references(right, owner, depth + 1);
                }
                self.visit_children(node, owner, class_name, depth + 1);
            }
            "return_statement" => {
                if let Some(value) = node.named_child(0) {
                    self.push_value_references(value, owner, depth + 1);
                }
                self.visit_children(node, owner, class_name, depth + 1);
            }
            // `except E:`, `except (A, B) as e:`, `except* E:` and
            // `except A, B:` use each caught type; the `as` alias does not.
            "except_clause" => {
                let mut cursor = node.walk();
                let caught: Vec<Node> = node.children_by_field_name("value", &mut cursor).collect();
                for value in caught {
                    // The grammar reads `E as e` as one `as_pattern`.
                    let value = match value.kind() {
                        "as_pattern" => match value.named_child(0) {
                            Some(caught) => caught,
                            None => continue,
                        },
                        _ => value,
                    };
                    self.push_value_references(value, owner, depth + 1);
                }
                self.visit_children(node, owner, class_name, depth + 1);
            }
            // A lambda's parameters may shadow the enclosing function's names.
            "lambda" => {
                self.frames.push(receivers::Frame::opaque());
                if let Some(params) = node.child_by_field_name("parameters") {
                    self.visit(params, owner, class_name, depth + 1);
                }
                self.lexical.push(Lexical::default());
                if let Some(body) = node.child_by_field_name("body") {
                    self.visit(body, owner, class_name, depth + 1);
                }
                self.lexical.pop();
                self.frames.pop();
            }
            "list_comprehension"
            | "set_comprehension"
            | "dictionary_comprehension"
            | "generator_expression"
                if !self.outside_class_body() =>
            {
                self.visit_class_comprehension(node, owner, class_name, depth);
            }
            "identifier" => self.push_name_use(node, owner, depth),
            _ => self.visit_children(node, owner, class_name, depth + 1),
        }
    }

    /// A comprehension directly in a class body: a scope of its own, which
    /// does not see the class's names, but for its first iterable.
    fn visit_class_comprehension(
        &mut self,
        node: Node,
        owner: SymbolId,
        class_name: Option<&str>,
        depth: u32,
    ) {
        let mut cursor = node.walk();
        let first = node
            .named_children(&mut cursor)
            .find(|child| child.kind() == "for_in_clause")
            .and_then(|clause| clause.child_by_field_name("right"));
        if let Some(first) = first {
            self.visit(first, owner, class_name, depth + 1);
        }
        self.lexical.push(Lexical::default());
        mct_tree_sitter::for_each_child(node, |child| {
            if first.is_some() && first.and_then(|f| f.parent()) == Some(child) {
                mct_tree_sitter::for_each_child(child, |part| {
                    if Some(part) != first {
                        self.visit(part, owner, class_name, depth + 2);
                    }
                });
            } else {
                self.visit(child, owner, class_name, depth + 1);
            }
        });
        self.lexical.pop();
    }

    /// A class or function of this file, or a `from` import, read by name
    /// anywhere no enclosing construct records it: the object of an
    /// attribute (`Color.RED`), a raised, compared or subscripted name, a
    /// default value, the class of a `match` pattern. A builtin read this
    /// way (`str.join`) records nothing: it would only add external rows.
    fn push_name_use(&mut self, node: Node, owner: SymbolId, depth: u32) {
        let name = text(node, self.source);
        let defined = self.scope.only_definitions(name) && self.definition_scope(name).is_some();
        if (defined || self.scope.imported_from(name).is_some()) && is_value_use(node) {
            self.push_value_references(node, owner, depth);
        }
    }

    /// The module variables only a function's `global` statement binds.
    /// They come last, so a module-level binding of the name wins.
    fn push_global_bindings(&mut self) {
        for (name, location) in std::mem::take(&mut self.global_bindings) {
            self.push_binding_at(&name, location, SymbolKind::Variable, None, None);
        }
    }

    /// Records what `body` assigns to `globals`, the names its own `global`
    /// statements declare.
    fn collect_global_bindings(&mut self, body: Node, globals: &HashSet<&str>) {
        if globals.is_empty() {
            return;
        }
        for name in mct_tree_sitter::collect_locals(body, self.source, &locals::GRAMMAR) {
            let bound = text(name, self.source);
            if globals.contains(bound) {
                self.global_bindings
                    .push((bound.to_string(), location(name)));
            }
        }
    }

    /// A `def`'s parameters as variables of `id`, named by `details`.
    fn push_parameters(&mut self, def: Node, id: SymbolId, details: &[mct_core::SymbolDetail]) {
        if let Some(params) = def.child_by_field_name("parameters") {
            mct_tree_sitter::push_parameters(
                &mut self.symbols,
                &mut self.next_id,
                details,
                &[params],
                self.source,
                id,
            );
        }
    }

    /// The names a module-level or class-body `assignment` binds: a
    /// `variable` of the module (a `constant` when annotated `Final`), or a
    /// `field` of the class. Only the first binding of a name the file does
    /// not already declare there counts; `_`, attribute and subscript
    /// targets, and anything inside a function declare nothing.
    fn push_bindings(&mut self, assignment: Node, depth: u32) {
        let Some(scope) = binding_scope(assignment, self.source) else {
            return;
        };
        let annotation = assignment.child_by_field_name("type");
        let annotation_text = annotation.map(|t| text(t, self.source));
        let kind = match scope {
            Some(_) => SymbolKind::Field,
            None if annotation_text.is_some_and(is_final) => SymbolKind::Constant,
            None => SymbolKind::Variable,
        };
        let mut names = Vec::new();
        if let Some(left) = assignment.child_by_field_name("left") {
            target_names(left, &mut names, depth);
        }
        for name_node in names {
            if text(name_node, self.source) != "_" {
                self.push_binding(name_node, kind, scope, annotation_text);
            }
        }
    }

    /// A module-level or class-body `name = lambda …` (one plain name, no
    /// annotation): a `function` of the module or a `method` of the class,
    /// as a JS arrow bound to a `const` is. `None` for any other assignment,
    /// or when the file already declares the name there.
    fn push_lambda_binding(&mut self, assignment: Node) -> Option<SymbolId> {
        let left = assignment.child_by_field_name("left")?;
        let lambda = assignment
            .child_by_field_name("right")
            .filter(|r| r.kind() == "lambda")?;
        if left.kind() != "identifier" || assignment.child_by_field_name("type").is_some() {
            return None;
        }
        let scope = binding_scope(assignment, self.source)?;
        let name = text(left, self.source);
        let parent = scope.map(str::to_string);
        if name == "_" || self.declared.contains(&(parent.clone(), name.to_string())) {
            return None;
        }
        let kind = match scope {
            Some(_) => SymbolKind::Method,
            None => SymbolKind::Function,
        };
        let id = self.push_symbol(name.to_string(), kind, location(left), parent);
        self.details.push(details::lambda_detail(
            assignment,
            lambda,
            scope.is_some(),
            id,
            self.source,
        ));
        Some(id)
    }

    /// The fields `self.x = …` declares in a method: each `x` of an
    /// attribute target on the method's own receiver, unless the class
    /// already declares `x` or defines a method `x`.
    fn push_self_fields(&mut self, assignment: Node, depth: u32) {
        let mut targets = Vec::new();
        if let Some(left) = assignment.child_by_field_name("left") {
            attribute_targets(left, &mut targets, depth);
        }
        let annotation = assignment
            .child_by_field_name("type")
            .map(|t| text(t, self.source));
        for target in targets {
            let (Some(object), Some(attr)) = (
                target.child_by_field_name("object"),
                target.child_by_field_name("attribute"),
            ) else {
                continue;
            };
            let Some((class, methods)) = self
                .frames
                .last()
                .and_then(|frame| frame.self_class(text(object, self.source)))
            else {
                continue;
            };
            if methods.contains(text(attr, self.source)) {
                continue;
            }
            let class = class.to_string();
            self.push_binding(attr, SymbolKind::Field, Some(&class), annotation);
        }
    }

    /// One binding `name_node` of `parent` (`None`: the module), unless the
    /// file already declares that name there. The signature is the name as
    /// written, with its annotation.
    fn push_binding(
        &mut self,
        name_node: Node,
        kind: SymbolKind,
        parent: Option<&str>,
        annotation: Option<&str>,
    ) {
        let name = text(name_node, self.source);
        self.push_binding_at(name, location(name_node), kind, parent, annotation);
    }

    fn push_binding_at(
        &mut self,
        name: &str,
        location: Location,
        kind: SymbolKind,
        parent: Option<&str>,
        annotation: Option<&str>,
    ) {
        let parent = parent.map(str::to_string);
        if self.declared.contains(&(parent.clone(), name.to_string())) {
            return;
        }
        let signature = match annotation {
            Some(ty) => format!("{name}: {ty}"),
            None => name.to_string(),
        };
        let id = self.push_symbol(name.to_string(), kind, location, parent);
        self.details.push(mct_core::SymbolDetail {
            symbol: id,
            signature: Some(signature),
            ..Default::default()
        });
    }

    /// Creates the symbol for a `function_definition`/`class_definition`
    /// node and walks its body, returning the new symbol's id so a wrapping
    /// `decorated_definition` can attach the decorator's `References`
    /// relation to the decorated symbol itself rather than its enclosing
    /// owner. Any other node kind is dispatched to `visit` and yields `None`
    /// (a decorator on something else has no symbol to attach to).
    /// A `def`'s parameters and body, owned by `id`, in its own frame.
    fn visit_function_scope(
        &mut self,
        node: Node,
        id: SymbolId,
        class_name: Option<&str>,
        depth: u32,
    ) {
        let name = node
            .child_by_field_name("name")
            .map(|n| text(n, self.source))
            .unwrap_or_default();
        let class = class_name.and_then(|_| self.class_scopes.last());
        let frame = receivers::Frame::of(node, self.source, class, &self.scope, &self.classes);
        self.frames.push(frame);
        let mut declared = locals::Declared::default();
        if let Some(body) = node.child_by_field_name("body") {
            declared = locals::Declared::of(body, self.source);
            self.collect_global_bindings(body, &declared.globals);
            mct_tree_sitter::push_locals(
                &mut self.symbols,
                &mut self.next_id,
                body,
                self.source,
                &locals::GRAMMAR,
                id,
                &locals::excluded(node, &declared, self.source),
            );
        }
        self.functions.push(Some(name.to_string()));
        // Defaults and annotations are read in the scope around the `def`.
        if let Some(params) = node.child_by_field_name("parameters") {
            self.visit_children(params, id, None, depth + 1);
        }
        self.lexical.push(Lexical {
            name,
            class_body: false,
            declared,
        });
        if let Some(body) = node.child_by_field_name("body") {
            self.visit_children(body, id, None, depth + 1);
        }
        self.lexical.pop();
        self.functions.pop();
        self.frames.pop();
    }

    /// What a decorated `def` in `class`'s body is to a property: a getter
    /// (`@property`, `@cached_property`, `@functools.cached_property`), or
    /// an accessor (`@x.setter`, `@x.deleter`, `@x.getter`) of a property
    /// `x` the class declared earlier, with the same name.
    fn property_role(
        &self,
        decorated: Node,
        definition: Node,
        class: &str,
    ) -> Option<PropertyRole> {
        if definition.kind() != "function_definition" {
            return None;
        }
        let name = definition
            .child_by_field_name("name")
            .map(|n| text(n, self.source))?;
        let mut cursor = decorated.walk();
        let decorators: Vec<Node> = decorated
            .children(&mut cursor)
            .filter(|c| c.kind() == "decorator")
            .filter_map(|d| d.named_child(0))
            .collect();
        for expr in decorators {
            match expr.kind() {
                "identifier"
                    if matches!(text(expr, self.source), "property" | "cached_property") =>
                {
                    return Some(PropertyRole::Getter);
                }
                "attribute" => {
                    let (Some(object), Some(attr)) = (
                        expr.child_by_field_name("object"),
                        expr.child_by_field_name("attribute"),
                    ) else {
                        continue;
                    };
                    let (object, attr) = (text(object, self.source), text(attr, self.source));
                    if object == "functools" && attr == "cached_property" {
                        return Some(PropertyRole::Getter);
                    }
                    if object == name && matches!(attr, "setter" | "deleter" | "getter") {
                        if let Some(id) =
                            self.properties.get(&(class.to_string(), name.to_string()))
                        {
                            return Some(PropertyRole::Accessor(*id));
                        }
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// `@x.setter` of an accessor: it names the property's own attribute,
    /// no symbol of its own.
    fn is_accessor_decorator(&self, decorator: Node, role: Option<PropertyRole>) -> bool {
        role.is_some_and(|r| matches!(r, PropertyRole::Accessor(_)))
            && decorator.named_child(0).is_some_and(|expr| {
                expr.kind() == "attribute"
                    && expr.child_by_field_name("attribute").is_some_and(|a| {
                        matches!(text(a, self.source), "setter" | "deleter" | "getter")
                    })
            })
    }

    fn visit_definition(
        &mut self,
        node: Node,
        owner: SymbolId,
        class_name: Option<&str>,
        depth: u32,
    ) -> Option<SymbolId> {
        match node.kind() {
            "function_definition" => {
                let name = node
                    .child_by_field_name("name")
                    .map(|n| text(n, self.source).to_string())
                    .unwrap_or_default();
                let getter = std::mem::take(&mut self.property_getter);
                let kind = match class_name {
                    Some(_) if getter => SymbolKind::Field,
                    Some(_) => SymbolKind::Method,
                    None => SymbolKind::Function,
                };
                // A `def` in a class body belongs to the class; one in a
                // function body to that function, as a Rust nested fn does.
                let parent = match class_name {
                    Some(class) => Some(class.to_string()),
                    None => self.functions.last().cloned().flatten(),
                };
                let id = self.push_symbol(name.clone(), kind, location(node), parent);
                let detail = details::function_detail(node, class_name.is_some(), id, self.source);
                self.push_parameters(node, id, std::slice::from_ref(&detail));
                self.details.push(detail);
                if let Some(ty) = node.child_by_field_name("return_type") {
                    self.push_annotation_references(ty, id, depth + 1);
                    self.visit_children(ty, id, None, depth + 1);
                }
                if let (true, Some(class)) = (getter, class_name) {
                    self.properties.insert((class.to_string(), name), id);
                }
                self.visit_function_scope(node, id, class_name, depth);
                Some(id)
            }
            "class_definition" => {
                let name = node
                    .child_by_field_name("name")
                    .map(|n| text(n, self.source).to_string())
                    .unwrap_or_default();
                // A class nested directly in another class's body belongs to
                // it, like a method does.
                let kind = if self.is_enum(node) {
                    SymbolKind::Enum
                } else if self.is_protocol(node) {
                    SymbolKind::Interface
                } else {
                    SymbolKind::Class
                };
                let id = self.push_symbol(
                    name.clone(),
                    kind,
                    location(node),
                    class_name.map(str::to_string),
                );
                self.details
                    .push(details::type_detail(node, id, self.source));
                if let Some(superclasses) = node.child_by_field_name("superclasses") {
                    let mut cursor = superclasses.walk();
                    for written in superclasses.named_children(&mut cursor) {
                        self.visit_base_arguments(written, id, depth + 1);
                        let base = unsubscripted(written);
                        if let Some(base_name) = expr_name(base, self.source) {
                            let base_name = self.imported_name(base, base_name);
                            self.push_use_evidence(base);
                            self.push_relation(
                                id,
                                RelationKind::Extends,
                                base_name,
                                location(base),
                            );
                        }
                    }
                }
                let supertypes = class_supertypes(node, self.source);
                self.supertypes.push(supertypes);
                self.class_scopes.push(receivers::ClassScope::of(
                    node,
                    self.source,
                    &self.scope,
                    &self.classes,
                    &self.attributes,
                ));
                // A class body is its own scope: the enclosing function's
                // names are not its bindings.
                self.frames.push(receivers::Frame::default());
                self.functions.push(None);
                if let Some(body) = node.child_by_field_name("body") {
                    self.lexical.push(Lexical {
                        name: node
                            .child_by_field_name("name")
                            .map(|n| text(n, self.source))
                            .unwrap_or_default(),
                        class_body: true,
                        declared: locals::Declared::of(body, self.source),
                    });
                    self.visit_children(body, id, Some(&name), depth + 1);
                    self.lexical.pop();
                }
                self.functions.pop();
                self.frames.pop();
                self.class_scopes.pop();
                self.supertypes.pop();
                Some(id)
            }
            _ => {
                self.visit(node, owner, class_name, depth);
                None
            }
        }
    }

    /// What one entry of a class's base list uses besides the base itself:
    /// `models` of `models.Model`, the arguments of `Base[Row]` and `make_base(Row)`, and the value of
    /// `metaclass=Meta`.
    fn visit_base_arguments(&mut self, base: Node, class: SymbolId, depth: u32) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            return;
        }
        match base.kind() {
            "attribute" => self.visit(base, class, None, depth),
            "subscript" => {
                if let Some(generic) = base.child_by_field_name("value") {
                    self.visit_base_arguments(generic, class, depth + 1);
                }
                let mut cursor = base.walk();
                for argument in base.children_by_field_name("subscript", &mut cursor) {
                    self.push_annotation_references(argument, class, depth);
                    self.visit(argument, class, None, depth);
                }
            }
            "keyword_argument" => {
                self.push_value_references(base, class, depth);
                self.visit_children(base, class, None, depth);
            }
            "call" => {
                if let Some(function) = base.child_by_field_name("function") {
                    self.visit_base_arguments(function, class, depth + 1);
                }
                if let Some(arguments) = base.child_by_field_name("arguments") {
                    self.push_value_references(arguments, class, depth);
                    self.visit_children(arguments, class, None, depth);
                }
            }
            _ => {}
        }
    }

    /// Whether the `class_definition` subclasses one of the standard `enum`
    /// module's bases (`class Color(Enum)`, `class Bits(enum.IntFlag)`): a
    /// bare name only `from enum import …` binds, or the base on a module
    /// alias of `enum`. A base named `Enum` from anywhere else proves
    /// nothing.
    fn is_enum(&self, class: Node) -> bool {
        let Some(bases) = class.child_by_field_name("superclasses") else {
            return false;
        };
        let mut cursor = bases.walk();
        let found = bases
            .named_children(&mut cursor)
            .any(|base| match base.kind() {
                "identifier" => self.scope.is_enum_base(text(base, self.source)),
                "attribute" => {
                    let attribute = base.child_by_field_name("attribute");
                    let object = base.child_by_field_name("object");
                    attribute.is_some_and(|a| scope::ENUM_BASES.contains(&text(a, self.source)))
                        && object.is_some_and(|o| {
                            o.kind() == "identifier"
                                && self.scope.module_alias(text(o, self.source)) == Some("enum")
                        })
                }
                _ => false,
            });
        found
    }

    /// Whether one of the `decorated_definition`'s decorators is PEP 698's
    /// `override`.
    fn has_override(&self, decorated: Node) -> bool {
        let mut cursor = decorated.walk();
        let found = decorated
            .children(&mut cursor)
            .filter(|d| d.kind() == "decorator")
            .filter_map(|d| d.named_child(0))
            .any(|expr| self.is_typing_member(expr, "override"));
        found
    }

    /// Whether the `class_definition` is a PEP 544 protocol: one of its
    /// bases is `typing.Protocol` (`class Sized(Protocol)`,
    /// `class Box(Protocol[T])`). A protocol must name `Protocol` itself,
    /// even when it extends another protocol.
    fn is_protocol(&self, class: Node) -> bool {
        let Some(bases) = class.child_by_field_name("superclasses") else {
            return false;
        };
        let mut cursor = bases.walk();
        let found = bases.named_children(&mut cursor).any(|base| {
            let generic = (base.kind() == "subscript")
                .then(|| base.child_by_field_name("value"))
                .flatten();
            self.is_typing_member(generic.unwrap_or(base), "Protocol")
        });
        found
    }

    /// Whether `expr` can only be `member` of `typing`/`typing_extensions`:
    /// a bare name only their imports bind, or `member` on a module alias of
    /// one of them.
    fn is_typing_member(&self, expr: Node, member: &str) -> bool {
        match expr.kind() {
            "identifier" => self.scope.is_typing_member(text(expr, self.source), member),
            "attribute" => {
                let attribute = expr.child_by_field_name("attribute");
                let object = expr.child_by_field_name("object");
                attribute.is_some_and(|a| text(a, self.source) == member)
                    && object.is_some_and(|o| {
                        o.kind() == "identifier"
                            && self
                                .scope
                                .module_alias(text(o, self.source))
                                .is_some_and(|m| scope::TYPING_MODULES.contains(&m))
                    })
            }
            _ => false,
        }
    }

    /// One `overrides` relation per candidate supertype of the enclosing
    /// class for the method `definition`.
    fn push_overrides(&mut self, id: SymbolId, definition: Node) {
        let Some(name_node) = definition.child_by_field_name("name") else {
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
            &OBJECT_METHODS,
        );
    }

    /// D5: `x.m()` on an identifier whose type the code states. A class
    /// qualifies the call; a builtin type makes it external. `false` when
    /// nothing is proven, so the call keeps its other evidence.
    fn push_receiver_evidence(&mut self, function: Node) -> bool {
        if function.kind() != "attribute" {
            return false;
        }
        let (Some(object), Some(method)) = (
            function.child_by_field_name("object"),
            function.child_by_field_name("attribute"),
        ) else {
            return false;
        };
        let receiver = match object.kind() {
            "identifier" => {
                let object = text(object, self.source);
                if self.is_out_of_reach(object) {
                    return false;
                }
                let method = text(method, self.source);
                match self.frames.last() {
                    Some(frame) => frame.receiver(object, method, &self.scope, &self.classes),
                    None => receivers::value_receiver(object, &self.scope, &self.classes),
                }
            }
            "attribute" => {
                let (Some(inner), Some(attr)) = (
                    object.child_by_field_name("object"),
                    object.child_by_field_name("attribute"),
                ) else {
                    return false;
                };
                if inner.kind() != "identifier" {
                    return false;
                }
                self.frames.last().and_then(|frame| {
                    frame.attribute_receiver(text(inner, self.source), text(attr, self.source))
                })
            }
            // `super().m()`: the class's base, never the class itself.
            "call" if self.is_bare_super(object) => self
                .frames
                .last()
                .and_then(receivers::Frame::super_receiver),
            _ => return false,
        };
        let target = match receiver {
            Some(receivers::Receiver::Class(class)) => RelationTarget {
                qualifier: Some(class),
                ..Default::default()
            },
            Some(receivers::Receiver::Builtin) => RelationTarget {
                external: true,
                ..Default::default()
            },
            None => return false,
        };
        self.relation_targets.push(RelationTarget {
            relation: self.relations.len(),
            ..target
        });
        true
    }

    /// Whether `call` is `super()` with no arguments, `super` being the
    /// builtin.
    fn is_bare_super(&self, call: Node) -> bool {
        let function = call.child_by_field_name("function");
        let arguments = call.child_by_field_name("arguments");
        function.is_some_and(|f| f.kind() == "identifier" && text(f, self.source) == "super")
            && arguments.is_some_and(|a| a.named_child_count() == 0)
            && self.scope.is_builtin("super")
    }

    /// Evidence for the relation about to be pushed, when its target is
    /// written as a bare name (`len(x)`, `class A(Exception)`, `@property`):
    /// a builtin nothing in this module binds is external, and a name only
    /// a `def`/`class` of this module binds stays in this file.
    ///
    /// `true` when the name carried evidence.
    /// Whether `name` at `expr` may be a class attribute: some class body
    /// assigns it and `expr` runs in a class body.
    fn is_class_attribute_use(&self, expr: Node, name: &str) -> bool {
        self.scope.is_class_attribute(name)
            && matches!(binding_scope(expr, self.source), Some(Some(_)))
    }

    /// `push_bare_evidence` for a name that is called, decorates or is a
    /// base class. Python reaches another module's name only through an
    /// import, so a bare name no import binds is this file's: one of its
    /// symbols, or a local or builtin, which stays unresolved. A value use
    /// gets no such evidence, so a local is never recorded as a reference.
    fn push_use_evidence(&mut self, expr: Node) {
        if self.push_bare_evidence(expr) || expr.kind() != "identifier" {
            return;
        }
        let name = text(expr, self.source);
        let unimported = self.scope.is_unimported(name);
        self.push_target(RelationTarget {
            // Only a definition out of reach has the name: no candidate.
            kind: self.is_out_of_reach(name).then_some(SymbolKind::Variable),
            path: unimported.then(|| self.path.to_string()),
            top_level: self.outside_class_body(),
            ..Default::default()
        });
    }

    /// Whether the code being walked is not directly in a class body, the
    /// only place where a bare name reaches a member of the class: in
    /// `def open(self): return open(path)` the call is the builtin's.
    fn outside_class_body(&self) -> bool {
        !self.lexical.last().is_some_and(|scope| scope.class_body)
    }

    /// The innermost scope a bare `name` reaches that defines it with a
    /// `def` or `class`. A class body counts only for the code directly in
    /// it.
    fn definition_scope(&self, name: &str) -> Option<&Lexical<'a>> {
        let innermost = self.lexical.len().checked_sub(1)?;
        self.lexical
            .iter()
            .enumerate()
            .rev()
            .filter(|(i, scope)| *i == innermost || !scope.class_body)
            .map(|(_, scope)| scope)
            .find(|scope| scope.defines(name))
    }

    /// Whether every binding of `name` in this file is a `def` or `class`
    /// in a scope the code being walked does not reach.
    fn is_out_of_reach(&self, name: &str) -> bool {
        self.scope.is_local_function(name) && self.definition_scope(name).is_none()
    }

    /// The name a bare `expr` reaches: for a name only a `from m import f
    /// as g` binds, `f`, the definition `m` declares; otherwise `name`.
    fn imported_name(&self, expr: Node, name: String) -> String {
        if expr.kind() != "identifier"
            || self.definition_scope(&name).is_some()
            || self.is_class_attribute_use(expr, &name)
        {
            return name;
        }
        match self.scope.original_name(&name) {
            Some(original) => original.to_string(),
            None => name,
        }
    }

    fn push_bare_evidence(&mut self, expr: Node) -> bool {
        if expr.kind() == "attribute" {
            if !self.push_module_attribute_evidence(expr) {
                self.push_value_attribute_evidence(expr);
            }
            return false;
        }
        if expr.kind() != "identifier" {
            return false;
        }
        let name = text(expr, self.source);
        let definition = self.definition_scope(name);
        let target = if definition.is_some() && !self.scope.only_definitions(name) {
            return false;
        } else if let Some(holder) = definition {
            RelationTarget {
                qualifier: holder.member_parent(name),
                path: Some(self.path.to_string()),
                ..Default::default()
            }
        } else if self.scope.reaches_builtin(name) {
            RelationTarget {
                external: true,
                ..Default::default()
            }
        } else if let Some(module) = self
            .scope
            .imported_from(name)
            .filter(|_| !self.is_class_attribute_use(expr, name))
        {
            RelationTarget {
                module: Some(module.to_string()),
                ..Default::default()
            }
        } else {
            return false;
        };
        self.relation_targets.push(RelationTarget {
            relation: self.relations.len(),
            top_level: self.outside_class_body(),
            ..target
        });
        true
    }

    /// `__all__ = ["a", "B"]` (or `+=`) at module level lists the names the
    /// module exports on purpose: each one that this file defines is a
    /// `References` relation from the module, so a function or class that is
    /// only re-exported is not dead code. A name defined elsewhere, a list
    /// built by a call and an `__all__` inside a function record nothing.
    fn push_dunder_all(&mut self, node: Node, owner: SymbolId) {
        let at_module_level = node
            .parent()
            .filter(|p| p.kind() == "expression_statement")
            .and_then(|p| p.parent())
            .is_some_and(|p| p.kind() == "module");
        let named = node
            .child_by_field_name("left")
            .is_some_and(|left| text(left, self.source) == "__all__");
        let Some(list) = node
            .child_by_field_name("right")
            .filter(|list| at_module_level && named && matches!(list.kind(), "list" | "tuple"))
        else {
            return;
        };
        let mut cursor = list.walk();
        let strings: Vec<Node> = list
            .named_children(&mut cursor)
            .filter(|n| n.kind() == "string")
            .collect();
        for string in strings {
            let name = text(string, self.source)
                .trim_matches(['"', '\''])
                .to_string();
            if self.scope.only_definitions(&name) && self.definition_scope(&name).is_some() {
                self.push_target(RelationTarget {
                    path: Some(self.path.to_string()),
                    ..Default::default()
                });
                self.push_relation(owner, RelationKind::References, name, location(string));
            }
        }
    }

    /// A function or class used by name as a value — an argument
    /// (`safely(score, x)`, `key=rank`), an element of a tuple, list, set or
    /// dict value (`isinstance(e, (A, B))`, `{"k": rank}`), the right side of
    /// an assignment (`handler = rank`) or a returned value — is a use of
    /// it: a `References` relation, recorded only when the name carries
    /// evidence (this file's `def`, an import, a builtin), so a parameter or
    /// local is never resolved by its name alone. A bound method of the
    /// enclosing class (`self.on_save`) counts too.
    fn push_value_references(&mut self, value: Node, owner: SymbolId, depth: u32) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            return;
        }
        match value.kind() {
            "identifier" => {
                if self.value_uses.insert(value.start_byte()) && self.push_bare_evidence(value) {
                    let name = self.imported_name(value, text(value, self.source).to_string());
                    self.push_relation(owner, RelationKind::References, name, location(value));
                }
            }
            "attribute" => self.push_bound_method_reference(value, owner),
            "keyword_argument" | "pair" => {
                if let Some(inner) = value.child_by_field_name("value") {
                    self.push_value_references(inner, owner, depth + 1);
                }
            }
            "argument_list"
            | "expression_list"
            | "tuple"
            | "list"
            | "set"
            | "dictionary"
            | "parenthesized_expression" => {
                let mut cursor = value.walk();
                for part in value.named_children(&mut cursor) {
                    self.push_value_references(part, owner, depth + 1);
                }
            }
            _ => {}
        }
    }

    /// A method of the enclosing class used as a value through the
    /// method's own receiver — a callback such as
    /// `button.clicked.connect(self.on_save)`, `command=self.on_go` or
    /// `handler = self.on_save` — is a use of that method: a `References`
    /// relation qualified by the class, the evidence a call
    /// `self.on_save()` gets. A `@property` of the class read the same way
    /// (`[self.title, self.byline]`) is a use of it too. Only a method the
    /// class body defines counts. An inherited method, a plain field and
    /// another object's attribute (`counter.increment`, even with
    /// `counter: Counter`) record nothing: for those the syntax does not
    /// show that the attribute is a method rather than a field read.
    fn push_bound_method_reference(&mut self, attribute: Node, owner: SymbolId) {
        let (Some(object), Some(method)) = (
            attribute.child_by_field_name("object"),
            attribute.child_by_field_name("attribute"),
        ) else {
            return;
        };
        if object.kind() != "identifier" {
            return;
        }
        let method_name = text(method, self.source);
        let class = self
            .frames
            .last()
            .and_then(|frame| frame.self_class(text(object, self.source)))
            .filter(|(_, methods)| methods.contains(method_name))
            .map(|(class, _)| class.to_string());
        let Some(class) = class else {
            return;
        };
        self.relation_targets.push(RelationTarget {
            relation: self.relations.len(),
            qualifier: Some(class),
            ..Default::default()
        });
        self.push_relation(
            owner,
            RelationKind::References,
            method_name.to_string(),
            location(method),
        );
    }

    /// A name inside a type annotation (`h: Handler`, `-> Out`,
    /// `rows: list[Row]`, `x: A | None`) is a use of it: a `References`
    /// relation, recorded only when the name carries evidence. A dotted
    /// `pkg.Type` and a forward-reference string are left alone.
    fn push_annotation_references(&mut self, ty: Node, owner: SymbolId, depth: u32) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            return;
        }
        match ty.kind() {
            "identifier" => self.push_value_references(ty, owner, depth + 1),
            "type"
            | "generic_type"
            | "type_parameter"
            | "subscript"
            | "binary_operator"
            | "union_type"
            | "tuple"
            | "list"
            | "parenthesized_expression" => {
                let mut cursor = ty.walk();
                for part in ty.named_children(&mut cursor) {
                    self.push_annotation_references(part, owner, depth + 1);
                }
            }
            _ => {}
        }
    }

    /// `m.f()` where `m` names a module only through an import (`import
    /// a.b as m`, or `import a` then `a.b.f()`): `f` is defined in the last
    /// module of that path.
    fn push_module_attribute_evidence(&mut self, attribute: Node) -> bool {
        let Some(object) = attribute.child_by_field_name("object") else {
            return false;
        };
        let mut segments = Vec::new();
        let mut head = object;
        while head.kind() == "attribute" {
            let Some(name) = head.child_by_field_name("attribute") else {
                return false;
            };
            segments.push(text(name, self.source));
            match head.child_by_field_name("object") {
                Some(inner) => head = inner,
                None => return false,
            }
        }
        if head.kind() != "identifier" {
            return false;
        }
        let Some(path) = self.scope.module_alias(text(head, self.source)) else {
            return false;
        };
        let module = segments
            .first()
            .copied()
            .or_else(|| path.rsplit('.').next())
            .unwrap_or_default();
        if module.is_empty() {
            return false;
        }
        self.relation_targets.push(RelationTarget {
            relation: self.relations.len(),
            module: Some(module.to_string()),
            ..Default::default()
        });
        true
    }

    /// `v.f()` where `v` is a value: a call result, a subscript, a literal,
    /// or a parameter or local of the enclosing function that no import
    /// binds and that is no `def`/`class` of this file
    /// (`member.tier.name.title()`). `f` is then a method of a type the
    /// syntax doesn't prove: a member call, never a module-level name or a
    /// class attribute. A name an import binds may be a module
    /// (`os.path.join`), a module-level name may hold one
    /// (`MODULE = importlib.util.module_from_spec(…)`), a class of this file
    /// may hold a nested class (`Outer.Inner()`), and `self` may reach an
    /// inherited method, so none of them proves anything.
    fn push_value_attribute_evidence(&mut self, attribute: Node) {
        let mut head = attribute;
        while head.kind() == "attribute" {
            match head.child_by_field_name("object") {
                Some(inner) => head = inner,
                None => return,
            }
        }
        if head.kind() == "identifier" {
            let name = text(head, self.source);
            // A function's own binding is local whatever `import *` or
            // `globals()` do to module names.
            let local = self.frames.last().is_some_and(|f| f.binds(name));
            if !local || self.scope.is_import_bound(name) || self.scope.defines(name) {
                return;
            }
        }
        self.push_target(RelationTarget {
            member: true,
            ..Default::default()
        });
    }

    /// Whether `function` may call an attribute of this method's own
    /// receiver (`self.handler()`), which can be a field of the class
    /// holding a callable. A bare name (`f()`) is no attribute at all.
    fn reaches_own_attribute(&self, function: Node) -> bool {
        if function.kind() != "attribute" {
            return true;
        }
        function
            .child_by_field_name("object")
            .filter(|object| object.kind() == "identifier")
            .is_some_and(|object| {
                self.frames
                    .last()
                    .is_some_and(|frame| frame.self_class(text(object, self.source)).is_some())
            })
    }

    /// The relation about to be pushed can't target a field: `v.m()` or
    /// `@v.m` on a receiver of unproven type, where a field `m` of some
    /// class matches by name only.
    fn rule_out_field(&mut self) {
        let relation = self.relations.len();
        match self.relation_targets.last_mut() {
            Some(target) if target.relation == relation => target.not_field = true,
            _ => self.push_target(RelationTarget {
                not_field: true,
                ..Default::default()
            }),
        }
    }

    /// `target` for the relation about to be pushed.
    fn push_target(&mut self, target: RelationTarget) {
        self.relation_targets.push(RelationTarget {
            relation: self.relations.len(),
            ..target
        });
    }

    fn finish(self) -> ParsedFile {
        ParsedFile {
            symbols: self.symbols,
            relations: self.relations,
            relation_targets: self.relation_targets,
            symbol_details: self.details,
            join_points: self.join_points,
            entry_points: self.entry_points,
            ..Default::default()
        }
    }

    /// An `Imports` relation to the `Module` symbol of an imported module
    /// file, with the evidence the import statement proves about it.
    fn push_module_import(
        &mut self,
        owner: SymbolId,
        name: String,
        loc: Location,
        module: Option<String>,
    ) {
        if name.is_empty() {
            return;
        }
        let relation = self.relations.len();
        self.push_relation(owner, RelationKind::Imports, name, loc);
        self.relation_targets.push(RelationTarget {
            relation,
            module,
            kind: Some(SymbolKind::Module),
            ..Default::default()
        });
    }

    /// `import a.b.c [as x]`: the module `c`, which must live under `b`.
    /// The alias, when present, is still recorded as the local name.
    fn visit_import_name(&mut self, child: Node, owner: SymbolId) {
        let dotted = match child.kind() {
            "dotted_name" => Some(child),
            "aliased_import" => child
                .child_by_field_name("name")
                .filter(|n| n.kind() == "dotted_name"),
            _ => None,
        };
        let aliased = child.kind() == "aliased_import";
        if !aliased {
            // Unaliased: the module itself is the local name.
            if let Some(dotted) = dotted {
                let (name, module, loc) = dotted_parts(dotted, self.source);
                self.push_module_import(owner, name, loc, module);
            }
            return;
        }
        for (name, loc) in import_names(child, self.source) {
            self.push_relation(owner, RelationKind::Imports, name, loc);
        }
        if let Some(dotted) = dotted {
            let (name, module, loc) = dotted_parts(dotted, self.source);
            self.push_module_import(owner, name, loc, module);
        }
    }

    /// `from [.]a.b import …`: the module `b`, which must live under `a`
    /// (or, for `from .b`, under this file's package directory).
    fn visit_from_module(&mut self, module_node: Node, owner: SymbolId) {
        match module_node.kind() {
            "dotted_name" => {
                let (name, module, loc) = dotted_parts(module_node, self.source);
                self.push_module_import(owner, name, loc, module);
            }
            "relative_import" => {
                let mut cursor = module_node.walk();
                let mut dots = 0usize;
                let mut dotted = None;
                for part in module_node.named_children(&mut cursor) {
                    match part.kind() {
                        "import_prefix" => dots = text(part, self.source).matches('.').count(),
                        "dotted_name" => dotted = Some(part),
                        _ => {}
                    }
                }
                // `from . import x` names no module file of its own.
                let Some(dotted) = dotted else { return };
                let (name, module, loc) = dotted_parts(dotted, self.source);
                let module = module.or_else(|| relative_package(self.path, dots));
                self.push_module_import(owner, name, loc, module);
            }
            _ => {}
        }
    }
}

/// `a.b.c` -> (`c`, `Some("b")`, location of `c`).
fn dotted_parts(dotted: Node, source: &str) -> (String, Option<String>, Location) {
    let count = dotted.named_child_count();
    let Some(last) = count.checked_sub(1).and_then(|i| dotted.named_child(i)) else {
        return (String::new(), None, location(dotted));
    };
    let previous = count
        .checked_sub(2)
        .and_then(|i| dotted.named_child(i))
        .map(|n| text(n, source).to_string());
    (text(last, source).to_string(), previous, location(last))
}

/// The directory name `dots` leading dots reach from `path`'s package: one
/// dot is the file's own directory, each further dot climbs one level.
/// `None` at the repository root, where no directory name proves anything.
fn relative_package(path: &str, dots: usize) -> Option<String> {
    let mut dirs: Vec<&str> = path.split('/').collect();
    dirs.pop();
    let keep = dirs.len().checked_sub(dots.saturating_sub(1))?;
    dirs.get(keep.checked_sub(1)?)
        .filter(|d| !d.is_empty())
        .map(|d| d.to_string())
}

/// The first `identifier` at or under `node` in document order — the alias
/// name of a `type` statement's left side (`Pair` in `Pair[T]`).
fn first_identifier(node: Node, depth: u32) -> Option<Node> {
    if depth >= MAX_TRAVERSAL_DEPTH {
        return None;
    }
    if node.kind() == "identifier" {
        return Some(node);
    }
    let mut cursor = node.walk();
    let children: Vec<Node> = node.named_children(&mut cursor).collect();
    children
        .into_iter()
        .find_map(|child| first_identifier(child, depth + 1))
}

/// The callee of a decorator that is a call, or the decorator's expression
/// itself.
fn named_by(decorator: Node) -> Node {
    match decorator.kind() {
        "call" => decorator
            .child_by_field_name("function")
            .unwrap_or(decorator),
        _ => decorator,
    }
}

/// The generic class of `Base[int]`, or `base` itself.
fn unsubscripted(base: Node) -> Node {
    match base.kind() {
        "subscript" => base.child_by_field_name("value").unwrap_or(base),
        _ => base,
    }
}

/// Whether the identifier `node` is read as a value, rather than being the
/// name of a keyword or attribute, or a callee, which is a `calls`.
fn is_value_use(node: Node) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    let is_field = |field| parent.child_by_field_name(field) == Some(node);
    match parent.kind() {
        "attribute" => is_field("object"),
        "call" => !is_field("function"),
        "keyword_argument" => is_field("value"),
        "keyword_pattern" => false,
        // In a pattern: `Color` of `case Color():` and of `case Color.RED:`.
        "dotted_name" => parent.named_child(0) == Some(node),
        _ => true,
    }
}

/// The bases a method of `class` can override: every positional base
/// written as a name (`Base[int]` is `Base`), or the root `object`,
/// external, when the class has no positional base at all. `metaclass=…`
/// is not a base; `make_base()` or `*bases` is one the syntax can't name,
/// so it gets no relation but rules out the root.
fn class_supertypes(class: Node, source: &str) -> Vec<Supertype> {
    let mut supertypes = Vec::new();
    let mut has_base = false;
    if let Some(superclasses) = class.child_by_field_name("superclasses") {
        let mut cursor = superclasses.walk();
        for base in superclasses.named_children(&mut cursor) {
            if matches!(base.kind(), "keyword_argument" | "comment") {
                continue;
            }
            has_base = true;
            let base = unsubscripted(base);
            if matches!(base.kind(), "identifier" | "attribute") {
                if let Some(name) = expr_name(base, source) {
                    supertypes.push(Supertype {
                        name,
                        external: false,
                    });
                }
            }
        }
    }
    if !has_base {
        supertypes.push(Supertype {
            name: "object".to_string(),
            external: true,
        });
    }
    supertypes
}

/// Where an assignment binds: `Some(None)` at module level, `Some(class)`
/// in a class body (an `if` or `try` block inside either too), `None`
/// inside a function or lambda.
fn binding_scope<'a>(node: Node, source: &'a str) -> Option<Option<&'a str>> {
    let mut current = node.parent();
    while let Some(ancestor) = current {
        match ancestor.kind() {
            "function_definition" | "lambda" => return None,
            "class_definition" => {
                return ancestor
                    .child_by_field_name("name")
                    .map(|n| Some(text(n, source)));
            }
            "module" => return Some(None),
            _ => current = ancestor.parent(),
        }
    }
    None
}

/// The module a `from … import` names by its last segment: `models` for
/// `django.db.models` and `.models`; `None` for `from . import x`.
fn from_module<'a>(module_name: Node, source: &'a str) -> Option<&'a str> {
    let dotted = match module_name.kind() {
        "dotted_name" => module_name,
        "relative_import" => module_name
            .named_children(&mut module_name.walk())
            .find(|c| c.kind() == "dotted_name")?,
        _ => return None,
    };
    let last = dotted.named_child(dotted.named_child_count().checked_sub(1)?)?;
    Some(text(last, source))
}

/// `Final`, `Final[int]`, `typing.Final`.
fn is_final(annotation: &str) -> bool {
    let base = annotation.split('[').next().unwrap_or_default().trim();
    base == "Final" || base.ends_with(".Final")
}

/// The identifiers an assignment target binds: `x`, and each name of
/// `a, b` / `(a, b)` / `[a, b]`. Attribute and subscript targets bind no
/// name of this scope.
pub(crate) fn target_names<'a>(target: Node<'a>, out: &mut Vec<Node<'a>>, depth: u32) {
    if depth >= MAX_TRAVERSAL_DEPTH {
        return;
    }
    match target.kind() {
        "identifier" => out.push(target),
        // The grammar reads the target of `with f() as (a, *b)` as a plain
        // `tuple` with a `list_splat`.
        "pattern_list" | "tuple_pattern" | "list_pattern" | "list_splat_pattern" | "tuple"
        | "list" | "list_splat" => {
            let mut cursor = target.walk();
            for child in target.named_children(&mut cursor) {
                target_names(child, out, depth + 1);
            }
        }
        _ => {}
    }
}

/// The attribute targets of an assignment: `a.x`, and each one of
/// `a.x, a.y` / `(a.x, a.y)` / `[a.x, a.y]`.
fn attribute_targets<'a>(target: Node<'a>, out: &mut Vec<Node<'a>>, depth: u32) {
    if depth >= MAX_TRAVERSAL_DEPTH {
        return;
    }
    match target.kind() {
        "attribute" => out.push(target),
        "pattern_list" | "tuple_pattern" | "list_pattern" => {
            let mut cursor = target.walk();
            for child in target.named_children(&mut cursor) {
                attribute_targets(child, out, depth + 1);
            }
        }
        _ => {}
    }
}

/// Name of a callable/base-class expression: a bare identifier, or the
/// trailing attribute of a dotted access (`module.Class`, `obj.method`).
fn expr_name(node: Node, source: &str) -> Option<String> {
    match node.kind() {
        "identifier" => Some(text(node, source).to_string()),
        "attribute" => node
            .child_by_field_name("attribute")
            .map(|n| text(n, source).to_string()),
        "call" => node
            .child_by_field_name("function")
            .and_then(|n| expr_name(n, source)),
        _ => None,
    }
}

/// Same as [`expr_name`], but also returns the specific node the name came
/// from — never the enclosing `call`, whose start position is shared by
/// every call in a chain (`a.f(x).f(y)`'s outer and inner `call` both start
/// at `a`), which would otherwise make two same-named chained calls collide
/// into one indistinguishable relation row.
fn expr_name_node<'a>(node: Node<'a>, source: &str) -> Option<(String, Node<'a>)> {
    match node.kind() {
        "identifier" => Some((text(node, source).to_string(), node)),
        "attribute" => node
            .child_by_field_name("attribute")
            .map(|n| (text(n, source).to_string(), n)),
        "call" => node
            .child_by_field_name("function")
            .and_then(|n| expr_name_node(n, source)),
        _ => None,
    }
}

/// Names introduced by one element of an `import`/`from ... import` clause:
/// a `dotted_name` (last segment), a `wildcard_import` (skipped — no single
/// name), or an `aliased_import` (its alias, or the underlying name).
fn import_names(node: Node, source: &str) -> Vec<(String, Location)> {
    match node.kind() {
        "dotted_name" => {
            let last = node.named_child(node.named_child_count().saturating_sub(1));
            last.map(|n| vec![(text(n, source).to_string(), location(n))])
                .unwrap_or_default()
        }
        "aliased_import" => {
            if let Some(alias) = node.child_by_field_name("alias") {
                vec![(text(alias, source).to_string(), location(alias))]
            } else if let Some(name) = node.child_by_field_name("name") {
                import_names(name, source)
            } else {
                Vec::new()
            }
        }
        _ => Vec::new(),
    }
}
