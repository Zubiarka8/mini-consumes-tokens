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
//!   their enum. A named constructor is `Type.name`. A top-level name bound
//!   to a closure (`final f = (x) => …;`) is a `Function`.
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
//! - A call records a `Calls` relation to the method or function name;
//!   `new T()`, `const T()` and `T()` call `T`; a `super(…)` or
//!   `super.name(…)` initializer calls `super`.
//! - String text is kept for exact-text search.

use std::collections::HashSet;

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
pub mod tokens;

pub use tokens::DartTokenSource;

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
}

impl<'a> Walker<'a> {
    fn text(&self, node: Node) -> &'a str {
        node.utf8_text(self.source.as_bytes()).unwrap_or_default()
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
            "library_import" | "library_export" | "part_directive" => self.import(node, ctx),
            "class_declaration" if !ctx.local => self.class(node, ctx, depth),
            "mixin_declaration" if !ctx.local => self.mixin(node, ctx, depth),
            "enum_declaration" if !ctx.local => self.enumeration(node, ctx, depth),
            "extension_declaration" if !ctx.local => self.extension(node, ctx, depth),
            "extension_type_declaration" if !ctx.local => self.extension_type(node, ctx, depth),
            "type_alias" if !ctx.local => self.type_alias(node, ctx),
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
            "new_expression" | "const_object_expression" => self.construction(node, ctx, depth),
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
        let (name, target) = import_target(self.path, uri);
        if name.is_empty() {
            return;
        }
        let relation = self.out.relation_count();
        self.out
            .push_relation(ctx.owner, RelationKind::Imports, name, location(node));
        self.targets.push(RelationTarget { relation, ..target });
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
        self.supertypes(id, header);
        self.members(node, id, name, depth);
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
        for constraint in constraints {
            self.type_relation(id, RelationKind::Extends, constraint);
        }
        self.supertypes(id, node);
        self.members(node, id, name, depth);
    }

    fn enumeration(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let Some(name_node) = node.child_by_field_name("name") else {
            return;
        };
        let name = self.text(name_node);
        let id = self.declare(name, SymbolKind::Enum, node, ctx);
        self.supertypes(id, node);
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
                    self.visit_children(child, inside, depth + 1);
                } else {
                    self.visit(child, inside, depth + 1);
                }
            }
        }
    }

    fn extension(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let Some(name_node) = node.child_by_field_name("name") else {
            // An unnamed extension has no name to index its members under.
            self.visit_children(node, ctx, depth);
            return;
        };
        let name = self.text(name_node);
        let id = self.declare(name, SymbolKind::Class, node, ctx);
        if let Some(extended) = node.child_by_field_name("class") {
            self.type_relation(id, RelationKind::Extends, extended);
        }
        self.members(node, id, name, depth);
    }

    fn extension_type(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let Some(name_node) = node.child_by_field_name("name") else {
            return;
        };
        let name = self.text(name_node);
        let id = self.declare(name, SymbolKind::Class, node, ctx);
        self.supertypes(id, node);
        if let Some(field) = node
            .child_by_field_name("representation")
            .and_then(|representation| representation.child_by_field_name("name"))
        {
            self.out.push_symbol(
                self.text(field).to_string(),
                SymbolKind::Field,
                location(field),
                Some(name.to_string()),
            );
        }
        self.members(node, id, name, depth);
    }

    fn type_alias(&mut self, node: Node<'a>, ctx: Ctx<'a>) {
        let name = node
            .child_by_field_name("name")
            .or_else(|| find_named(node, "type_identifier"));
        if let Some(name) = name {
            self.declare(self.text(name), SymbolKind::TypeAlias, node, ctx);
        }
    }

    /// `extends`, `with`, `implements` of a type header.
    fn supertypes(&mut self, id: SymbolId, header: Node<'a>) {
        if let Some(superclass) = header.child_by_field_name("superclass") {
            if let Some(parent) = superclass.child_by_field_name("type") {
                self.type_relation(id, RelationKind::Extends, parent);
            }
            if let Some(mixins) = find_named(superclass, "mixins") {
                self.type_relations(id, RelationKind::Implements, mixins);
            }
        }
        if let Some(application) = find_named(header, "mixin_application") {
            self.type_relations(id, RelationKind::Implements, application);
        }
        if let Some(interfaces) = header.child_by_field_name("interfaces") {
            self.type_relations(id, RelationKind::Implements, interfaces);
        }
    }

    fn type_relations(&mut self, id: SymbolId, kind: RelationKind, list: Node<'a>) {
        let mut cursor = list.walk();
        let types: Vec<Node<'a>> = list
            .named_children(&mut cursor)
            .filter(|child| child.kind() == "type")
            .collect();
        for ty in types {
            self.type_relation(id, kind, ty);
        }
    }

    fn type_relation(&mut self, id: SymbolId, kind: RelationKind, ty: Node<'a>) {
        if let Some(name) = find_named(ty, "type_identifier") {
            self.out
                .push_relation(id, kind, self.text(name).to_string(), location(ty));
        }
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
                        self.declare(name, kind, node, ctx);
                    }
                }
            }
        }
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
        if let Some(body) = function.child_by_field_name("body") {
            self.walk_body(&[body], body, inside, id, depth);
        }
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
            // The name as written in the header (`Dog.named`, `operator +`
            // spelled as in the source), the parent of its nested functions.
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
        self.visit_children(node, ctx, depth);
    }

    /// `name` as a slice of the source of `signature`, or its last segment
    /// when the header spells it differently.
    fn written_name(&self, signature: Node<'a>, name: &str) -> &'a str {
        let text = self.text(signature);
        let last = name.rsplit('.').next().unwrap_or(name);
        [name, last]
            .into_iter()
            .find_map(|wanted| text.find(wanted).map(|at| &text[at..at + wanted.len()]))
            .unwrap_or_default()
    }

    /// `Type` or `Type.name` for constructors, the plain name otherwise.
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
        let is_constructor = signature.kind().contains("constructor");
        match (is_constructor, names.as_slice()) {
            (true, names) if !names.is_empty() => names.join("."),
            (_, [.., name]) => (*name).to_string(),
            _ => ctx.parent.unwrap_or_default().to_string(),
        }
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
        if let Some(function) = node.child_by_field_name("function") {
            let name = match function.kind() {
                "identifier" => Some(function),
                _ => function.child_by_field_name("property"),
            };
            if let Some(name) = name {
                self.out.push_relation(
                    ctx.owner,
                    RelationKind::Calls,
                    self.text(name).to_string(),
                    location(node),
                );
            }
        }
        self.visit_children(node, ctx, depth);
    }

    /// `a..add(1)`: the cascade section calls `add`.
    fn cascade_call(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if let Some(name) = node.child_by_field_name("property") {
            self.out.push_relation(
                ctx.owner,
                RelationKind::Calls,
                self.text(name).to_string(),
                location(node),
            );
        }
        self.visit_children(node, ctx, depth);
    }

    /// `new T()` and `const T()` call the constructor of `T`.
    fn construction(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if let Some(name) = node
            .child_by_field_name("type")
            .and_then(|ty| find_named(ty, "type_identifier"))
        {
            self.out.push_relation(
                ctx.owner,
                RelationKind::Calls,
                self.text(name).to_string(),
                location(node),
            );
        }
        self.visit_children(node, ctx, depth);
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
