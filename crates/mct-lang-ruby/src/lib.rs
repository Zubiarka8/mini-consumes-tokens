//! `LanguageParser` implementation for Ruby, via `tree-sitter-ruby`.
//!
//! - `class` becomes a `Class` and `module` a `Module`; both nest, and a
//!   member's parent is the innermost one. `Name = Struct.new(…)` (also
//!   `Class.new` and `Data.define`) is a `Class` too.
//! - `def` in a type is a `Method` of it; `def self.x` and `def` inside
//!   `class << self` are methods of the type as well; `def` at file scope is
//!   a `Function`. `define_method(:x)` is a method. Methods defined inside
//!   another method are not symbols.
//! - Fields are `attr_reader`/`attr_writer`/`attr_accessor` names, `@x`
//!   assigned in a method and `@@x` class variables, one row per name.
//!   Constants are `Constant`s, `$x` globals are `Variable`s. Locals and
//!   parameters are not symbols.
//! - `class A < B` is `Extends`; `include`, `extend` and `prepend` are
//!   `Implements`. `require`, `require_relative` and `load` are `Imports`
//!   with the path as written.
//! - A call records a `Calls` relation to the method name; `Foo.new` calls
//!   `Foo`. A bare word that is not a call syntactically (`puts` with no
//!   arguments, a method called with no receiver, parentheses or arguments)
//!   looks like a local variable and is not recorded.

use std::collections::HashSet;

use mct_core::{
    LanguageParser, ParseError, ParsedFile, RelationKind, SourceFile, SymbolId, SymbolKind,
    MAX_TRAVERSAL_DEPTH,
};
use mct_tree_sitter::{location, module_location, module_name, parse_tree, ParseBuilder};
use tree_sitter::Node;

pub struct RubyParser;

impl LanguageParser for RubyParser {
    fn language_id(&self) -> &'static str {
        "ruby"
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        &["rb"]
    }

    fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError> {
        let tree = parse_tree(&tree_sitter_ruby::LANGUAGE.into(), file)?;
        let root = tree.root_node();
        let mut walker = Walker {
            source: &file.contents,
            out: ParseBuilder::new(),
            seen: HashSet::new(),
        };
        let module = walker.out.push_symbol(
            module_name(&file.relative_path, &[".rb"]),
            SymbolKind::Module,
            module_location(root),
            None,
        );
        let ctx = Ctx {
            owner: module,
            parent: None,
            local: false,
        };
        walker.visit_children(root, ctx, 0);
        Ok(walker.out.finish())
    }
}

#[derive(Clone, Copy)]
struct Ctx<'s> {
    /// The enclosing method, type or file module: calls attach to it.
    owner: SymbolId,
    /// The class or module whose members are being listed.
    parent: Option<&'s str>,
    /// Inside a method body: nested `def` and constants are not symbols.
    local: bool,
}

struct Walker<'a> {
    source: &'a str,
    out: ParseBuilder,
    /// Fields and globals already given a row, as `(parent, name)`.
    seen: HashSet<(Option<String>, String)>,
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
            "class" | "module" if !ctx.local => self.type_declaration(node, ctx, depth),
            "singleton_class" if !ctx.local => {
                // `class << self`: its methods belong to the enclosing type.
                self.visit_children(node, ctx, depth);
            }
            "method" | "singleton_method" if !ctx.local => self.method(node, ctx, depth),
            "assignment" => self.assignment(node, ctx, depth),
            "call" => self.call(node, ctx, depth),
            _ => self.visit_children(node, ctx, depth),
        }
    }

    fn type_declaration(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let Some(name_node) = node.child_by_field_name("name") else {
            return;
        };
        let name = last_segment(self.text(name_node));
        let kind = if node.kind() == "module" {
            SymbolKind::Module
        } else {
            SymbolKind::Class
        };
        let id = self.out.push_symbol(
            name.to_string(),
            kind,
            location(node),
            ctx.parent.map(str::to_string),
        );
        if let Some(superclass) = node.child_by_field_name("superclass") {
            let target = superclass.named_child(0).unwrap_or(superclass);
            let target_name = last_segment(self.text(target)).to_string();
            self.out
                .push_relation(id, RelationKind::Extends, target_name, location(superclass));
        }
        let inside = Ctx {
            owner: id,
            parent: Some(name),
            local: false,
        };
        if let Some(body) = node.child_by_field_name("body") {
            self.visit_children(body, inside, depth + 1);
        }
    }

    fn method(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let Some(name) = node.child_by_field_name("name") else {
            return;
        };
        let kind = if ctx.parent.is_some() {
            SymbolKind::Method
        } else {
            SymbolKind::Function
        };
        let id = self.out.push_symbol(
            self.text(name).to_string(),
            kind,
            location(node),
            ctx.parent.map(str::to_string),
        );
        let inside = Ctx {
            owner: id,
            local: true,
            ..ctx
        };
        if let Some(body) = node.child_by_field_name("body") {
            self.visit_children(body, inside, depth + 1);
        }
    }

    fn assignment(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if let Some(left) = node.child_by_field_name("left") {
            match left.kind() {
                "constant" if !ctx.local => {
                    let kind = match node.child_by_field_name("right") {
                        Some(right) if defines_a_class(self, right) => SymbolKind::Class,
                        _ => SymbolKind::Constant,
                    };
                    self.out.push_symbol(
                        self.text(left).to_string(),
                        kind,
                        location(node),
                        ctx.parent.map(str::to_string),
                    );
                }
                "instance_variable" | "class_variable" if ctx.parent.is_some() => {
                    let name = self.text(left).trim_start_matches('@');
                    let name = if left.kind() == "class_variable" {
                        self.text(left)
                    } else {
                        name
                    };
                    self.field(name, node, ctx);
                }
                "global_variable" => {
                    let name = self.text(left).to_string();
                    if self.seen.insert((None, name.clone())) {
                        self.out
                            .push_symbol(name, SymbolKind::Variable, location(node), None);
                    }
                }
                _ => {}
            }
        }
        self.visit_children(node, ctx, depth);
    }

    /// One `Field` row per `(type, name)`, however many places set it.
    fn field(&mut self, name: &str, node: Node, ctx: Ctx) {
        let parent = ctx.parent.map(str::to_string);
        if self.seen.insert((parent.clone(), name.to_string())) {
            self.out
                .push_symbol(name.to_string(), SymbolKind::Field, location(node), parent);
        }
    }

    fn call(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let Some(method) = node.child_by_field_name("method") else {
            self.visit_children(node, ctx, depth);
            return;
        };
        let name = self.text(method);
        let receiver = node.child_by_field_name("receiver");
        if receiver.is_none() {
            match name {
                "require" | "require_relative" | "load" => {
                    self.import(node, ctx);
                    return;
                }
                "include" | "extend" | "prepend" => self.mixin(node, ctx),
                "attr_reader" | "attr_writer" | "attr_accessor" if ctx.parent.is_some() => {
                    self.attributes(node, ctx);
                }
                "define_method"
                    if ctx.parent.is_some()
                        && !ctx.local
                        && self.define_method(node, ctx, depth) =>
                {
                    return;
                }
                _ => {}
            }
        }
        let target = match receiver {
            Some(receiver) if name == "new" && is_constant(receiver) => {
                last_segment(self.text(receiver))
            }
            _ => name,
        };
        self.out.push_relation(
            ctx.owner,
            RelationKind::Calls,
            target.to_string(),
            location(node),
        );
        self.visit_children(node, ctx, depth);
    }

    fn arguments(&self, node: Node<'a>) -> Vec<Node<'a>> {
        let Some(list) = node.child_by_field_name("arguments") else {
            return Vec::new();
        };
        let mut cursor = list.walk();
        list.named_children(&mut cursor).collect()
    }

    fn import(&mut self, node: Node<'a>, ctx: Ctx<'a>) {
        let Some(first) = self.arguments(node).into_iter().next() else {
            return;
        };
        let mut cursor = first.walk();
        let content = first
            .named_children(&mut cursor)
            .find(|child| child.kind() == "string_content");
        if let (Some(content), "string") = (content, first.kind()) {
            let path = self.text(content).to_string();
            self.out
                .push_relation(ctx.owner, RelationKind::Imports, path, location(node));
        }
    }

    fn mixin(&mut self, node: Node<'a>, ctx: Ctx<'a>) {
        if ctx.parent.is_none() {
            return;
        }
        for argument in self.arguments(node) {
            if is_constant(argument) {
                let name = last_segment(self.text(argument)).to_string();
                self.out.push_relation(
                    ctx.owner,
                    RelationKind::Implements,
                    name,
                    location(argument),
                );
            }
        }
    }

    fn attributes(&mut self, node: Node<'a>, ctx: Ctx<'a>) {
        for argument in self.arguments(node) {
            if argument.kind() == "simple_symbol" {
                let name = self.text(argument).trim_start_matches(':');
                self.field(name, node, ctx);
            }
        }
    }

    /// `define_method(:name) { … }`: a method named by the symbol, owning the
    /// calls in its block. Returns false when the name is not a literal.
    fn define_method(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) -> bool {
        let Some(name) = self
            .arguments(node)
            .into_iter()
            .find(|argument| argument.kind() == "simple_symbol")
        else {
            return false;
        };
        let id = self.out.push_symbol(
            self.text(name).trim_start_matches(':').to_string(),
            SymbolKind::Method,
            location(node),
            ctx.parent.map(str::to_string),
        );
        let inside = Ctx {
            owner: id,
            local: true,
            ..ctx
        };
        if let Some(block) = node.child_by_field_name("block") {
            self.visit_children(block, inside, depth + 1);
        }
        true
    }
}

fn is_constant(node: Node) -> bool {
    matches!(node.kind(), "constant" | "scope_resolution")
}

/// `A::B::C` is the type `C`.
fn last_segment(text: &str) -> &str {
    text.rsplit("::").next().unwrap_or(text).trim()
}

/// `Struct.new(…)`, `Class.new(…)` and `Data.define(…)` define a class.
fn defines_a_class(walker: &Walker, right: Node) -> bool {
    if right.kind() != "call" {
        return false;
    }
    let receiver = right
        .child_by_field_name("receiver")
        .map(|node| walker.text(node));
    let method = right
        .child_by_field_name("method")
        .map(|node| walker.text(node));
    matches!(
        (receiver, method),
        (Some("Struct" | "Class"), Some("new")) | (Some("Data"), Some("define"))
    )
}
