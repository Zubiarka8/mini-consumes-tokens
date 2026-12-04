//! `LanguageParser` implementation for Ruby, via `tree-sitter-ruby`.
//!
//! - `class` becomes a `Class` and `module` a `Module`; both nest, and a
//!   member's parent is the innermost one. `Name = Struct.new(…)` (also
//!   `Class.new` and `Data.define`) is a `Class` too.
//! - `def` in a type is a `Method` of it; `def self.x` and `def` inside
//!   `class << self` are methods of the type as well; `def` at file scope is
//!   a `Function`. `define_method(:x)` is a method. A `def` inside a method
//!   is a `Function` whose parent is that method. A name bound to `->`,
//!   `lambda` or `proc` (also `Proc.new`) is a `Function` of the type, the
//!   file or the method it is bound in.
//! - A `def` and a named closure carry their header and parameters (see
//!   [`details`]); Ruby writes no types, so none has a return type.
//! - Fields are `attr_reader`/`attr_writer`/`attr_accessor` names, `@x`
//!   assigned in a method and `@@x` class variables, one row per name.
//!   Constants are `Constant`s, `$x` globals are `Variable`s. Parameters and
//!   locals of a method (assignments, multiple assignment, `for` and block
//!   variables) are `Variable`s of that method.
//! - `class A < B` is `Extends`; `include`, `extend` and `prepend` are
//!   `Implements`. `require`, `require_relative` and `load` are `Imports`
//!   of the required file's module (`'lib/cart'` imports `cart`).
//!   `require_relative` is pinned to the file next to the requiring one;
//!   `require 'a/b'` only to a `b.rb` under a directory `a`.
//! - String literals and heredoc text are kept for exact-text search.
//! - A call records a `Calls` relation to the method name; `Foo.new` calls
//!   `Foo`; `super` and `super(…)` call `super`. A bare word that is not a call syntactically (`puts` with no
//!   arguments, a method called with no receiver, parentheses or arguments)
//!   looks like a local variable and is not recorded.

mod details;
mod literals;
pub mod tokens;

use std::collections::HashSet;

use mct_core::{
    LanguageParser, ParseError, ParsedFile, RelationKind, RelationTarget, SourceFile, SymbolId,
    SymbolKind, MAX_TRAVERSAL_DEPTH,
};
use mct_tree_sitter::{
    location, module_location, module_name, parse_tree, LocalGrammar, ParseBuilder,
};
use tree_sitter::Node;

pub use tokens::RubyTokenSource;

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
            path: &file.relative_path,
            targets: Vec::new(),
            out: ParseBuilder::new(),
            seen: HashSet::new(),
            closures: HashSet::new(),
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
            callable: None,
            local: false,
        };
        walker.visit_children(root, ctx, 0);
        let mut parsed = walker.out.finish();
        parsed.relation_targets = walker.targets;
        parsed.literals = literals::collect(root, &file.contents);
        Ok(parsed)
    }
}

#[derive(Clone, Copy)]
struct Ctx<'s> {
    /// The enclosing method, type or file module: calls attach to it.
    owner: SymbolId,
    /// The class or module whose members are being listed.
    parent: Option<&'s str>,
    /// The method or function whose body this is: a `def` or a named
    /// closure inside it is its nested function.
    callable: Option<&'s str>,
    /// Inside a method body: nested `def` and constants are not symbols.
    local: bool,
}

struct Walker<'a> {
    source: &'a str,
    /// The file's repository-relative path, for `require_relative`.
    path: &'a str,
    /// Resolution evidence of the import relations.
    targets: Vec<RelationTarget>,
    out: ParseBuilder,
    /// Fields and globals already given a row, as `(parent, name)`.
    seen: HashSet<(Option<String>, String)>,
    /// Names bound to a closure in the method being walked: they are its
    /// nested functions, not also its locals.
    closures: HashSet<&'a str>,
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
            "method" | "singleton_method" => self.method(node, ctx, depth),
            "assignment" if self.closure(node, ctx, depth) => {}
            "assignment" => self.assignment(node, ctx, depth),
            "super" if !is_call_method(node) => {
                self.out.push_relation(
                    ctx.owner,
                    RelationKind::Calls,
                    "super".to_string(),
                    location(node),
                );
            }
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
            callable: None,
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
        let name = self.text(name);
        let (kind, parent) = match (ctx.local, ctx.callable, ctx.parent) {
            // A `def` inside a method: its nested function.
            (true, Some(outer), _) => (SymbolKind::Function, Some(outer)),
            (_, _, Some(owner)) => (SymbolKind::Method, Some(owner)),
            _ => (SymbolKind::Function, None),
        };
        let id = self.out.push_symbol(
            name.to_string(),
            kind,
            location(node),
            parent.map(str::to_string),
        );
        self.out
            .push_detail(details::method_detail(node, id, self.source));
        let parameters: Vec<Node> = node.child_by_field_name("parameters").into_iter().collect();
        self.out.push_parameters(&parameters, self.source, id);
        let inside = Ctx {
            owner: id,
            callable: Some(name),
            local: true,
            ..ctx
        };
        if let Some(body) = node.child_by_field_name("body") {
            self.body(body, inside, id, depth);
        }
    }

    /// Walks a method or closure body, then records its locals: what it
    /// binds, except the names bound to a closure (nested functions).
    fn body(&mut self, body: Node<'a>, inside: Ctx<'a>, id: SymbolId, depth: u32) {
        let outer = std::mem::take(&mut self.closures);
        if body.kind() == "body_statement" || body.kind() == "block_body" {
            self.visit_children(body, inside, depth + 1);
        } else {
            self.visit(body, inside, depth + 1);
        }
        let closures = std::mem::replace(&mut self.closures, outer);
        self.out
            .push_locals(body, self.source, &LOCALS, id, &closures);
    }

    /// `name = ->(x) { … }`, `name = lambda { |x| … }`, `proc` or
    /// `Proc.new`: a `Function` named by the local, owning the calls of its
    /// body. Returns false when `node` binds no closure.
    fn closure(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) -> bool {
        let (Some(left), Some(right)) = (
            node.child_by_field_name("left"),
            node.child_by_field_name("right"),
        ) else {
            return false;
        };
        if left.kind() != "identifier" {
            return false;
        }
        let Some((parameters, body)) = closure_parts(self, right) else {
            return false;
        };
        let name = self.text(left);
        let parent = if ctx.local { ctx.callable } else { ctx.parent };
        let id = self.out.push_symbol(
            name.to_string(),
            SymbolKind::Function,
            location(node),
            parent.map(str::to_string),
        );
        if ctx.local {
            self.closures.insert(name);
        }
        self.out
            .push_detail(details::closure_detail(node, parameters, id, self.source));
        let list: Vec<Node> = parameters.into_iter().collect();
        self.out.push_parameters(&list, self.source, id);
        let inside = Ctx {
            owner: id,
            callable: Some(name),
            local: true,
            ..ctx
        };
        if let Some(body) = body {
            self.body(body, inside, id, depth);
        }
        true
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
            let spec = self.text(content).trim();
            let relative = node
                .child_by_field_name("method")
                .is_some_and(|m| self.text(m) == "require_relative");
            self.require(ctx.owner, spec, relative, location(node));
        }
    }

    /// An `Imports` relation to the module of the file `spec` names, with
    /// the evidence that pins it: the exact path for `require_relative`,
    /// the parent directory's name for a nested `require 'a/b'`.
    fn require(&mut self, owner: SymbolId, spec: &str, relative: bool, at: mct_core::Location) {
        let file = if spec.ends_with(".rb") {
            spec.to_string()
        } else {
            format!("{spec}.rb")
        };
        let mut segments = file.trim_end_matches(".rb").rsplit('/');
        let Some(name) = segments.next().filter(|n| !n.is_empty()) else {
            return;
        };
        let directory = segments
            .next()
            .filter(|d| !d.is_empty() && *d != "." && *d != "..");
        let target = if relative {
            mct_core::resolve_reference_path(self.path, &format!("./{file}")).map(|path| {
                RelationTarget {
                    path: Some(path),
                    kind: Some(SymbolKind::Module),
                    ..Default::default()
                }
            })
        } else {
            Some(RelationTarget {
                module: directory.map(str::to_string),
                kind: Some(SymbolKind::Module),
                ..Default::default()
            })
        };
        let relation = self.out.relation_count();
        self.out
            .push_relation(owner, RelationKind::Imports, name.to_string(), at);
        if let Some(target) = target {
            self.targets.push(RelationTarget { relation, ..target });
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

/// Local bindings of a method body. A nested `def`, class or module opens
/// its own scope; a block does not (its variables join the method, as an
/// anonymous callback's do in every parser).
const LOCALS: LocalGrammar = LocalGrammar {
    opens_scope: |node| {
        matches!(
            node.kind(),
            "method" | "singleton_method" | "class" | "module" | "singleton_class" | "lambda"
        ) || binds_a_closure(node)
    },
    names: local_names,
};

fn local_names<'t>(node: Node<'t>, _: &str, out: &mut Vec<Node<'t>>) {
    match node.kind() {
        "assignment" | "operator_assignment" => {
            if let Some(left) = node.child_by_field_name("left") {
                identifiers(left, out);
            }
        }
        "for" => {
            if let Some(pattern) = node.child_by_field_name("pattern") {
                identifiers(pattern, out);
            }
        }
        "block_parameters" => identifiers(node, out),
        _ => {}
    }
}

/// `x`, or each name of `a, (b, *c)`.
fn identifiers<'t>(node: Node<'t>, out: &mut Vec<Node<'t>>) {
    match node.kind() {
        "identifier" => out.push(node),
        "left_assignment_list"
        | "mlhs"
        | "destructured_left_assignment"
        | "rest_assignment"
        | "block_parameters"
        | "destructured_parameter"
        | "splat_parameter"
        | "optional_parameter" => {
            let mut cursor = node.walk();
            let children: Vec<Node<'t>> = node.named_children(&mut cursor).collect();
            for child in children {
                if node.kind() == "optional_parameter"
                    && node.child_by_field_name("value") == Some(child)
                {
                    continue;
                }
                identifiers(child, out);
            }
        }
        _ => {}
    }
}

/// An assignment of `-> {}`, or of a receiver-less or constant-receiver
/// call with a block (`lambda {}`, `proc {}`, `Proc.new {}`): the closure is
/// a nested function, so what its block binds is not the method's. Without
/// the source the method name is not checked, so `x = build { |a| … }`
/// counts too.
fn binds_a_closure(node: Node) -> bool {
    if node.kind() != "assignment" {
        return false;
    }
    let left_is_name = node
        .child_by_field_name("left")
        .is_some_and(|left| left.kind() == "identifier");
    let Some(right) = node.child_by_field_name("right") else {
        return false;
    };
    left_is_name
        && match right.kind() {
            "lambda" => true,
            "call" => {
                right.child_by_field_name("block").is_some()
                    && right
                        .child_by_field_name("receiver")
                        .is_none_or(|r| r.kind() == "constant")
            }
            _ => false,
        }
}

/// `super` as the method of a `call` (`super(a)`) is recorded by the call.
fn is_call_method(node: Node) -> bool {
    node.parent().is_some_and(|parent| {
        parent.kind() == "call" && parent.child_by_field_name("method") == Some(node)
    })
}

/// The parameter list and body of a closure literal: `->(x) { … }`, or
/// `lambda`/`proc`/`Proc.new` with a block.
fn closure_parts<'t>(
    walker: &Walker,
    right: Node<'t>,
) -> Option<(Option<Node<'t>>, Option<Node<'t>>)> {
    match right.kind() {
        "lambda" => Some((
            right.child_by_field_name("parameters"),
            right.child_by_field_name("body"),
        )),
        "call" => {
            let method = right.child_by_field_name("method").map(|n| walker.text(n));
            let receiver = right
                .child_by_field_name("receiver")
                .map(|n| walker.text(n));
            let closure = matches!(
                (receiver, method),
                (None, Some("lambda" | "proc")) | (Some("Proc"), Some("new"))
            );
            let block = right.child_by_field_name("block").filter(|_| closure)?;
            Some((
                block.child_by_field_name("parameters"),
                block.child_by_field_name("body"),
            ))
        }
        _ => None,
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
