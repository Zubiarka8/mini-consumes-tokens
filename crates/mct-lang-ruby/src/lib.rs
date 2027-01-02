//! `LanguageParser` implementation for Ruby, via `tree-sitter-ruby`.
//!
//! - `class` becomes a `Class` and `module` a `Module`; both nest, and a
//!   member's parent is the innermost one. `Name = Struct.new(…)` (also
//!   `Class.new` and `Data.define`) is a `Class` too, and `Module.new` a
//!   `Module`; what its block defines belongs to it, and the members given to
//!   `Struct.new` or `Data.define` are its fields.
//! - `def` in a type is a `Method` of it; `def self.x` and `def` inside
//!   `class << self` are methods of the type as well; `def` at file scope is
//!   a `Function`. `define_method(:x)` is a method. A `def` inside a method
//!   is a `Function` whose parent is that method. A name bound to `->`,
//!   `lambda` or `proc` (also `Proc.new`) is a `Function` of the type, the
//!   file or the method it is bound in.
//! - `alias new old` and `alias_method :new, :old` are a `Method` (or a
//!   `Function`) named `new` with a reference to `old`.
//! - A `def` and a named closure carry their header and parameters (see
//!   [`details`]); Ruby writes no types, so none has a return type.
//! - Fields are `attr_reader`/`attr_writer`/`attr_accessor` names, `@x`
//!   assigned in a method and `@@x` class variables, one row per name. The
//!   `@x ||= …` of a method `x` is that method's cache and gets no row.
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
//!   `Foo`; `super` and `super(…)` call `super`; `map(&:name)` calls `name`.
//!   A bare word is a call unless the text before it binds a local of that
//!   name (see [`scope`]). A call on `self`, written or implied, is pinned to
//!   the method or accessor when the type defines it in the same file, for
//!   instances or for the type itself as `self` is one or the other. One that
//!   the type defines only for the other is never more than a candidate.
//! - Any other use of a constant is a `References` to its last segment, and
//!   so is a symbol given to a call on `self` (`before_action :check`) that
//!   names a method the type defines in the same file. `method(:x)` and
//!   `send(:x)` always refer to `x`.

mod details;
mod literals;
mod scope;
pub mod tokens;

use std::collections::{HashMap, HashSet};

use mct_core::{
    LanguageParser, ParseError, ParsedFile, RelationKind, RelationTarget, SourceFile, SymbolId,
    SymbolKind, MAX_TRAVERSAL_DEPTH,
};
use mct_tree_sitter::{
    location, module_location, module_name, parse_tree, LocalGrammar, ParseBuilder,
};
use scope::{bound_names, named_groups, Scopes};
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
            scopes: Scopes::new(),
            methods: HashSet::new(),
            accessors: HashSet::new(),
            extended: HashSet::new(),
            exported: HashSet::new(),
            exporting: false,
            self_calls: Vec::new(),
            symbol_arguments: Vec::new(),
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
            receiver: Receiver::Instance,
            defines_on: Receiver::Instance,
            in_body_block: false,
        };
        walker.visit_children(root, ctx, 0);
        walker.pin_self_uses();
        let mut parsed = walker.out.finish();
        parsed.relation_targets = walker.targets;
        parsed.literals = literals::collect(root, &file.contents);
        Ok(parsed)
    }
}

/// Whose methods: what `self` is somewhere, or what a `def` there adds to.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Receiver<'s> {
    /// An instance of the enclosing type, or any object in the file's body.
    Instance,
    /// The enclosing type itself.
    Type,
    /// Another object, which has none of the methods of the enclosing type:
    /// the `x` of `class << x` and `def x.y`. A constant is known by its name;
    /// any other expression may be a new object each time, so by its position.
    Object(&'s str, usize),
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
    /// What `self` is here.
    receiver: Receiver<'s>,
    /// What a `def` here defines a method of.
    defines_on: Receiver<'s>,
    /// In a block in the body of a type, which often runs on an instance
    /// (`helpers { total }`).
    in_body_block: bool,
}

impl Ctx<'_> {
    /// Directly in `class A` or `module A`, not in `class << self` or a method.
    fn is_type_body(self) -> bool {
        self.parent.is_some() && self.receiver == Receiver::Type && !self.local
    }
}

/// What a call on `self` names.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Callee<'a> {
    parent: Option<&'a str>,
    name: &'a str,
    /// What it is called on. Never `Type` outside a type.
    receiver: Receiver<'a>,
}

impl<'a> Callee<'a> {
    /// `name` called on the `self` of `ctx`.
    fn called(ctx: Ctx<'a>, name: &'a str) -> Self {
        Self::at(ctx, name, ctx.receiver)
    }

    /// `name` defined where `ctx` is.
    fn defined(ctx: Ctx<'a>, name: &'a str) -> Self {
        Self::at(ctx, name, ctx.defines_on)
    }

    fn at(ctx: Ctx<'a>, name: &'a str, receiver: Receiver<'a>) -> Self {
        let receiver = match receiver {
            Receiver::Type if ctx.parent.is_none() => Receiver::Instance,
            receiver => receiver,
        };
        Self {
            parent: ctx.parent,
            name,
            receiver,
        }
    }

    /// The instance method of the same name.
    fn on_instance(self) -> Self {
        Self {
            receiver: Receiver::Instance,
            ..self
        }
    }

    fn on_other_level(self) -> Self {
        let receiver = match self.receiver {
            Receiver::Instance if self.parent.is_some() => Receiver::Type,
            Receiver::Type => Receiver::Instance,
            receiver => receiver,
        };
        Self { receiver, ..self }
    }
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
    /// Locals bound so far where the walk is.
    scopes: Scopes<'a>,
    /// The methods each type defines, and the functions of the file.
    methods: HashSet<Callee<'a>>,
    /// The fields that can be called: accessors and struct members, unlike a
    /// bare `@x`.
    accessors: HashSet<Callee<'a>>,
    /// Modules whose instance methods all answer on the module too
    /// (`extend self`).
    extended: HashSet<&'a str>,
    /// The instance methods `module_function` copies to the module.
    exported: HashSet<(&'a str, &'a str)>,
    /// A `module_function` without arguments covers what the rest of the
    /// module's body defines, until a bare `public` or `private`.
    exporting: bool,
    /// Calls on `self`, by relation, and whether it is surely on the level of
    /// the callee.
    self_calls: Vec<(usize, Callee<'a>, bool)>,
    /// Symbols given to a call on `self`: who passes them, the enclosing type
    /// and the symbol node. Only the whole file tells which name a method.
    symbol_arguments: Vec<(SymbolId, Callee<'a>, Node<'a>)>,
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
            "singleton_class" => {
                let Some(value) = node.child_by_field_name("value") else {
                    return;
                };
                self.visit(value, ctx, depth + 1);
                let inside = Ctx {
                    // The singleton class, which is no one's `self` elsewhere.
                    receiver: Receiver::Object("", node.start_byte()),
                    defines_on: self.receiver(value, ctx),
                    ..ctx
                };
                if let Some(body) = node.child_by_field_name("body") {
                    self.in_new_scope(|walker| walker.visit_children(body, inside, depth + 1));
                }
            }
            "method" | "singleton_method" => self.method(node, ctx, depth),
            "assignment" if self.closure(node, ctx, depth) => {}
            "assignment" | "operator_assignment" => self.assignment(node, ctx, depth),
            "super" if !is_call_method(node) => {
                self.calls(ctx, "super", node);
            }
            "call" => self.call(node, ctx, depth),
            "identifier" => self.bare_word(node, ctx),
            "constant" | "scope_resolution" => self.constant(node, ctx, depth),
            "alias" => self.alias(
                node,
                node.child_by_field_name("name"),
                node.child_by_field_name("alias"),
                ctx,
            ),
            "undef" => {}
            // The braces of `->(x) { … }` share the scope of its parameters.
            "block" | "do_block" if node.parent().is_some_and(|p| p.kind() == "lambda") => {
                self.visit_children(node, ctx, depth);
            }
            "block" | "do_block" | "lambda" => {
                self.scopes
                    .enter(node.child_by_field_name("parameters").is_some());
                let inside = Ctx {
                    in_body_block: ctx.in_body_block
                        || (ctx.receiver != Receiver::Instance && !ctx.local),
                    ..ctx
                };
                self.visit_children(node, inside, depth);
                self.scopes.leave();
            }
            "method_parameters" | "lambda_parameters" | "block_parameters" => {
                self.parameters(node, ctx, depth);
            }
            "exception_variable" => {
                self.bind(node);
                self.visit_children(node, ctx, depth);
            }
            "for" | "in_clause" | "match_pattern" | "test_pattern" => {
                let pattern = node.child_by_field_name("pattern");
                let mut cursor = node.walk();
                let children: Vec<Node<'a>> = node.named_children(&mut cursor).collect();
                for child in children {
                    if Some(child) == pattern {
                        self.bind(child);
                    }
                    self.visit(child, ctx, depth + 1);
                }
            }
            // `map(&:name)` calls `name` on each element.
            "block_argument" => {
                let symbol = node
                    .named_child(0)
                    .filter(|value| value.kind() == "simple_symbol");
                let name = symbol.map(|symbol| self.text(symbol).trim_start_matches(':'));
                match name {
                    Some(name) if name.starts_with(|c: char| c.is_alphabetic() || c == '_') => {
                        self.calls(ctx, name, node);
                    }
                    _ => self.visit_children(node, ctx, depth),
                }
            }
            // `{name:}` reads `name`.
            "pair" if node.child_by_field_name("value").is_none() => {
                if let Some(key) = node.child_by_field_name("key") {
                    if self.text(key).starts_with(char::is_uppercase) {
                        self.refers(ctx.owner, self.text(key), key);
                    } else {
                        self.bare_word(key, ctx);
                    }
                }
            }
            "binary" => {
                let regex = node
                    .child_by_field_name("left")
                    .filter(|left| left.kind() == "regex");
                let matches = node
                    .child_by_field_name("operator")
                    .is_some_and(|operator| operator.kind() == "=~");
                // Ruby binds nothing when the regex has an interpolation.
                let literal = regex.filter(|regex| {
                    let mut cursor = regex.walk();
                    let whole = regex
                        .named_children(&mut cursor)
                        .all(|part| part.kind() != "interpolation");
                    whole
                });
                if let (Some(regex), true) = (literal, matches) {
                    for name in named_groups(self.text(regex)) {
                        self.scopes.bind(name);
                    }
                }
                self.visit_children(node, ctx, depth);
            }
            _ => self.visit_children(node, ctx, depth),
        }
    }

    /// Runs `walk` where no local of the surrounding code is visible.
    fn in_new_scope(&mut self, walk: impl FnOnce(&mut Self)) {
        let outer = std::mem::replace(&mut self.scopes, Scopes::new());
        walk(self);
        self.scopes = outer;
    }

    /// Binds the locals an assignment target, parameter or pattern names.
    fn bind(&mut self, node: Node<'a>) {
        let mut names = Vec::new();
        bound_names(node, &mut names);
        for name in names {
            let name = self.text(name);
            self.scopes.bind(name);
        }
    }

    /// Binds each parameter after walking its default, which may read the
    /// parameters before it.
    fn parameters(&mut self, list: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let mut cursor = list.walk();
        let parameters: Vec<Node<'a>> = list.named_children(&mut cursor).collect();
        for parameter in parameters {
            if let Some(default) = parameter.child_by_field_name("value") {
                self.visit(default, ctx, depth + 1);
            }
            self.bind(parameter);
        }
    }

    fn calls(&mut self, ctx: Ctx<'a>, name: &str, at: Node) {
        self.out.push_relation(
            ctx.owner,
            RelationKind::Calls,
            name.to_string(),
            location(at),
        );
    }

    fn self_call(&mut self, ctx: Ctx<'a>, name: &'a str, at: Node<'a>) {
        self.visibility(ctx, name, at);
        self.self_calls.push((
            self.out.relation_count(),
            Callee::called(ctx, name),
            !ctx.in_body_block,
        ));
        self.calls(ctx, name, at);
    }

    /// What `module_function`, `public` and the like do in the body of a type.
    fn visibility(&mut self, ctx: Ctx<'a>, name: &str, at: Node<'a>) {
        let Some(parent) = ctx.parent.filter(|_| ctx.is_type_body()) else {
            return;
        };
        let exports = match name {
            "module_function" => true,
            "public" | "private" | "protected" => false,
            _ => return,
        };
        let mut pending = self.arguments(at);
        if pending.is_empty() {
            self.exporting = exports;
        }
        while let Some(argument) = pending.pop().filter(|_| exports) {
            let name = match argument.kind() {
                "simple_symbol" => Some(self.text(argument).trim_start_matches(':')),
                "string" => argument.named_child(0).map(|content| self.text(content)),
                // `module_function def x` is given the name `def` returns.
                "method" => argument
                    .child_by_field_name("name")
                    .map(|name| self.text(name)),
                "array" => {
                    let mut cursor = argument.walk();
                    pending.extend(argument.named_children(&mut cursor));
                    None
                }
                _ => None,
            };
            self.exported.extend(name.map(|name| (parent, name)));
        }
    }

    /// What the `x` of `class << x` or `def x.y` is.
    fn receiver(&self, object: Node<'a>, ctx: Ctx<'a>) -> Receiver<'a> {
        let name = self.text(object);
        if object.kind() == "self" {
            ctx.receiver
        } else if !is_constant(object) {
            Receiver::Object(name, object.start_byte())
        } else if ctx.parent == Some(last_segment(name)) {
            Receiver::Type
        } else {
            Receiver::Object(name, 0)
        }
    }

    /// Records that `receiver` has a method `name`.
    fn defines(&mut self, ctx: Ctx<'a>, name: &'a str, receiver: Receiver<'a>) {
        self.methods.insert(Callee::at(ctx, name, receiver));
        if self.exporting && receiver == Receiver::Instance && ctx.is_type_body() {
            self.exported
                .extend(ctx.parent.map(|parent| (parent, name)));
        }
    }

    /// Runs `walk` over a body of its own, where no `module_function` of the
    /// code around it holds.
    fn in_type_body(&mut self, walk: impl FnOnce(&mut Self)) {
        let outer = std::mem::replace(&mut self.exporting, false);
        walk(self);
        self.exporting = outer;
    }

    fn refers(&mut self, from: SymbolId, name: &str, at: Node) {
        self.out.push_relation(
            from,
            RelationKind::References,
            name.to_string(),
            location(at),
        );
    }

    /// A word with no receiver, parentheses or arguments: a local when one is
    /// bound, else a call. `__FILE__` is a literal the grammar reads as a word.
    fn bare_word(&mut self, node: Node<'a>, ctx: Ctx<'a>) {
        let name = self.text(node);
        let literal = matches!(name, "__FILE__" | "__LINE__" | "__ENCODING__");
        if !literal && !self.scopes.binds(name) {
            self.self_call(ctx, name, node);
        }
    }

    /// `A::B` uses `B`, and `A` too.
    fn constant(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        self.refers(ctx.owner, last_segment(self.text(node)), node);
        self.visit_scope(node, ctx, depth);
    }

    /// The `A` of an `A::B` whose `B` already has its own relation.
    fn visit_scope(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if let Some(scope) = node.child_by_field_name("scope") {
            self.visit(scope, ctx, depth + 1);
        }
    }

    /// `alias new old` or `alias_method :new, :old`, in a type or the file.
    fn alias(
        &mut self,
        node: Node<'a>,
        new: Option<Node<'a>>,
        old: Option<Node<'a>>,
        ctx: Ctx<'a>,
    ) {
        let (Some(new), Some(old)) = (new, old) else {
            return;
        };
        if ctx.local || new.kind() == "global_variable" {
            return;
        }
        let kind = match ctx.parent {
            Some(_) => SymbolKind::Method,
            None => SymbolKind::Function,
        };
        let id = self.out.push_symbol(
            self.text(new).trim_start_matches(':').to_string(),
            kind,
            location(node),
            ctx.parent.map(str::to_string),
        );
        self.methods
            .insert(Callee::defined(ctx, self.text(new).trim_start_matches(':')));
        let old_name = self.text(old).trim_start_matches(':');
        self.self_calls.push((
            self.out.relation_count(),
            Callee::defined(ctx, old_name),
            !ctx.in_body_block,
        ));
        self.refers(id, old_name, old);
    }

    /// Pins each call on `self` to what the enclosing type defines in this
    /// file, and records the symbols that name one of its methods.
    fn pin_self_uses(&mut self) {
        for (from, callee, node) in std::mem::take(&mut self.symbol_arguments) {
            // `private_class_method :x` names one of the other level.
            let defined = [callee, callee.on_other_level()]
                .into_iter()
                .find(|callee| self.methods.contains(callee));
            if let Some(callee) = defined {
                self.self_calls
                    .push((self.out.relation_count(), callee, true));
                self.refers(from, callee.name, node);
            }
        }
        let named: HashSet<_> = self.methods.iter().map(|m| (m.parent, m.name)).collect();
        let mut pins = Vec::new();
        for (relation, callee, sure) in std::mem::take(&mut self.self_calls) {
            let kind_of = |callee: Callee| {
                if self.methods.contains(&callee) {
                    Some(match callee.parent {
                        Some(_) => SymbolKind::Method,
                        None => SymbolKind::Function,
                    })
                } else {
                    self.accessors
                        .contains(&callee)
                        .then_some(SymbolKind::Field)
                }
            };
            // A function of the file is within reach of every `self`.
            let function = Callee {
                parent: None,
                ..callee.on_instance()
            };
            let shared = match callee.parent {
                Some(parent) => {
                    callee.receiver == Receiver::Type
                        && (self.extended.contains(parent)
                            || self.exported.contains(&(parent, callee.name)))
                }
                None => true,
            };
            let found =
                kind_of(callee).or_else(|| shared.then(|| kind_of(callee.on_instance())).flatten());
            let Some(kind) = found else {
                // The name is a method of something else here: the other level
                // of the type, or another object. Finding that method by name
                // proves nothing: `member` keeps a single candidate ambiguous.
                if sure
                    && named.contains(&(callee.parent, callee.name))
                    && !self.methods.contains(&function)
                {
                    self.targets.push(RelationTarget {
                        relation,
                        member: true,
                        ..Default::default()
                    });
                }
                continue;
            };
            pins.push((relation, callee, kind));
        }
        if pins.is_empty() {
            return;
        }
        // The file, name and kind are enough when they name one symbol. A
        // type's name as well would make the index resolve the call again
        // whenever a relative of the type changes.
        let mut same: HashMap<(&str, SymbolKind), u32> = HashMap::new();
        for symbol in self.out.symbols() {
            *same.entry((&symbol.name, symbol.kind)).or_default() += 1;
        }
        for (relation, callee, kind) in pins {
            let alone = same.get(&(callee.name, kind)) == Some(&1);
            self.targets.push(RelationTarget {
                relation,
                qualifier: callee.parent.filter(|_| !alone).map(str::to_string),
                path: Some(self.path.to_string()),
                kind: Some(kind),
                ..Default::default()
            });
        }
    }

    fn type_declaration(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let Some(name_node) = node.child_by_field_name("name") else {
            return;
        };
        self.visit_scope(name_node, ctx, depth);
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
        let inside = Ctx {
            owner: id,
            parent: Some(name),
            callable: None,
            local: false,
            receiver: Receiver::Type,
            defines_on: Receiver::Instance,
            in_body_block: false,
        };
        if let Some(superclass) = node.child_by_field_name("superclass") {
            self.superclass(superclass, inside, depth + 1);
        }
        if let Some(body) = node.child_by_field_name("body") {
            self.in_type_body(|walker| {
                walker.in_new_scope(|walker| walker.visit_children(body, inside, depth + 1));
            });
        }
    }

    /// `< Base`, `< Base[7.0]` or `< Struct.new(:a)`; any other expression
    /// names no class.
    fn superclass(&mut self, node: Node<'a>, inside: Ctx<'a>, depth: u32) {
        let Some(value) = node.named_child(0) else {
            return;
        };
        let (base, rest) = match value.kind() {
            "element_reference" => {
                let object = value.child_by_field_name("object");
                let mut cursor = value.walk();
                let indexes: Vec<Node<'a>> = value.named_children(&mut cursor).skip(1).collect();
                if object.is_some_and(is_constant) {
                    for index in indexes {
                        self.visit(index, inside, depth);
                    }
                }
                (object, None)
            }
            "call" if class_builder(self, value).is_some() => {
                (value.child_by_field_name("receiver"), Some(value))
            }
            _ => (Some(value), None),
        };
        let Some(base) = base.filter(|base| is_constant(*base)) else {
            self.visit(value, inside, depth);
            return;
        };
        self.out.push_relation(
            inside.owner,
            RelationKind::Extends,
            last_segment(self.text(base)).to_string(),
            location(node),
        );
        self.visit_scope(base, inside, depth);
        if let Some(call) = rest {
            self.built_class(call, inside, inside, depth);
        }
    }

    /// The call of `Name = Struct.new(:a) do … end` and the like: its members
    /// are fields of the class, its superclass the base, and its block the
    /// body. `inside` is the class, `ctx` the code around it.
    fn built_class(&mut self, call: Node<'a>, inside: Ctx<'a>, ctx: Ctx<'a>, depth: u32) {
        let Some((target, builder)) = class_builder(self, call) else {
            return;
        };
        self.calls(ctx, target, call);
        for argument in self.arguments(call) {
            if argument.kind() == "simple_symbol" && matches!(builder, "Struct" | "Data") {
                self.accessor(argument, inside);
            } else if builder == "Class" && is_constant(argument) {
                self.out.push_relation(
                    inside.owner,
                    RelationKind::Extends,
                    last_segment(self.text(argument)).to_string(),
                    location(argument),
                );
                self.visit_scope(argument, ctx, depth);
            } else {
                self.visit(argument, ctx, depth + 1);
            }
        }
        if let Some(block) = call.child_by_field_name("block") {
            self.in_type_body(|walker| walker.visit(block, inside, depth + 1));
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
        // The object of `def self.x` is no use of anything; any other is code.
        let object = node.child_by_field_name("object");
        if let Some(object) = object.filter(|object| object.kind() != "self") {
            self.visit(object, ctx, depth + 1);
        }
        let receiver = object.map_or(ctx.defines_on, |object| self.receiver(object, ctx));
        if !ctx.local {
            self.defines(ctx, name, receiver);
        }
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
            receiver,
            defines_on: Receiver::Instance,
            in_body_block: false,
            ..ctx
        };
        self.in_new_scope(|walker| {
            if let Some(list) = node.child_by_field_name("parameters") {
                walker.visit(list, inside, depth + 1);
            }
            if let Some(body) = node.child_by_field_name("body") {
                walker.body(body, inside, id, depth);
            }
        });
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
        self.scopes.bind(name);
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
        self.scopes.enter(parameters.is_some());
        if let Some(parameters) = parameters {
            self.visit(parameters, inside, depth + 1);
        }
        if let Some(body) = body {
            self.body(body, inside, id, depth);
        }
        self.scopes.leave();
        true
    }

    fn assignment(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        let (Some(left), right) = (
            node.child_by_field_name("left"),
            node.child_by_field_name("right"),
        ) else {
            return;
        };
        self.bind(left);
        let class = right.filter(|right| {
            !ctx.local && is_constant(left) && class_builder(self, *right).is_some()
        });
        if let Some(call) = class {
            self.visit_scope(left, ctx, depth);
            let name = last_segment(self.text(left));
            let kind = match class_builder(self, call) {
                Some((_, "Module")) => SymbolKind::Module,
                _ => SymbolKind::Class,
            };
            let id = self.out.push_symbol(
                name.to_string(),
                kind,
                location(node),
                constant_parent(self, left, ctx),
            );
            let inside = Ctx {
                owner: id,
                parent: Some(name),
                callable: None,
                local: false,
                receiver: Receiver::Type,
                defines_on: Receiver::Instance,
                in_body_block: false,
            };
            self.built_class(call, inside, ctx, depth);
            return;
        }
        self.target(left, node, ctx, depth + 1);
        if let Some(right) = right {
            self.visit(right, ctx, depth + 1);
        }
    }

    /// One target of the assignment `node`, or each of a list: the constant,
    /// field or global it sets; a call or index in it is walked as code.
    fn target(&mut self, left: Node<'a>, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            return;
        }
        match left.kind() {
            "left_assignment_list" | "destructured_left_assignment" | "rest_assignment" => {
                let mut cursor = left.walk();
                let children: Vec<Node<'a>> = left.named_children(&mut cursor).collect();
                for child in children {
                    self.target(child, node, ctx, depth + 1);
                }
            }
            "constant" | "scope_resolution" => {
                if !ctx.local {
                    let parent = constant_parent(self, left, ctx);
                    self.out.push_symbol(
                        last_segment(self.text(left)).to_string(),
                        SymbolKind::Constant,
                        location(node),
                        parent,
                    );
                }
                self.visit_scope(left, ctx, depth);
            }
            "class_variable" if ctx.parent.is_some() => self.field(self.text(left), node, ctx),
            "instance_variable" if ctx.parent.is_some() => {
                let name = self.text(left).trim_start_matches('@');
                // `def x = @x ||= …`: a row would only compete with `x`.
                let cache = node.kind() == "operator_assignment" && ctx.callable == Some(name);
                if !cache {
                    self.field(name, node, ctx);
                }
            }
            "global_variable" => {
                let name = self.text(left).to_string();
                if self.seen.insert((None, name.clone())) {
                    self.out
                        .push_symbol(name, SymbolKind::Variable, location(node), None);
                }
            }
            _ => self.visit(left, ctx, depth),
        }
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
        let receiver = node.child_by_field_name("receiver");
        let Some(method) = node.child_by_field_name("method") else {
            // `f.(x)` is `f.call(x)`.
            self.calls(ctx, "call", node);
            self.visit_children(node, ctx, depth);
            return;
        };
        let name = self.text(method);
        let on_self = receiver.is_none_or(|receiver| receiver.kind() == "self");
        // Constants that get a relation of their own here.
        let mut named = Vec::new();
        if receiver.is_none() {
            match name {
                "require" | "require_relative" | "load" | "autoload" if self.import(node, ctx) => {
                    return;
                }
                "include" | "extend" | "prepend" => {
                    named = self.mixin(node, ctx);
                    let itself = self.arguments(node).iter().any(|a| a.kind() == "self");
                    if let (Some(parent), true) =
                        (ctx.parent, itself && name == "extend" && ctx.is_type_body())
                    {
                        self.extended.insert(parent);
                    }
                }
                "attr" | "attr_reader" | "attr_writer" | "attr_accessor"
                    if ctx.parent.is_some() =>
                {
                    self.attributes(node, ctx);
                }
                "alias_method" if ctx.parent.is_some() => {
                    if let [new, old] = self.arguments(node)[..] {
                        if new.kind() == "simple_symbol" && old.kind() == "simple_symbol" {
                            self.alias(node, Some(new), Some(old), ctx);
                        }
                    }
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
        match receiver {
            Some(receiver) if name == "new" && is_constant(receiver) => {
                self.calls(ctx, last_segment(self.text(receiver)), node);
                named.push(receiver);
            }
            _ if method.kind() == "super" => self.calls(ctx, name, node),
            _ if on_self => self.self_call(ctx, name, node),
            _ => self.calls(ctx, name, node),
        }
        // `send(:run)` names a method wherever it is defined; any other call
        // only when the type it is in defines one (`let(:cart)` does not).
        if matches!(name, "method" | "send" | "public_send" | "__send__") {
            let first = self.arguments(node).into_iter().next();
            if let Some(symbol) = first.filter(|first| first.kind() == "simple_symbol") {
                let used = self.text(symbol).trim_start_matches(':');
                if on_self {
                    self.self_calls.push((
                        self.out.relation_count(),
                        Callee::called(ctx, used),
                        !ctx.in_body_block,
                    ));
                }
                self.refers(ctx.owner, used, symbol);
            }
        } else if on_self && ctx.parent.is_some() && name != "alias_method" {
            self.symbols_given(node, ctx);
        }
        let mut cursor = node.walk();
        let children: Vec<Node<'a>> = node.named_children(&mut cursor).collect();
        for child in children {
            if child == method {
                continue;
            }
            if child.kind() == "argument_list" && !named.is_empty() {
                for argument in self.arguments(node) {
                    self.visit_unless_named(argument, &named, ctx, depth + 2);
                }
            } else {
                self.visit_unless_named(child, &named, ctx, depth + 1);
            }
        }
    }

    fn visit_unless_named(&mut self, node: Node<'a>, named: &[Node], ctx: Ctx<'a>, depth: u32) {
        if named.contains(&node) {
            self.visit_scope(node, ctx, depth);
        } else {
            self.visit(node, ctx, depth);
        }
    }

    /// Keeps the symbols `node` is given, directly, in a list or as an option
    /// (`only: [:show]`, `if: :ready?`), for [`Self::pin_self_uses`].
    fn symbols_given(&mut self, node: Node<'a>, ctx: Ctx<'a>) {
        let mut pending = self.arguments(node);
        while let Some(argument) = pending.pop() {
            match argument.kind() {
                "simple_symbol" => {
                    let name = self.text(argument).trim_start_matches(':');
                    // The body of a type names methods of its instances.
                    let callee = if ctx.local {
                        Callee::called(ctx, name)
                    } else {
                        Callee::defined(ctx, name)
                    };
                    self.symbol_arguments.push((ctx.owner, callee, argument));
                }
                "array" => {
                    let mut cursor = argument.walk();
                    pending.extend(argument.named_children(&mut cursor));
                }
                "pair" => pending.extend(argument.child_by_field_name("value")),
                _ => {}
            }
        }
    }

    fn arguments(&self, node: Node<'a>) -> Vec<Node<'a>> {
        let Some(list) = node.child_by_field_name("arguments") else {
            return Vec::new();
        };
        let mut cursor = list.walk();
        list.named_children(&mut cursor).collect()
    }

    /// Returns false when the call names no file literally.
    fn import(&mut self, node: Node<'a>, ctx: Ctx<'a>) -> bool {
        let method = node.child_by_field_name("method").map(|m| self.text(m));
        // `autoload :Cart, 'shop/cart'`
        let position = usize::from(method == Some("autoload"));
        let Some(file) = self
            .arguments(node)
            .get(position)
            .copied()
            .filter(|file| file.kind() == "string" && file.named_child_count() == 1)
        else {
            return false;
        };
        let Some(content) = file
            .named_child(0)
            .filter(|content| content.kind() == "string_content")
        else {
            return false;
        };
        self.require(
            ctx.owner,
            self.text(content).trim(),
            method == Some("require_relative"),
            location(node),
        );
        true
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

    /// Returns the modules mixed in.
    fn mixin(&mut self, node: Node<'a>, ctx: Ctx<'a>) -> Vec<Node<'a>> {
        if ctx.parent.is_none() {
            return Vec::new();
        }
        let mut modules = self.arguments(node);
        modules.retain(|argument| is_constant(*argument));
        for module in &modules {
            self.out.push_relation(
                ctx.owner,
                RelationKind::Implements,
                last_segment(self.text(*module)).to_string(),
                location(*module),
            );
        }
        modules
    }

    fn attributes(&mut self, node: Node<'a>, ctx: Ctx<'a>) {
        for argument in self.arguments(node) {
            if argument.kind() == "simple_symbol" {
                self.accessor(argument, ctx);
            }
        }
    }

    /// A field that `symbol` names and that is read by calling it.
    fn accessor(&mut self, symbol: Node<'a>, ctx: Ctx<'a>) {
        let name = self.text(symbol).trim_start_matches(':');
        self.accessors.insert(Callee::defined(ctx, name));
        self.field(name, symbol, ctx);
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
        for argument in self.arguments(node) {
            if argument != name {
                self.visit(argument, ctx, depth + 1);
            }
        }
        let method = self.text(name).trim_start_matches(':');
        self.defines(ctx, method, ctx.defines_on);
        let id = self.out.push_symbol(
            method.to_string(),
            SymbolKind::Method,
            location(node),
            ctx.parent.map(str::to_string),
        );
        let inside = Ctx {
            owner: id,
            local: true,
            receiver: ctx.defines_on,
            defines_on: Receiver::Instance,
            in_body_block: false,
            ..ctx
        };
        if let Some(block) = node.child_by_field_name("block") {
            self.visit(block, inside, depth + 1);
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
                bound_names(left, out);
            }
        }
        "for" | "in_clause" | "match_pattern" | "test_pattern" => {
            if let Some(pattern) = node.child_by_field_name("pattern") {
                bound_names(pattern, out);
            }
        }
        "block_parameters" | "exception_variable" => bound_names(node, out),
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

/// The type the constant `name` is set in: `A` for `A::B = 1`.
fn constant_parent(walker: &Walker, name: Node, ctx: Ctx) -> Option<String> {
    name.child_by_field_name("scope")
        .map(|scope| last_segment(walker.text(scope)))
        .filter(|scope| *scope != "self")
        .or(ctx.parent)
        .map(str::to_string)
}

/// `Struct.new(…)`, `Class.new(…)`, `Module.new` and `Data.define(…)` build a
/// type: what the call is recorded as calling, and the class it is made with.
fn class_builder<'a>(walker: &Walker<'a>, call: Node<'a>) -> Option<(&'a str, &'a str)> {
    if call.kind() != "call" {
        return None;
    }
    let receiver = walker.text(call.child_by_field_name("receiver")?);
    let method = walker.text(call.child_by_field_name("method")?);
    match (receiver.trim_start_matches("::"), method) {
        (builder @ ("Struct" | "Class" | "Module"), "new") => Some((builder, builder)),
        (builder @ "Data", "define") => Some((method, builder)),
        _ => None,
    }
}
