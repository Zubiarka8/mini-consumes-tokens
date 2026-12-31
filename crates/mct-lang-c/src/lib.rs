//! `LanguageParser` implementation for C, via `tree-sitter-c`.
//!
//! Scope, from what a static walk of C can know without a preprocessor or
//! type checker:
//! - Functions (definitions and prototypes), file-scope variables, structs
//!   and unions (with their fields), enums (with their enumerators),
//!   `typedef` names and `#define` macros become symbols. A `typedef` of an
//!   anonymous struct or enum names that type.
//! - A call records a `Calls` relation to the called name; `obj.f()` and
//!   `p->f()` record the field name, which is how a function pointer in a
//!   struct is called. A call through any other expression has no static name.
//! - `#include` records an `Imports` relation to the path as written.
//! - `.h` files are claimed by the C++ parser, so this parser owns only `.c`.
//!   A C header is indexed as C++, which parses it unchanged.

use std::collections::HashSet;

use mct_core::{
    LanguageParser, ParseError, ParsedFile, RelationKind, SourceFile, SymbolId, SymbolKind,
    MAX_TRAVERSAL_DEPTH,
};
use mct_tree_sitter::{
    location, module_location, module_name, parse_tree_with, recover_c_macros, ParseBuilder,
};
use tree_sitter::{Language, Node};

mod details;
mod literals;
mod locals;
pub mod tokens;

pub use tokens::CTokenSource;

pub struct CParser;

impl LanguageParser for CParser {
    fn language_id(&self) -> &'static str {
        "c"
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        &["c"]
    }

    fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError> {
        parse_with(file, &tree_sitter_c::LANGUAGE.into(), &[".c"], None)
    }
}

/// Parses `file` with the C walker over `language`, a grammar that contains
/// C (Objective-C does). `extension` sees every node first and returns true
/// for one it handled, so a superset language adds its own constructs and
/// leaves every C one to this walker. `suffixes` are stripped from the file
/// name to name the module.
pub fn parse_with(
    file: &SourceFile,
    language: &Language,
    suffixes: &[&str],
    extension: Option<Extension>,
) -> Result<ParsedFile, ParseError> {
    let tree = parse_tree_with(language, file, recover_c_macros)?;
    let root = tree.root_node();
    let mut walker = Walker {
        source: &file.contents,
        path: &file.relative_path,
        out: ParseBuilder::new(),
        extension,
        locals: HashSet::new(),
        internal: HashSet::new(),
    };
    let module = walker.out.push_symbol(
        module_name(&file.relative_path, suffixes),
        SymbolKind::Module,
        module_location(root),
        None,
    );
    walker.visit_children(root, Ctx::file(module), 0);
    let internal = std::mem::take(&mut walker.internal);
    let mut parsed = walker.out.finish();
    // A header's `static inline` is compiled into every file that includes it.
    if file.relative_path.ends_with(".m") {
        parsed.file_scoped = parsed
            .symbols
            .iter()
            .filter(|s| matches!(s.kind, SymbolKind::Function | SymbolKind::Variable))
            .filter(|s| s.parent.is_none() && internal.contains(s.name.as_str()))
            .map(|s| s.id)
            .collect();
    }
    parsed.literals = literals::collect(root, &file.contents);
    Ok(parsed)
}

/// A hook for the constructs a C superset adds. Returns true when it handled
/// `node` (and walked its children itself if they matter).
pub type Extension = for<'a> fn(&mut Walker<'a>, Node<'a>, Ctx<'a>, u32) -> bool;

/// Where the walk currently is.
#[derive(Clone, Copy)]
pub struct Ctx<'s> {
    /// The enclosing function, or the file's module: calls and includes
    /// attach to it.
    pub owner: SymbolId,
    /// Inside a function body: declarations there are locals, not symbols.
    pub local: bool,
    /// The struct, union or enum whose members are being listed.
    pub parent: Option<&'s str>,
}

impl Ctx<'_> {
    fn file(module: SymbolId) -> Self {
        Ctx {
            owner: module,
            local: false,
            parent: None,
        }
    }
}

pub struct Walker<'a> {
    pub source: &'a str,
    /// The file's repository-relative path.
    pub path: &'a str,
    pub out: ParseBuilder,
    extension: Option<Extension>,
    /// Parameter and local names of the function being walked: a value
    /// read under one of these names is not a use of a global.
    locals: HashSet<&'a str>,
    /// Functions and variables with internal linkage: one `static`
    /// declaration gives it to every later one of the name in the file.
    internal: HashSet<&'a str>,
}

impl<'a> Walker<'a> {
    pub fn text(&self, node: Node) -> &'a str {
        node.utf8_text(self.source.as_bytes()).unwrap_or_default()
    }

    pub fn visit_children(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let mut cursor = node.walk();
        let children: Vec<Node<'a>> = node.children(&mut cursor).collect();
        for child in children {
            self.visit(child, ctx, depth + 1);
        }
    }

    pub fn visit(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            return;
        }
        if let Some(extension) = self.extension {
            if extension(self, node, ctx, depth) {
                return;
            }
        }
        match node.kind() {
            "preproc_include" => self.include(node, ctx),
            "preproc_def" | "preproc_function_def" => self.macro_definition(node),
            "function_definition" => self.function_definition(node, ctx, depth),
            "declaration" if !ctx.local => self.declaration(node, ctx, depth),
            "type_definition" => self.type_definition(node, ctx, depth),
            "struct_specifier" | "union_specifier" => self.record_type(node, None, ctx, depth),
            "enum_specifier" => self.enum_type(node, None, ctx, depth),
            "call_expression" => {
                self.call(node, ctx);
                self.visit_children(node, ctx, depth);
            }
            "type_identifier" => self.reference(node, ctx),
            "identifier"
                if is_value(node)
                    && !self.locals.contains(self.text(node))
                    && !BUILTIN_VALUES.contains(&self.text(node)) =>
            {
                self.reference(node, ctx);
            }
            _ => self.visit_children(node, ctx, depth),
        }
    }

    fn include(&mut self, node: Node, ctx: Ctx) {
        let Some(path) = node.child_by_field_name("path") else {
            return;
        };
        let written = self.text(path);
        let target = written.trim_matches(|c| matches!(c, '"' | '<' | '>'));
        self.out.push_relation(
            ctx.owner,
            RelationKind::Imports,
            target.to_string(),
            location(node),
        );
    }

    fn macro_definition(&mut self, node: Node) {
        let Some(name) = node.child_by_field_name("name") else {
            return;
        };
        let kind = if node.kind() == "preproc_function_def" {
            SymbolKind::Function
        } else {
            SymbolKind::Constant
        };
        let id = self.out.push_symbol(
            self.text(name).to_string(),
            kind,
            directive_location(node),
            None,
        );
        if kind == SymbolKind::Function {
            self.out
                .push_detail(details::macro_detail(node, id, self.source));
        }
    }

    fn function_definition(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let Some(name) = node
            .child_by_field_name("declarator")
            .and_then(declarator_name)
        else {
            self.visit_children(node, ctx, depth);
            return;
        };
        self.note_linkage(node, name);
        let id = self.out.push_symbol(
            self.text(name).to_string(),
            SymbolKind::Function,
            location(node),
            None,
        );
        if let Some(declarator) = node.child_by_field_name("declarator") {
            self.out
                .push_detail(details::function_detail(node, declarator, id, self.source));
        }
        let inner = Ctx {
            owner: id,
            local: true,
            parent: None,
        };
        self.signature_types(node, inner, depth);
        if let Some(body) = node.child_by_field_name("body") {
            self.visit_body(node, body, inner, depth);
        }
    }

    fn note_linkage(&mut self, declaration: Node, name: Node) {
        let mut cursor = declaration.walk();
        let is_static = declaration
            .children(&mut cursor)
            .any(|c| c.kind() == "storage_class_specifier" && self.text(c) == "static");
        if is_static {
            self.internal.insert(self.text(name));
        }
    }

    /// Walks a function or method `body` with the parameters and locals
    /// `scope` declares known, so reading one is not a use of a global. The
    /// locals become variables of `ctx.owner`.
    pub fn visit_body(&mut self, scope: Node<'a>, body: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        self.out
            .push_parameters(&locals::parameter_lists(scope), self.source, ctx.owner);
        self.out.push_locals(
            body,
            self.source,
            &locals::GRAMMAR,
            ctx.owner,
            &Default::default(),
        );
        let mut locals = HashSet::new();
        collect_locals(scope, self.source, &mut locals, depth);
        let outer = std::mem::replace(&mut self.locals, locals);
        self.visit_children(body, ctx, depth + 1);
        self.locals = outer;
    }

    /// The types a function definition writes in its return type and
    /// parameters, as references from the function.
    fn signature_types(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if let Some(ty) = node.child_by_field_name("type") {
            self.visit(ty, ctx, depth + 1);
        }
        let mut declarator = node.child_by_field_name("declarator");
        while let Some(d) = declarator {
            if d.kind() == "function_declarator" {
                break;
            }
            declarator = d.child_by_field_name("declarator");
        }
        let Some(parameters) = declarator.and_then(|d| d.child_by_field_name("parameters")) else {
            return;
        };
        let mut cursor = parameters.walk();
        let types: Vec<Node<'a>> = parameters
            .named_children(&mut cursor)
            .filter_map(|p| p.child_by_field_name("type"))
            .collect();
        for ty in types {
            self.visit(ty, ctx, depth + 1);
        }
    }

    /// A name used as a type or as a value (`handler = on_event`): a
    /// `References` from the enclosing function or module.
    fn reference(&mut self, node: Node, ctx: Ctx) {
        self.out.push_relation(
            ctx.owner,
            RelationKind::References,
            self.text(node).to_string(),
            location(node),
        );
    }

    /// A file-scope `declaration`: prototypes, variables, and any struct,
    /// union or enum it defines in its type.
    fn declaration(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if let Some(ty) = node.child_by_field_name("type") {
            self.visit(ty, ctx, depth + 1);
        }
        let mut cursor = node.walk();
        let declarators: Vec<Node<'a>> = node
            .children_by_field_name("declarator", &mut cursor)
            .collect();
        for declarator in declarators {
            let (target, value) = match declarator.kind() {
                "init_declarator" => (
                    declarator.child_by_field_name("declarator"),
                    declarator.child_by_field_name("value"),
                ),
                _ => (Some(declarator), None),
            };
            let Some(name) = target.and_then(declarator_name) else {
                continue;
            };
            self.note_linkage(node, name);
            let kind = if target.is_some_and(is_prototype) {
                SymbolKind::Function
            } else {
                SymbolKind::Variable
            };
            let id = self
                .out
                .push_symbol(self.text(name).to_string(), kind, location(node), None);
            if let (SymbolKind::Function, Some(target)) = (kind, target) {
                self.out
                    .push_detail(details::function_detail(node, target, id, self.source));
            }
            if let Some(value) = value {
                self.visit(value, ctx, depth + 1);
            }
        }
    }

    /// `typedef <type> Name, *NamePtr;` Each name is a `TypeAlias`; a struct
    /// or enum without a tag of its own takes the first name.
    fn type_definition(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let mut cursor = node.walk();
        let names: Vec<Node<'a>> = node
            .children_by_field_name("declarator", &mut cursor)
            .filter_map(declarator_name)
            .collect();
        if let Some(ty) = node.child_by_field_name("type") {
            let alias = names.first().map(|n| self.text(*n));
            match ty.kind() {
                "struct_specifier" | "union_specifier" => self.record_type(ty, alias, ctx, depth),
                "enum_specifier" => self.enum_type(ty, alias, ctx, depth),
                _ => self.visit(ty, ctx, depth + 1),
            }
        }
        for name in names {
            self.out.push_symbol(
                self.text(name).to_string(),
                SymbolKind::TypeAlias,
                location(node),
                None,
            );
        }
    }

    /// A struct or union with a body: one `Struct`, its fields as `Field`.
    /// Without a tag it takes `alias`, the name of the `typedef` around it.
    fn record_type(&mut self, node: Node<'a>, alias: Option<&'a str>, ctx: Ctx<'a>, depth: u32) {
        let Some(body) = node.child_by_field_name("body") else {
            // `struct point *p`: a use of the type, not a definition.
            if let Some(tag) = node.child_by_field_name("name") {
                self.reference(tag, ctx);
            }
            return;
        };
        let tag = node.child_by_field_name("name").map(|n| self.text(n));
        let Some(name) = tag.or(alias) else {
            self.visit_children(body, ctx, depth + 1);
            return;
        };
        self.out
            .push_symbol(name.to_string(), SymbolKind::Struct, location(node), None);
        let members = Ctx {
            parent: Some(name),
            ..ctx
        };
        let mut cursor = body.walk();
        let fields: Vec<Node<'a>> = body.named_children(&mut cursor).collect();
        for field in fields {
            if field.kind() == "field_declaration" {
                self.field(field, members, depth + 1);
            } else {
                self.visit(field, members, depth + 1);
            }
        }
    }

    fn field(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if let Some(ty) = node.child_by_field_name("type") {
            // A nested struct or enum defined in the field's type.
            let nested = Ctx {
                parent: None,
                ..ctx
            };
            self.visit(ty, nested, depth + 1);
        }
        let mut cursor = node.walk();
        let declarators: Vec<Node<'a>> = node
            .children_by_field_name("declarator", &mut cursor)
            .collect();
        for declarator in declarators {
            if let Some(name) = declarator_name(declarator) {
                self.out.push_symbol(
                    self.text(name).to_string(),
                    SymbolKind::Field,
                    location(node),
                    ctx.parent.map(str::to_string),
                );
            }
        }
    }

    /// An enum with a body: one `Enum`, its enumerators as `Constant`.
    fn enum_type(&mut self, node: Node<'a>, alias: Option<&'a str>, ctx: Ctx<'a>, depth: u32) {
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        let tag = node.child_by_field_name("name").map(|n| self.text(n));
        let name = tag.or(alias);
        if let Some(name) = name {
            self.out
                .push_symbol(name.to_string(), SymbolKind::Enum, location(node), None);
        }
        let mut cursor = body.walk();
        let enumerators: Vec<Node<'a>> = body.named_children(&mut cursor).collect();
        for enumerator in enumerators {
            if enumerator.kind() != "enumerator" {
                continue;
            }
            if let Some(n) = enumerator.child_by_field_name("name") {
                self.out.push_symbol(
                    self.text(n).to_string(),
                    SymbolKind::Constant,
                    location(enumerator),
                    name.map(str::to_string),
                );
            }
            if let Some(value) = enumerator.child_by_field_name("value") {
                self.visit(value, ctx, depth + 1);
            }
        }
    }

    fn call(&mut self, node: Node, ctx: Ctx) {
        let Some(function) = node.child_by_field_name("function") else {
            return;
        };
        let name = match function.kind() {
            "identifier" => function,
            // `ops.run()` and `ops->run()` call the function pointer `run`.
            "field_expression" => match function.child_by_field_name("field") {
                Some(field) => field,
                None => return,
            },
            _ => return,
        };
        self.out.push_relation(
            ctx.owner,
            RelationKind::Calls,
            self.text(name).to_string(),
            location(node),
        );
    }
}

/// The names a function or method definition declares for itself:
/// parameters and every local declaration in its body.
fn collect_locals<'a>(node: Node, source: &'a str, out: &mut HashSet<&'a str>, depth: u32) {
    if depth >= MAX_TRAVERSAL_DEPTH {
        return;
    }
    if matches!(node.kind(), "parameter_declaration" | "declaration") {
        let mut cursor = node.walk();
        for declarator in node.children_by_field_name("declarator", &mut cursor) {
            if let Some(name) = declarator_name(declarator) {
                out.insert(name.utf8_text(source.as_bytes()).unwrap_or_default());
            }
        }
    }
    let mut cursor = node.walk();
    let children: Vec<Node> = node.named_children(&mut cursor).collect();
    if node.kind() == "method_parameter" {
        // Objective-C `name:(Type)param`: the parameter is the last name.
        if let Some(name) = children.iter().rev().find(|c| c.kind() == "identifier") {
            out.insert(name.utf8_text(source.as_bytes()).unwrap_or_default());
        }
    }
    for child in children {
        collect_locals(child, source, out, depth + 1);
    }
}

/// A preprocessor directive's span. Its node runs through the line break
/// that ends it, so it ends at column 0 of the next line; the directive
/// still ends on its own last line.
fn directive_location(node: Node) -> mct_core::Location {
    let mut loc = location(node);
    let end = node.end_position();
    if end.column == 0 && end.row > node.start_position().row {
        loc.end_line = Some(end.row as u32);
    }
    loc
}

/// Names the grammars parse as identifiers but that never name a declared
/// function or global (Objective-C `self`, `nil`, `YES`).
const BUILTIN_VALUES: &[&str] = &["self", "super", "nil", "Nil", "YES", "NO", "NULL"];

/// An identifier read as a value that may name a function or global: an
/// initializer, the right side of an assignment, an argument or a returned
/// value, also behind `&`, a cast or `? :`. A callee is a `Calls` instead, and a declared name is no use.
fn is_value(node: Node) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    let field = |name: &str| {
        parent
            .child_by_field_name(name)
            .is_some_and(|c| c.id() == node.id())
    };
    match parent.kind() {
        "init_declarator" => field("value"),
        "assignment_expression" => field("right"),
        // `run(&on_event)`, `ready ? on_event : NULL`, `(void *)on_event`.
        "conditional_expression" => !field("condition"),
        "cast_expression" => field("value"),
        "argument_list" | "return_statement" | "initializer_list" | "pointer_expression" => true,
        // Objective-C: `[o add:kKey]`, `@{kKey: x}`, `@[kKey]`.
        "message_expression" => !field("receiver") && !is_selector_part(node),
        "dictionary_pair" | "array_literal" => true,
        _ => false,
    }
}

/// Whether `node` is a keyword of the selector in `[o set:x to:y]`.
fn is_selector_part(node: Node) -> bool {
    let Some(message) = node.parent() else {
        return false;
    };
    let mut cursor = message.walk();
    let found = message
        .children_by_field_name("method", &mut cursor)
        .any(|part| part.id() == node.id());
    found
}

/// The identifier a declarator names, through pointer, array, function and
/// parenthesized wrappers (`*(*cb[4])(int)` names `cb`).
pub fn declarator_name(mut node: Node) -> Option<Node> {
    for _ in 0..MAX_TRAVERSAL_DEPTH {
        match node.kind() {
            "identifier" | "field_identifier" | "type_identifier" => return Some(node),
            _ => {
                node = node
                    .child_by_field_name("declarator")
                    .or_else(|| node.named_child(0))?;
            }
        }
    }
    None
}

/// `int f(int)` and `char *f(void)` declare a function; `int (*cb)(int)`
/// declares a variable holding a pointer to one.
pub(crate) fn is_prototype(mut node: Node) -> bool {
    for _ in 0..MAX_TRAVERSAL_DEPTH {
        match node.kind() {
            "pointer_declarator" => match node.child_by_field_name("declarator") {
                Some(inner) => node = inner,
                None => return false,
            },
            "function_declarator" => {
                return node
                    .child_by_field_name("declarator")
                    .is_some_and(|d| d.kind() == "identifier");
            }
            _ => return false,
        }
    }
    false
}
