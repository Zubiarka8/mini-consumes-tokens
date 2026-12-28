//! `LanguageParser` implementation for Dart, via `tree-sitter-dart`.
//!
//! - `class` is a `Class` (`abstract`, `base`, `final` and `sealed` included),
//!   `mixin` a `Trait`, `enum` an `Enum`, `typedef` a `TypeAlias`, and an
//!   `extension type` a `Class`. A named `extension` is a `Class` too, with an
//!   `Extends` relation to the type it extends; its members belong to it.
//! - Members are `Method`s (constructors, getters, setters, operators and
//!   abstract signatures included) and `Field`s of their type; top-level
//!   functions are `Function`s, top-level `const`/`final` values `Constant`s
//!   and other top-level variables `Variable`s. Enum values are `Constant`s of
//!   their enum. A named constructor is the member `name` of `Type`, which
//!   also answers to `Type.name`. A top-level name bound to a closure (`final f = (x) => …;`) is a `Function`.
//! - Every callable has details (see [`details`]): its header, parameters
//!   with type and default, return type, type parameters and visibility.
//! - Parameters and locals of a callable (`var`/`final`/typed declarations
//!   and loop variables) are `Variable`s of it. A local function, or a local
//!   bound to a closure, is a `Function` whose parent is that callable.
//! - `extends` is `Extends`; `with`, `implements` and a mixin's `on` clause
//!   are `Implements`/`Extends` as written. `import`, `export` and `part`
//!   are `Imports` of the named file's module (`'src/cart.dart'` imports
//!   `cart`): a relative URI is pinned to the file next to the importing
//!   one, `package:p/a/b.dart` to a `b.dart` under `a`, and `dart:x` is
//!   external.
//! - A call records a `Calls` relation to the method or function name, with
//!   or without type arguments; `new T()`, `const T()` and `T()` call `T`,
//!   and `T.name()` calls `name` of `T`; a `super(…)` or `super.name(…)`
//!   initializer calls `super`.
//! - A type written anywhere (annotation, type argument, cast, pattern,
//!   annotation class) is a `References`, and so is a value read by its bare
//!   name, `T.name`, `this.name` or an import prefix: a tear-off, a constant,
//!   a member of the type around it. Locals, parameters, type parameters and
//!   the `dart:core` names of [`names::is_builtin`] are not. A member of any
//!   other value (`x.name`) is not either: its type is unknown.
//! - [`names`] says what each of those names can reach.
//! - String text is kept for exact-text search.

use std::collections::{HashMap, HashSet};

use mct_core::{
    LanguageParser, ParseError, ParsedFile, RelationKind, RelationTarget, SourceFile, SymbolId,
    SymbolKind, MAX_TRAVERSAL_DEPTH,
};
use mct_tree_sitter::{
    location, module_location, module_name, parse_tree, LocalGrammar, ParseBuilder,
};
use tree_sitter::Node;

mod details;
mod literals;
mod names;
pub mod tokens;

pub use tokens::DartTokenSource;

use names::{is_builtin, is_type_name, Imports, Reach, Site};

pub struct DartParser;

impl LanguageParser for DartParser {
    fn language_id(&self) -> &'static str {
        "dart"
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        &["dart"]
    }

    fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError> {
        let tree = parse_tree(&tree_sitter_dart::LANGUAGE.into(), file)?;
        let root = tree.root_node();
        let mut walker = Walker {
            source: &file.contents,
            out: ParseBuilder::new(),
            closures: Vec::new(),
            path: &file.relative_path,
            targets: Vec::new(),
            sites: Vec::new(),
            imports: Imports::default(),
            bound: None,
            type_parameters: Vec::new(),
            constructors: HashSet::new(),
            aliases: HashMap::new(),
            unnamed_extension: false,
        };
        let module = walker.out.push_symbol(
            module_name(&file.relative_path, &[".dart"]),
            SymbolKind::Module,
            module_location(root),
            None,
        );
        let ctx = Ctx {
            owner: module,
            parent: None,
            callable: None,
            local: false,
        };
        walker.visit_children(root, ctx, 0);
        let mut parsed = walker.out.finish();
        parsed.literals = literals::collect(root, &file.contents);
        parsed.relation_targets = walker.targets;
        let evidence = names::targets(
            walker.sites,
            &parsed,
            &walker.imports,
            &walker.constructors,
            &walker.aliases,
            &file.relative_path,
        );
        parsed.relation_targets.extend(evidence);
        mct_core::add_qualified_aliases(&mut parsed, "");
        Ok(parsed)
    }
}

#[derive(Clone, Copy)]
struct Ctx<'s> {
    /// The enclosing function, type or file module: calls attach to it.
    owner: SymbolId,
    /// The type whose members are being listed.
    parent: Option<&'s str>,
    /// The callable whose body this is: a local function or named closure
    /// in it is its nested function.
    callable: Option<&'s str>,
    /// Inside a function body: types and members declared here are not
    /// symbols.
    local: bool,
}

struct Walker<'a> {
    source: &'a str,
    out: ParseBuilder,
    /// Names bound to closures in the body being walked: nested functions,
    /// not also locals.
    closures: Vec<&'a str>,
    /// The file's repository-relative path, for relative import URIs.
    path: &'a str,
    /// Resolution evidence of the import relations.
    targets: Vec<RelationTarget>,
    /// The other relations, whose evidence needs the whole file.
    sites: Vec<Site<'a>>,
    imports: Imports<'a>,
    /// What the outermost declaration being walked binds.
    bound: Option<HashSet<&'a str>>,
    /// Type parameters in scope.
    type_parameters: Vec<&'a str>,
    /// Named constructors.
    constructors: HashSet<SymbolId>,
    /// `typedef A = B;`: `A` to `B`.
    aliases: HashMap<&'a str, &'a str>,
    /// Inside an extension with no name.
    unnamed_extension: bool,
}

impl<'a> Walker<'a> {
    fn text(&self, node: Node) -> &'a str {
        node.utf8_text(self.source.as_bytes()).unwrap_or_default()
    }

    fn visit_children(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let mut cursor = node.walk();
        let mut children: Vec<Node<'a>> = Vec::new();
        let mut more = cursor.goto_first_child();
        while more {
            let child = cursor.node();
            // Names being declared or selected, not read.
            let named = matches!(
                cursor.field_name(),
                Some("name" | "property" | "constructor" | "exception" | "stack_trace" | "alias")
            );
            if !(named && child.kind() == "identifier") {
                children.push(child);
            }
            more = cursor.goto_next_sibling();
        }
        for child in children {
            self.visit(child, ctx, depth + 1);
        }
    }

    fn visit(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            return;
        }
        match node.kind() {
            "library_import" | "library_export" | "part_directive" => self.import(node, ctx),
            "part_of_directive" => self.imports.has_parts = true,
            "class_declaration" if !ctx.local => self.class(node, ctx, depth),
            "mixin_declaration" if !ctx.local => self.mixin(node, ctx, depth),
            "enum_declaration" if !ctx.local => self.enumeration(node, ctx, depth),
            "extension_declaration" if !ctx.local => self.extension(node, ctx, depth),
            "extension_type_declaration" if !ctx.local => self.extension_type(node, ctx, depth),
            "type_alias" if !ctx.local => self.type_alias(node, ctx, depth),
            "top_level_variable_declaration" if !ctx.local => {
                self.top_level_variables(node, ctx, depth);
            }
            "function_declaration" if !ctx.local => self.function(node, ctx, depth),
            "method_declaration" | "declaration" if !ctx.local && ctx.parent.is_some() => {
                self.member(node, ctx, depth);
            }
            "local_function_declaration" if ctx.local => self.local_function(node, ctx, depth),
            "local_variable_declaration" if ctx.local => self.local_variables(node, ctx, depth),
            "initializer_list_entry" => self.initializer(node, ctx, depth),
            "call_expression" => self.call(node, ctx, depth),
            "cascade_call_expression" => self.cascade_call(node, ctx, depth),
            "new_expression" | "const_object_expression" | "constructor_invocation" => {
                self.construction(node, ctx, depth);
            }
            "member_expression" | "null_aware_member_expression" | "assignable_expression" => {
                self.member_read(node, ctx, depth);
            }
            "constant_pattern" => self.constant_pattern(node, ctx, depth),
            "identifier" | "identifier_dollar_escaped" => {
                self.reference(node, self.bare(node), ctx);
            }
            "type" | "object_pattern" | "constructor_tearoff" => self.type_use(node, ctx, depth),
            "annotation" => self.annotation(node, ctx, depth),
            // Identifiers here are labels, selected members or bindings.
            "label"
            | "break_statement"
            | "continue_statement"
            | "static_member_shorthand"
            | "symbol_literal"
            | "list_pattern"
            | "record_pattern"
            | "rest_pattern"
            | "labeled_statement"
            | "formal_parameter"
            | "redirection" => {
                let mut cursor = node.walk();
                let children: Vec<Node<'a>> = node
                    .named_children(&mut cursor)
                    .filter(|child| child.kind() != "identifier")
                    .collect();
                for child in children {
                    self.visit(child, ctx, depth + 1);
                }
            }
            // A local function or closure: its calls belong to the function
            // around it, and nothing declared in it is a symbol.
            _ => self.visit_children(
                node,
                Ctx {
                    local: ctx.local || is_body(node),
                    ..ctx
                },
                depth,
            ),
        }
    }

    fn import(&mut self, node: Node<'a>, ctx: Ctx<'a>) {
        let Some(uri) = find_descendant(node, "template_chars_single_single")
            .or_else(|| find_descendant(node, "template_chars_double_single"))
            .or_else(|| find_descendant(node, "template_chars_double"))
            .or_else(|| find_descendant(node, "template_chars_single"))
        else {
            return;
        };
        let uri = self.text(uri).trim();
        match node.kind() {
            "library_import" => self.imported_names(node, uri),
            "part_directive" => self.imports.has_parts = true,
            _ => {}
        }
        let (name, target) = import_target(self.path, uri);
        if name.is_empty() {
            return;
        }
        let relation = self.out.relation_count();
        self.out
            .push_relation(ctx.owner, RelationKind::Imports, name, location(node));
        self.targets.push(RelationTarget { relation, ..target });
    }

    /// The prefix an import binds, and the names it shows of an SDK library.
    fn imported_names(&mut self, node: Node<'a>, uri: &str) {
        let Some(specification) = find_named(node, "import_specification") else {
            return;
        };
        let sdk = names::is_sdk_library(uri);
        if let Some(prefix) = specification.child_by_field_name("alias") {
            let all_sdk = self
                .imports
                .prefixes
                .entry(self.text(prefix))
                .or_insert(true);
            *all_sdk &= sdk;
            return;
        }
        let mut cursor = specification.walk();
        let shown: Vec<Node<'a>> = specification
            .named_children(&mut cursor)
            .filter(|child| {
                sdk && child.kind() == "combinator" && self.text(*child).starts_with("show")
            })
            .collect();
        for combinator in shown {
            let mut cursor = combinator.walk();
            let names: Vec<&str> = combinator
                .named_children(&mut cursor)
                .map(|name| self.text(name))
                .collect();
            self.imports.sdk_names.extend(names);
        }
    }

    fn class(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        // `class A = B with C;` has its name inside a `mixin_application_class`.
        let (name_node, header) = match node.child_by_field_name("name") {
            Some(name) => (name, node),
            None => match find_named(node, "mixin_application_class") {
                Some(application) => match first_identifier(application) {
                    Some(name) => (name, application),
                    None => return,
                },
                None => return,
            },
        };
        let name = self.text(name_node);
        let id = self.declare(name, SymbolKind::Class, node, ctx);
        let scope = self.open_type_parameters(node, id, ctx, depth);
        self.supertypes(id, header, ctx, depth);
        self.members(node, id, name, depth);
        self.type_parameters.truncate(scope);
    }

    fn mixin(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let Some(name_node) = node.child_by_field_name("name") else {
            return;
        };
        let name = self.text(name_node);
        let id = self.declare(name, SymbolKind::Trait, node, ctx);
        // `mixin M on A, B` constrains the hosts: the parents are `Extends`.
        let mut cursor = node.walk();
        let constraints: Vec<Node<'a>> = node
            .children(&mut cursor)
            .filter(|child| child.kind() == "type")
            .collect();
        let scope = self.open_type_parameters(node, id, ctx, depth);
        for constraint in constraints {
            self.type_relation(id, RelationKind::Extends, constraint, ctx, depth);
        }
        self.supertypes(id, node, ctx, depth);
        self.members(node, id, name, depth);
        self.type_parameters.truncate(scope);
    }

    fn enumeration(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let Some(name_node) = node.child_by_field_name("name") else {
            return;
        };
        let name = self.text(name_node);
        let id = self.declare(name, SymbolKind::Enum, node, ctx);
        let scope = self.open_type_parameters(node, id, ctx, depth);
        self.supertypes(id, node, ctx, depth);
        let inside = Ctx {
            owner: id,
            parent: Some(name),
            callable: None,
            local: false,
        };
        if let Some(body) = node.child_by_field_name("body") {
            let mut cursor = body.walk();
            let children: Vec<Node<'a>> = body.children(&mut cursor).collect();
            for child in children {
                if child.kind() == "enum_entry" {
                    if let Some(value) = child.child_by_field_name("name") {
                        self.out.push_symbol(
                            self.text(value).to_string(),
                            SymbolKind::Constant,
                            location(child),
                            Some(name.to_string()),
                        );
                    }
                    // `a.named(1)`: the entry calls that constructor.
                    let mut cursor = child.walk();
                    let parts: Vec<Node<'a>> = child.named_children(&mut cursor).skip(1).collect();
                    for part in parts {
                        if part.kind() == "identifier" {
                            let kind = RelationKind::Calls;
                            self.relate(kind, part, Reach::Type(name), child, inside);
                        } else {
                            self.visit(part, inside, depth + 1);
                        }
                    }
                } else {
                    self.visit(child, inside, depth + 1);
                }
            }
        }
        self.type_parameters.truncate(scope);
    }

    fn extension(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let Some(name_node) = node.child_by_field_name("name") else {
            // An unnamed extension has no name to index its members under.
            let id = ctx.owner;
            let scope = self.open_type_parameters(node, id, ctx, depth);
            let opened = self.bind(node);
            self.unnamed_extension = true;
            self.visit_children(node, ctx, depth);
            self.unnamed_extension = false;
            self.unbind(opened);
            self.type_parameters.truncate(scope);
            return;
        };
        let name = self.text(name_node);
        let id = self.declare(name, SymbolKind::Class, node, ctx);
        let scope = self.open_type_parameters(node, id, ctx, depth);
        if let Some(extended) = node.child_by_field_name("class") {
            self.type_relation(id, RelationKind::Extends, extended, ctx, depth);
        }
        self.members(node, id, name, depth);
        self.type_parameters.truncate(scope);
    }

    fn extension_type(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let Some(name_node) = node.child_by_field_name("name") else {
            return;
        };
        let name = self.text(name_node);
        let id = self.declare(name, SymbolKind::Class, node, ctx);
        let scope = self.open_type_parameters(node, id, ctx, depth);
        self.supertypes(id, node, ctx, depth);
        let representation = node.child_by_field_name("representation");
        if let Some(ty) = representation.and_then(|r| r.child_by_field_name("type")) {
            self.visit(ty, Ctx { owner: id, ..ctx }, depth + 1);
        }
        if let Some(field) = representation.and_then(|r| r.child_by_field_name("name")) {
            self.out.push_symbol(
                self.text(field).to_string(),
                SymbolKind::Field,
                location(field),
                Some(name.to_string()),
            );
        }
        self.members(node, id, name, depth);
        self.type_parameters.truncate(scope);
    }

    fn type_alias(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let name = node
            .child_by_field_name("name")
            .or_else(|| find_named(node, "type_identifier"));
        if let Some(name) = name {
            let id = self.declare(self.text(name), SymbolKind::TypeAlias, node, ctx);
            if let Some((target, ..)) = find_named(node, "type").and_then(|ty| self.type_name(ty)) {
                self.aliases.insert(self.text(name), self.text(target));
            }
            let scope = self.open_type_parameters(node, id, ctx, depth);
            let mut cursor = node.walk();
            let written: Vec<Node<'a>> = node
                .named_children(&mut cursor)
                .filter(|child| matches!(child.kind(), "type" | "formal_parameter_list"))
                .collect();
            for ty in written {
                self.visit(ty, Ctx { owner: id, ..ctx }, depth + 1);
            }
            self.type_parameters.truncate(scope);
        }
    }

    /// `extends`, `with`, `implements` of a type header.
    fn supertypes(&mut self, id: SymbolId, header: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if let Some(superclass) = header.child_by_field_name("superclass") {
            if let Some(parent) = superclass.child_by_field_name("type") {
                self.type_relation(id, RelationKind::Extends, parent, ctx, depth);
            }
            if let Some(mixins) = find_named(superclass, "mixins") {
                self.type_relations(id, RelationKind::Implements, mixins, ctx, depth);
            }
        }
        if let Some(application) = find_named(header, "mixin_application") {
            self.type_relations(id, RelationKind::Implements, application, ctx, depth);
        }
        if let Some(interfaces) = header.child_by_field_name("interfaces") {
            self.type_relations(id, RelationKind::Implements, interfaces, ctx, depth);
        }
    }

    fn type_relations(
        &mut self,
        id: SymbolId,
        kind: RelationKind,
        list: Node<'a>,
        ctx: Ctx<'a>,
        depth: u32,
    ) {
        let mut cursor = list.walk();
        let types: Vec<Node<'a>> = list
            .named_children(&mut cursor)
            .filter(|child| child.kind() == "type")
            .collect();
        for ty in types {
            self.type_relation(id, kind, ty, ctx, depth);
        }
    }

    /// The supertype `ty` names, and references to its type arguments.
    fn type_relation(
        &mut self,
        id: SymbolId,
        kind: RelationKind,
        ty: Node<'a>,
        ctx: Ctx<'a>,
        depth: u32,
    ) {
        let inside = Ctx { owner: id, ..ctx };
        if let Some((name, reach, _)) = self.type_name(ty) {
            self.relate(kind, name, reach, ty, inside);
        }
        if let Some(arguments) = find_named(ty, "type_arguments") {
            self.visit(arguments, inside, depth + 1);
        }
    }

    /// Brings the type parameters of a header into scope and references
    /// their bounds; the caller truncates to the returned length after it.
    fn open_type_parameters(
        &mut self,
        header: Node<'a>,
        id: SymbolId,
        ctx: Ctx<'a>,
        depth: u32,
    ) -> usize {
        let scope = self.type_parameters.len();
        if let Some(list) = find_named(header, "type_parameters") {
            let mut cursor = list.walk();
            let names: Vec<&str> = list
                .named_children(&mut cursor)
                .filter_map(|parameter| parameter.child_by_field_name("name"))
                .map(|name| self.text(name))
                .collect();
            self.type_parameters.extend(names);
            self.visit_children(list, Ctx { owner: id, ..ctx }, depth + 1);
        }
        scope
    }

    fn declare(&mut self, name: &str, kind: SymbolKind, node: Node, ctx: Ctx) -> SymbolId {
        self.out.push_symbol(
            name.to_string(),
            kind,
            location(node),
            ctx.parent.map(str::to_string),
        )
    }

    fn members(&mut self, node: Node<'a>, id: SymbolId, name: &'a str, depth: u32) {
        let inside = Ctx {
            owner: id,
            parent: Some(name),
            callable: None,
            local: false,
        };
        if let Some(body) = node.child_by_field_name("body") {
            self.visit_children(body, inside, depth + 1);
        }
    }

    fn top_level_variables(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let mut cursor = node.walk();
        let lists: Vec<Node<'a>> = node.children(&mut cursor).collect();
        let opened = self.bind(node);
        let ty = find_named(node, "type");
        for list in lists {
            let kind = match list.kind() {
                "static_final_declaration_list" => SymbolKind::Constant,
                "initialized_identifier_list" => SymbolKind::Variable,
                _ => continue,
            };
            let mut cursor = list.walk();
            let entries: Vec<Node<'a>> = list.named_children(&mut cursor).collect();
            for entry in entries {
                let Some(name) = entry
                    .child_by_field_name("name")
                    .or_else(|| first_identifier(entry))
                else {
                    continue;
                };
                let name = self.text(name);
                match find_named(entry, "function_expression") {
                    Some(function) => self.closure(node, function, name, ctx, depth),
                    None => {
                        let id = self.declare(name, kind, node, ctx);
                        let inside = Ctx {
                            owner: id,
                            local: true,
                            ..ctx
                        };
                        if let Some(ty) = ty {
                            self.visit(ty, inside, depth + 1);
                        }
                        self.visit_children(entry, inside, depth + 1);
                    }
                }
            }
        }
        self.unbind(opened);
    }

    /// A local function: a `Function` whose parent is the enclosing callable.
    fn local_function(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let Some(signature) = find_named(node, "function_signature") else {
            self.visit_children(node, ctx, depth);
            return;
        };
        let Some(name) = signature
            .child_by_field_name("name")
            .or_else(|| first_identifier(signature))
        else {
            return;
        };
        let name = self.text(name);
        let id = self.out.push_symbol(
            name.to_string(),
            SymbolKind::Function,
            location(node),
            ctx.callable.map(str::to_string),
        );
        self.callable_body(node, node, signature, id, name, ctx, depth);
    }

    /// `var a = 1, b;` in a body: a closure bound to a name is a nested
    /// function; the other names are locals, recorded when the body ends.
    fn local_variables(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let mut handled = false;
        if let Some(declaration) = find_named(node, "initialized_variable_declaration") {
            if let (Some(name), Some(function)) = (
                declaration.child_by_field_name("name"),
                declaration
                    .child_by_field_name("value")
                    .filter(|v| v.kind() == "function_expression"),
            ) {
                let name = self.text(name);
                self.closures.push(name);
                self.closure(node, function, name, ctx, depth);
                handled = true;
            }
        }
        if !handled {
            self.visit_children(node, ctx, depth);
        }
    }

    /// A closure bound to `name`: a `Function` of the callable it is in (or
    /// of the file), owning the calls of its body.
    fn closure(
        &mut self,
        declaration: Node<'a>,
        function: Node<'a>,
        name: &'a str,
        ctx: Ctx<'a>,
        depth: u32,
    ) {
        let id = self.out.push_symbol(
            name.to_string(),
            SymbolKind::Function,
            location(declaration),
            ctx.callable
                .map(str::to_string)
                .or(ctx.parent.map(str::to_string)),
        );
        self.out.push_detail(details::closure_detail(
            declaration,
            function,
            name,
            id,
            self.source,
        ));
        let parameters: Vec<Node> = function
            .child_by_field_name("parameters")
            .into_iter()
            .collect();
        self.out.push_parameters(&parameters, self.source, id);
        let inside = Ctx {
            owner: id,
            callable: Some(name),
            local: true,
            ..ctx
        };
        let opened = self.bind(declaration);
        for parameters in parameters {
            self.visit(parameters, inside, depth + 1);
        }
        if let Some(body) = function.child_by_field_name("body") {
            self.walk_body(&[body], body, inside, id, depth);
        }
        self.unbind(opened);
    }

    /// `super(…)` or `super.name(…)` in a constructor's initializer list.
    fn initializer(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if self.text(node).trim_start().starts_with("super") {
            self.out.push_relation(
                ctx.owner,
                RelationKind::Calls,
                "super".to_string(),
                location(node),
            );
        }
        self.visit_children(node, ctx, depth);
    }

    /// The names a variable list declares (`int a = 1, b;`).
    fn declared_names(&self, list: Node<'a>) -> Vec<&'a str> {
        let mut cursor = list.walk();
        list.named_children(&mut cursor)
            .filter_map(|entry| {
                entry
                    .child_by_field_name("name")
                    .or_else(|| first_identifier(entry))
            })
            .map(|name| self.text(name))
            .collect()
    }

    fn function(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let Some(signature) = node.child_by_field_name("signature") else {
            return;
        };
        let Some(name) = signature
            .child_by_field_name("name")
            .or_else(|| first_identifier(signature))
        else {
            return;
        };
        let name = self.text(name);
        let id = self.declare(name, SymbolKind::Function, node, ctx);
        self.callable_body(node, node, signature, id, name, ctx, depth);
    }

    /// A member declaration: a method with a body, or a `declaration`
    /// holding fields, constructors and abstract signatures.
    fn member(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let signature = node
            .child_by_field_name("signature")
            .and_then(|signature| signature.named_child(0))
            .or_else(|| {
                let mut cursor = node.walk();
                let found = node
                    .named_children(&mut cursor)
                    .find(|child| is_signature(child.kind()));
                found
            });
        if let Some(signature) = signature {
            let name = self.signature_name(signature, ctx);
            let id = self.declare(&name, SymbolKind::Method, node, ctx);
            if signature.kind().contains("constructor") && Some(name.as_str()) != ctx.parent {
                self.constructors.insert(id);
            }
            // The name as written in the header (`operator +` spelled as
            // in the source), the parent of its nested functions.
            let written = self.written_name(signature, &name);
            self.callable_body(node, node, signature, id, written, ctx, depth);
            return;
        }
        // Fields: `Type a = 1, b;`, `static const k = 1;`.
        let mut cursor = node.walk();
        let lists: Vec<Node<'a>> = node
            .named_children(&mut cursor)
            .filter(|child| {
                matches!(
                    child.kind(),
                    "initialized_identifier_list" | "static_final_declaration_list"
                )
            })
            .collect();
        for list in lists {
            for name in self.declared_names(list) {
                self.declare(name, SymbolKind::Field, node, ctx);
            }
        }
        let opened = self.bind(node);
        self.visit_children(node, ctx, depth);
        self.unbind(opened);
    }

    /// `name` as a slice of the source of `signature`.
    fn written_name(&self, signature: Node<'a>, name: &str) -> &'a str {
        let text = self.text(signature);
        text.find(name)
            .map(|at| &text[at..at + name.len()])
            .unwrap_or_default()
    }

    /// `Type` for the unnamed constructor, the last name otherwise.
    fn signature_name(&self, signature: Node<'a>, ctx: Ctx<'a>) -> String {
        if signature.kind() == "operator_signature" {
            let operator = signature
                .child_by_field_name("operator")
                .map(|operator| self.text(operator))
                .unwrap_or_default();
            return format!("operator {operator}");
        }
        let mut cursor = signature.walk();
        let names: Vec<&str> = signature
            .children(&mut cursor)
            .take_while(|child| child.kind() != "formal_parameter_list")
            .filter(|child| child.kind() == "identifier")
            .map(|child| self.text(child))
            .collect();
        names
            .last()
            .copied()
            .or(ctx.parent)
            .unwrap_or_default()
            .to_string()
    }

    /// Details, parameters, then the body of a callable: its calls belong
    /// to it, and what it binds are its locals.
    #[allow(clippy::too_many_arguments)]
    fn callable_body(
        &mut self,
        start: Node<'a>,
        node: Node<'a>,
        signature: Node<'a>,
        id: SymbolId,
        name: &'a str,
        ctx: Ctx<'a>,
        depth: u32,
    ) {
        self.out.push_detail(details::callable_detail(
            start,
            signature,
            name,
            id,
            self.source,
        ));
        // By kind: the grammar also tags `<T>` with the `parameters` field.
        let parameters: Vec<Node> = find_named(signature, "formal_parameter_list")
            .into_iter()
            .collect();
        self.out.push_parameters(&parameters, self.source, id);
        let inside = Ctx {
            owner: id,
            callable: Some(name),
            local: true,
            ..ctx
        };
        let opened = self.bind(node);
        let scope = self.open_type_parameters(signature, id, ctx, depth);
        self.header(node, signature, inside, depth);
        let mut cursor = node.walk();
        let parts: Vec<Node<'a>> = node
            .children(&mut cursor)
            .filter(|child| matches!(child.kind(), "function_body" | "initializers"))
            .collect();
        let body = parts.iter().copied().find(|p| p.kind() == "function_body");
        match body {
            Some(body) => self.walk_body(&parts, body, inside, id, depth),
            None => {
                for part in parts {
                    self.visit_children(part, inside, depth + 1);
                }
            }
        }
        self.type_parameters.truncate(scope);
        self.unbind(opened);
    }

    /// The annotations, return type, parameters and redirection of a
    /// callable, as its own relations.
    fn header(&mut self, node: Node<'a>, signature: Node<'a>, inside: Ctx<'a>, depth: u32) {
        let mut cursor = node.walk();
        let mut parts: Vec<Node<'a>> = node
            .named_children(&mut cursor)
            .filter(|child| matches!(child.kind(), "annotation" | "redirection"))
            .collect();
        let target = signature.child_by_field_name("target");
        let mut cursor = signature.walk();
        parts.extend(signature.named_children(&mut cursor).filter(|child| {
            Some(*child) != target && matches!(child.kind(), "type" | "formal_parameter_list")
        }));
        for part in parts {
            // `: this.named(…)`.
            if part.kind() == "redirection" {
                if let (Some(name), Some(parent)) = (first_identifier(part), inside.parent) {
                    self.relate(RelationKind::Calls, name, Reach::Type(parent), part, inside);
                }
            }
            self.visit(part, inside, depth + 1);
        }
        // `factory T.a() = U.b;`.
        if let Some(target) = target {
            let constructor = signature.child_by_field_name("target_constructor");
            self.construct(target, None, constructor, signature, inside, depth);
        }
    }

    /// Starts a declaration: what it binds is local to it. A declaration
    /// inside another one is covered by the outer one's names.
    fn bind(&mut self, node: Node<'a>) -> bool {
        let opens = self.bound.is_none();
        if opens {
            self.bound = Some(names::bound_names(node, self.source));
        }
        opens
    }

    fn unbind(&mut self, opened: bool) {
        if opened {
            self.bound = None;
        }
    }

    fn is_bound(&self, name: &str) -> bool {
        self.bound.as_ref().is_some_and(|b| b.contains(name))
    }

    /// Records a relation to `name`, to be qualified by how it is reached.
    fn relate(
        &mut self,
        kind: RelationKind,
        name: Node<'a>,
        reach: Reach<'a>,
        at: Node<'a>,
        ctx: Ctx<'a>,
    ) {
        let name = self.text(name);
        let relation = self.out.relation_count();
        self.out
            .push_relation(ctx.owner, kind, name.to_string(), location(at));
        if self.out.relation_count() > relation {
            self.sites.push(Site {
                relation,
                name,
                reach,
                parent: ctx.parent,
                in_type: ctx.parent.is_some() || self.unnamed_extension,
            });
        }
    }

    /// A type or value that is used, not called.
    fn reference(&mut self, name: Node<'a>, reach: Reach<'a>, ctx: Ctx<'a>) {
        let text = self.text(name);
        if matches!(reach, Reach::Local | Reach::Unknown)
            || is_builtin(text)
            || self.type_parameters.contains(&text)
            || (matches!(reach, Reach::Bare) && self.imports.prefixes.contains_key(text))
        {
            return;
        }
        self.relate(RelationKind::References, name, reach, name, ctx);
    }

    fn bare(&self, name: Node<'a>) -> Reach<'a> {
        if self.is_bound(self.text(name)) {
            Reach::Local
        } else {
            Reach::Bare
        }
    }

    /// How `object.name` reaches `name`.
    fn receiver(&self, object: Node<'a>) -> Reach<'a> {
        let text = self.text(object);
        match object.kind() {
            "this" => Reach::This,
            "identifier" if self.is_bound(text) => Reach::Unknown,
            "identifier" if self.imports.prefixes.contains_key(text) => Reach::Prefix(text),
            "identifier" if is_type_name(text) => Reach::Type(text),
            // `prefix.Type.name`, `Type<int>.name`.
            "member_expression" => match (
                object
                    .child_by_field_name("object")
                    .map(|o| self.receiver(o)),
                object.child_by_field_name("property"),
            ) {
                (Some(Reach::Prefix(_)), Some(name)) if is_type_name(self.text(name)) => {
                    Reach::ImportedType(self.text(name))
                }
                _ => Reach::Unknown,
            },
            "instantiation_expression" => object
                .child_by_field_name("function")
                .map_or(Reach::Unknown, |inner| self.receiver(inner)),
            _ => Reach::Unknown,
        }
    }

    /// `Type.name`, `this.name` or `prefix.name` outside a call.
    fn member_read(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if let (Some(object), Some(name)) = (
            node.child_by_field_name("object"),
            node.child_by_field_name("property"),
        ) {
            self.reference(name, self.receiver(object), ctx);
        }
        self.visit_children(node, ctx, depth);
    }

    /// `case Color.red:`, `case kLimit:`, `case prefix.kLimit:`.
    fn constant_pattern(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let mut cursor = node.walk();
        let children: Vec<Node<'a>> = node.named_children(&mut cursor).collect();
        if let [object, name] = children.as_slice() {
            if object.kind() == "identifier" && name.kind() == "identifier" {
                self.reference(*name, self.receiver(*object), ctx);
                self.visit(*object, ctx, depth + 1);
                return;
            }
        }
        for child in children {
            self.visit(child, ctx, depth + 1);
        }
    }

    /// The type a `type` node names, how it is reached, and the constructor
    /// written after it: `T`, `prefix.T`, `T.name`, `prefix.T.name`.
    fn type_name(&self, ty: Node<'a>) -> Option<(Node<'a>, Reach<'a>, Option<Node<'a>>)> {
        let mut cursor = ty.walk();
        let names: Vec<Node<'a>> = ty
            .named_children(&mut cursor)
            .filter(|child| child.kind() == "type_identifier")
            .collect();
        match names.as_slice() {
            [prefix, name, rest @ ..] if !is_type_name(self.text(*prefix)) => {
                let reach = Reach::Prefix(self.text(*prefix));
                Some((*name, reach, rest.first().copied()))
            }
            [name, rest @ ..] => Some((*name, Reach::Bare, rest.first().copied())),
            [] => None,
        }
    }

    /// A type that is written: a reference to it and to its arguments.
    fn type_use(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if let Some((name, reach, _)) = self.type_name(node) {
            self.reference(name, reach, ctx);
        }
        let mut cursor = node.walk();
        let children: Vec<Node<'a>> = node
            .named_children(&mut cursor)
            .filter(|child| !matches!(child.kind(), "type_identifier" | "identifier"))
            .collect();
        for child in children {
            self.visit(child, ctx, depth + 1);
        }
    }

    /// `@name`, `@Type(…)`, `@prefix.name`.
    fn annotation(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if let Some(name) = node.child_by_field_name("name") {
            let mut cursor = name.walk();
            let parts: Vec<Node<'a>> = name.named_children(&mut cursor).collect();
            match parts.as_slice() {
                [] => self.reference(name, Reach::Bare, ctx),
                [first, second, ..] => {
                    let object = self.text(*first);
                    if is_type_name(object) {
                        self.reference(*first, Reach::Bare, ctx);
                        self.reference(*second, Reach::Type(object), ctx);
                    } else {
                        self.reference(*second, Reach::Prefix(object), ctx);
                    }
                }
                [only] => self.reference(*only, Reach::Bare, ctx),
            }
        }
        if let Some(arguments) = find_named(node, "annotation_arguments") {
            self.visit_children(arguments, ctx, depth + 1);
        }
    }

    /// Walks `parts`, then records the locals `body` binds, except the
    /// names bound to closures (nested functions).
    fn walk_body(
        &mut self,
        parts: &[Node<'a>],
        body: Node<'a>,
        inside: Ctx<'a>,
        id: SymbolId,
        depth: u32,
    ) {
        let outer = std::mem::take(&mut self.closures);
        for part in parts {
            self.visit_children(*part, inside, depth + 1);
        }
        let closures = std::mem::replace(&mut self.closures, outer);
        let excluded: HashSet<&str> = closures.into_iter().collect();
        self.out
            .push_locals(body, self.source, &LOCALS, id, &excluded);
    }

    fn call(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let Some(written) = node.child_by_field_name("function") else {
            return self.visit_children(node, ctx, depth);
        };
        // `f<int>()` holds `f` in an instantiation.
        let function = match written.kind() {
            "instantiation_expression" => written.child_by_field_name("function"),
            _ => None,
        }
        .unwrap_or(written);
        if function != written {
            if let Some(arguments) = find_named(written, "type_arguments") {
                self.visit(arguments, ctx, depth + 1);
            }
        }
        let object = function.child_by_field_name("object");
        match (function.kind(), function.child_by_field_name("property")) {
            ("identifier", _) => {
                let reach = self.bare(function);
                self.relate(RelationKind::Calls, function, reach, node, ctx);
            }
            (_, Some(name)) => {
                let reach = object.map_or(Reach::Unknown, |object| self.receiver(object));
                self.relate(RelationKind::Calls, name, reach, node, ctx);
                self.visit_children(function, ctx, depth + 1);
            }
            _ => self.visit(function, ctx, depth + 1),
        }
        let mut cursor = node.walk();
        let rest: Vec<Node<'a>> = node
            .named_children(&mut cursor)
            .filter(|child| *child != written)
            .collect();
        for child in rest {
            self.visit(child, ctx, depth + 1);
        }
    }

    /// `a..add(1)`: the cascade section calls `add`.
    fn cascade_call(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if let Some(name) = node.child_by_field_name("property") {
            self.relate(RelationKind::Calls, name, Reach::Unknown, node, ctx);
        }
        self.visit_children(node, ctx, depth);
    }

    /// `new T()`, `const T.name()` and `T<int>.name()`.
    fn construction(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let constructor = node.child_by_field_name("constructor");
        // `p.T<int>.name()` holds the prefix and the type side by side.
        let types: Vec<Node<'a>> = node
            .children_by_field_name("type", &mut node.walk())
            .collect();
        if let Some(ty) = types.last() {
            let prefix = types.first().filter(|first| *first != ty);
            self.construct(*ty, prefix.copied(), constructor, node, ctx, depth);
        }
        let mut cursor = node.walk();
        let rest: Vec<Node<'a>> = node
            .named_children(&mut cursor)
            .filter(|child| !types.contains(child) && Some(*child) != constructor)
            .collect();
        for child in rest {
            self.visit(child, ctx, depth + 1);
        }
    }

    /// A call of the unnamed constructor of `ty`, or of `constructor`, which
    /// may be written inside `ty`; a named one also references the type.
    fn construct(
        &mut self,
        ty: Node<'a>,
        prefix: Option<Node<'a>>,
        constructor: Option<Node<'a>>,
        at: Node<'a>,
        ctx: Ctx<'a>,
        depth: u32,
    ) {
        let written = match ty.kind() {
            "type_identifier" => {
                let reach = prefix.map_or(Reach::Bare, |p| Reach::Prefix(self.text(p)));
                Some((ty, reach, None))
            }
            _ => self.type_name(ty),
        };
        if let Some((name, reach, inner)) = written {
            match constructor.or(inner).filter(|c| self.text(*c) != "new") {
                Some(constructor) => {
                    let owner = match reach {
                        Reach::Prefix(_) => Reach::ImportedType(self.text(name)),
                        _ => Reach::Type(self.text(name)),
                    };
                    self.relate(RelationKind::Calls, constructor, owner, at, ctx);
                    self.reference(name, reach, ctx);
                }
                None => self.relate(RelationKind::Calls, name, reach, at, ctx),
            }
        }
        if let Some(arguments) = find_named(ty, "type_arguments") {
            self.visit(arguments, ctx, depth + 1);
        }
    }
}

/// Local bindings of a Dart body. A local function, a closure and a type
/// declared in the body open their own scope.
const LOCALS: LocalGrammar = LocalGrammar {
    opens_scope: |node| {
        matches!(
            node.kind(),
            "local_function_declaration"
                | "function_expression"
                | "class_declaration"
                | "enum_declaration"
                | "mixin_declaration"
        )
    },
    names: local_names,
};

fn local_names<'t>(node: Node<'t>, _: &str, out: &mut Vec<Node<'t>>) {
    match node.kind() {
        "initialized_variable_declaration" => {
            out.extend(node.child_by_field_name("name"));
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                if child.kind() == "initialized_identifier" {
                    out.extend(child.child_by_field_name("name"));
                }
            }
        }
        // `for (final item in items)`.
        "for_statement" => {
            out.extend(node.child_by_field_name("name"));
        }
        _ => {}
    }
}

/// The module an import URI names, and the evidence that pins it.
fn import_target(from: &str, uri: &str) -> (String, RelationTarget) {
    let stem = |path: &str| {
        let file = path.rsplit('/').next().unwrap_or(path);
        file.strip_suffix(".dart").unwrap_or(file).to_string()
    };
    let module = Some(SymbolKind::Module);
    if let Some(library) = uri.strip_prefix("dart:") {
        let target = RelationTarget {
            external: true,
            kind: module,
            ..Default::default()
        };
        return (library.to_string(), target);
    }
    if let Some(rest) = uri.strip_prefix("package:") {
        // `package:p/a/b.dart` is `lib/a/b.dart` of package `p`: scoped
        // to the directory `a`; `package:p/b.dart` sits in `lib/` itself.
        let segments: Vec<&str> = rest.split('/').collect();
        let name = stem(segments.last().copied().unwrap_or_default());
        let directory = (segments.len() >= 3).then(|| segments[segments.len() - 2]);
        let target = RelationTarget {
            module: directory.map(str::to_string),
            kind: module,
            ..Default::default()
        };
        return (name, target);
    }
    let path = mct_core::resolve_reference_path(from, &format!("./{uri}"));
    let target = RelationTarget {
        path,
        kind: module,
        ..Default::default()
    };
    (stem(uri), target)
}

fn is_signature(kind: &str) -> bool {
    matches!(
        kind,
        "function_signature"
            | "getter_signature"
            | "setter_signature"
            | "operator_signature"
            | "constructor_signature"
            | "constant_constructor_signature"
            | "factory_constructor_signature"
            | "redirecting_factory_constructor_signature"
    )
}

/// A node whose declarations are local to it.
fn is_body(node: Node) -> bool {
    matches!(node.kind(), "function_body" | "function_expression")
}

fn first_identifier(node: Node) -> Option<Node> {
    let mut cursor = node.walk();
    let found = node
        .named_children(&mut cursor)
        .find(|child| child.kind() == "identifier");
    found
}

/// The first direct named child of `kind`.
fn find_named<'t>(node: Node<'t>, kind: &str) -> Option<Node<'t>> {
    let mut cursor = node.walk();
    let found = node
        .named_children(&mut cursor)
        .find(|child| child.kind() == kind);
    found
}

/// The first descendant of `kind`, searching depth-first up to the shared
/// traversal bound.
fn find_descendant<'t>(node: Node<'t>, kind: &str) -> Option<Node<'t>> {
    fn go<'t>(node: Node<'t>, kind: &str, depth: u32) -> Option<Node<'t>> {
        if node.kind() == kind {
            return Some(node);
        }
        if depth >= MAX_TRAVERSAL_DEPTH {
            return None;
        }
        let mut cursor = node.walk();
        let children: Vec<Node<'t>> = node.children(&mut cursor).collect();
        children
            .into_iter()
            .find_map(|child| go(child, kind, depth + 1))
    }
    go(node, kind, 0)
}
