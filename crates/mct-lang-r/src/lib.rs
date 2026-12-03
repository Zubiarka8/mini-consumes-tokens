//! `LanguageParser` implementation for R, via `tree-sitter-r`.
//!
//! - `name <- function(…)` (also `=`, `<<-`, `->`) at file scope is a
//!   `Function`; any other file-scope binding is a `Variable`. Bindings,
//!   functions and parameters inside a function are not symbols.
//! - Classes come from `setClass("A", …)`, `setRefClass("A", …)` and
//!   `R6Class("A", …)` (also `R6::R6Class`), each a `Class`. `slots` and
//!   `representation` entries, `fields` and R6 non-function members are
//!   `Field`s; `methods` and R6 function members are `Method`s;
//!   `contains` and `inherit` give `Extends`. `setGeneric("g", …)` is a
//!   `Function` and `setMethod("g", "A", function…)` a `Method` of `A`.
//! - `library(x)`, `require(x)`, `requireNamespace("x")` and
//!   `loadNamespace("x")` are `Imports` of the package; `source("f.R")` is an
//!   `Imports` of the path.
//! - A call records a `Calls` relation to the function name (`pkg::f(x)` and
//!   `obj$f(x)` call `f`).

use mct_core::{
    LanguageParser, ParseError, ParsedFile, RelationKind, SourceFile, SymbolId, SymbolKind,
    MAX_TRAVERSAL_DEPTH,
};
use mct_tree_sitter::{location, module_location, module_name, parse_tree, ParseBuilder};
use tree_sitter::Node;

pub struct RParser;

impl LanguageParser for RParser {
    fn language_id(&self) -> &'static str {
        "r"
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        &["r", "R"]
    }

    fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError> {
        let tree = parse_tree(&tree_sitter_r::LANGUAGE.into(), file)?;
        let root = tree.root_node();
        let mut walker = Walker {
            source: &file.contents,
            out: ParseBuilder::new(),
        };
        let module = walker.out.push_symbol(
            module_name(&file.relative_path, &[".r", ".R"]),
            SymbolKind::Module,
            module_location(root),
            None,
        );
        let ctx = Ctx {
            owner: module,
            local: false,
        };
        walker.visit_children(root, ctx, 0);
        Ok(walker.out.finish())
    }
}

#[derive(Clone, Copy)]
struct Ctx {
    /// The enclosing function or the file module: calls attach to it.
    owner: SymbolId,
    /// Inside a function body: nothing declared here is a symbol.
    local: bool,
}

/// One argument of a call: its name, if given, and its value.
struct Argument<'a> {
    name: Option<&'a str>,
    value: Node<'a>,
}

struct Walker<'a> {
    source: &'a str,
    out: ParseBuilder,
}

impl<'a> Walker<'a> {
    fn text(&self, node: Node) -> &'a str {
        node.utf8_text(self.source.as_bytes()).unwrap_or_default()
    }

    fn visit_children(&mut self, node: Node<'a>, ctx: Ctx, depth: u32) {
        let mut cursor = node.walk();
        let children: Vec<Node<'a>> = node.children(&mut cursor).collect();
        for child in children {
            self.visit(child, ctx, depth + 1);
        }
    }

    fn visit(&mut self, node: Node<'a>, ctx: Ctx, depth: u32) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            return;
        }
        match node.kind() {
            "binary_operator" => self.binary(node, ctx, depth),
            "call" => self.call(node, None, ctx, depth),
            "function_definition" => {
                let inside = Ctx { local: true, ..ctx };
                self.visit_children(node, inside, depth);
            }
            _ => self.visit_children(node, ctx, depth),
        }
    }

    /// An assignment (`name <- value`) binds a name; other operators (`+`,
    /// `%>%`, `|>`) just contain calls.
    fn binary(&mut self, node: Node<'a>, ctx: Ctx, depth: u32) {
        let operator = node
            .child_by_field_name("operator")
            .map(|operator| self.text(operator))
            .unwrap_or_default();
        let (target, value) = match operator {
            "<-" | "<<-" | "=" | ":=" => (
                node.child_by_field_name("lhs"),
                node.child_by_field_name("rhs"),
            ),
            "->" | "->>" => (
                node.child_by_field_name("rhs"),
                node.child_by_field_name("lhs"),
            ),
            _ => {
                self.visit_children(node, ctx, depth);
                return;
            }
        };
        let (Some(target), Some(value)) = (target, value) else {
            self.visit_children(node, ctx, depth);
            return;
        };
        let binding = binding_name(self.text(target), target.kind());
        let Some(binding) = binding.filter(|_| !ctx.local) else {
            self.visit(value, ctx, depth + 1);
            return;
        };
        match value.kind() {
            "function_definition" => {
                let id = self.out.push_symbol(
                    binding.to_string(),
                    SymbolKind::Function,
                    location(node),
                    None,
                );
                self.function_body(value, id, depth);
            }
            "call" if defines_a_class(self, value) => {
                self.call(value, Some(binding), ctx, depth + 1);
            }
            _ => {
                self.out.push_symbol(
                    binding.to_string(),
                    SymbolKind::Variable,
                    location(node),
                    None,
                );
                self.visit(value, ctx, depth + 1);
            }
        }
    }

    /// The calls in a function's body belong to it; nothing declared there is
    /// a symbol.
    fn function_body(&mut self, function: Node<'a>, id: SymbolId, depth: u32) {
        let inside = Ctx {
            owner: id,
            local: true,
        };
        if let Some(body) = function.child_by_field_name("body") {
            self.visit(body, inside, depth + 1);
        }
    }

    fn arguments(&self, call: Node<'a>) -> Vec<Argument<'a>> {
        let Some(list) = call.child_by_field_name("arguments") else {
            return Vec::new();
        };
        let mut cursor = list.walk();
        list.named_children(&mut cursor)
            .filter(|child| child.kind() == "argument")
            .filter_map(|argument| {
                let value = argument.child_by_field_name("value")?;
                let name = argument
                    .child_by_field_name("name")
                    .map(|name| self.text(name));
                Some(Argument { name, value })
            })
            .collect()
    }

    /// The text of a string literal (`"abc"`), without quotes.
    fn string_value(&self, node: Node<'a>) -> Option<&'a str> {
        if node.kind() != "string" {
            return None;
        }
        let mut cursor = node.walk();
        let content = node
            .named_children(&mut cursor)
            .find(|child| child.kind() == "string_content");
        content.map(|content| self.text(content))
    }

    fn callee(&self, call: Node<'a>) -> Option<&'a str> {
        let function = call.child_by_field_name("function")?;
        let name = match function.kind() {
            "identifier" => function,
            // `pkg::f` and `obj$f` name `f`.
            _ => function.child_by_field_name("rhs")?,
        };
        Some(self.text(name).trim_matches('`'))
    }

    fn call(&mut self, node: Node<'a>, binding: Option<&'a str>, ctx: Ctx, depth: u32) {
        let Some(name) = self.callee(node) else {
            self.visit_children(node, ctx, depth);
            return;
        };
        let arguments = self.arguments(node);
        let first = arguments.first();
        match name {
            "library" | "require" | "requireNamespace" | "loadNamespace" => {
                if let Some(first) = first {
                    let package = self.string_value(first.value).or_else(|| {
                        (first.value.kind() == "identifier").then(|| self.text(first.value))
                    });
                    if let Some(package) = package {
                        self.out.push_relation(
                            ctx.owner,
                            RelationKind::Imports,
                            package.to_string(),
                            location(node),
                        );
                    }
                }
                return;
            }
            "source" | "sys.source" => {
                if let Some(path) = first.and_then(|first| self.string_value(first.value)) {
                    self.out.push_relation(
                        ctx.owner,
                        RelationKind::Imports,
                        path.to_string(),
                        location(node),
                    );
                }
                return;
            }
            "setClass" | "setRefClass" | "R6Class" if !ctx.local => {
                if self.class_definition(node, name, binding, &arguments) {
                    return;
                }
            }
            "setGeneric" if !ctx.local => {
                if let Some(generic) = first.and_then(|first| self.string_value(first.value)) {
                    self.out.push_symbol(
                        generic.to_string(),
                        SymbolKind::Function,
                        location(node),
                        None,
                    );
                    return;
                }
            }
            "setMethod" if !ctx.local && self.set_method(node, &arguments, depth) => return,
            _ => {}
        }
        self.out.push_relation(
            ctx.owner,
            RelationKind::Calls,
            name.to_string(),
            location(node),
        );
        self.visit_children(node, ctx, depth);
    }

    /// `setMethod("g", "A", function(…) …)`: a method `g` of class `A`.
    fn set_method(&mut self, node: Node<'a>, arguments: &[Argument<'a>], depth: u32) -> bool {
        let positional: Vec<&Argument<'a>> =
            arguments.iter().filter(|a| a.name.is_none()).collect();
        let generic = positional.first().and_then(|a| self.string_value(a.value));
        let class = positional
            .get(1)
            .and_then(|a| self.string_value(a.value))
            .or_else(|| {
                // `signature("A")` or `signature(x = "A")`.
                let call = positional.get(1)?.value;
                (call.kind() == "call").then_some(())?;
                self.arguments(call)
                    .iter()
                    .find_map(|argument| self.string_value(argument.value))
            });
        let function = arguments
            .iter()
            .map(|argument| argument.value)
            .find(|value| value.kind() == "function_definition");
        let (Some(generic), Some(class), Some(function)) = (generic, class, function) else {
            return false;
        };
        let id = self.out.push_symbol(
            generic.to_string(),
            SymbolKind::Method,
            location(node),
            Some(class.to_string()),
        );
        self.function_body(function, id, depth);
        true
    }

    /// `setClass`, `setRefClass` and `R6Class`: a class, its fields, methods
    /// and parents. Returns false when no class name can be found.
    fn class_definition(
        &mut self,
        node: Node<'a>,
        constructor: &str,
        binding: Option<&'a str>,
        arguments: &[Argument<'a>],
    ) -> bool {
        let named = arguments
            .iter()
            .find(|argument| argument.name.is_none())
            .and_then(|argument| self.string_value(argument.value));
        let Some(name) = named.or(binding) else {
            return false;
        };
        let id = self
            .out
            .push_symbol(name.to_string(), SymbolKind::Class, location(node), None);
        for argument in arguments {
            let Some(label) = argument.name else {
                // `setClass("A", representation(x = "numeric"))`.
                if argument.value.kind() == "call"
                    && self.callee(argument.value) == Some("representation")
                {
                    self.fields(argument.value, name);
                }
                continue;
            };
            match (constructor, label) {
                (_, "contains") => self.parents(id, argument.value),
                ("R6Class", "inherit") => {
                    self.parent(id, self.text(argument.value), argument.value);
                }
                ("setClass", "representation" | "slots") | ("setRefClass", "fields") => {
                    self.fields(argument.value, name);
                }
                ("setClass", "prototype") => {}
                ("setRefClass", "methods") => self.members(argument.value, name, true),
                ("R6Class", "public" | "private" | "active") => {
                    self.members(argument.value, name, false);
                }
                _ => {}
            }
        }
        true
    }

    fn parents(&mut self, id: SymbolId, value: Node<'a>) {
        match self.string_value(value) {
            Some(parent) => self.parent(id, parent, value),
            None => {
                for argument in self.arguments(value) {
                    if let Some(parent) = self.string_value(argument.value) {
                        self.parent(id, parent, argument.value);
                    }
                }
            }
        }
    }

    fn parent(&mut self, id: SymbolId, name: &str, at: Node<'a>) {
        let name = name.rsplit("::").next().unwrap_or(name).trim();
        if !name.is_empty() && name != "NULL" {
            self.out
                .push_relation(id, RelationKind::Extends, name.to_string(), location(at));
        }
    }

    /// `list(a = "numeric")`, `c(a = "numeric")`, `representation(a = …)` or
    /// `c("a", "b")`: each name is a field of the class.
    fn fields(&mut self, value: Node<'a>, class: &str) {
        for argument in self.arguments(value) {
            let field = argument.name.or_else(|| self.string_value(argument.value));
            if let Some(field) = field {
                self.out.push_symbol(
                    field.to_string(),
                    SymbolKind::Field,
                    location(argument.value),
                    Some(class.to_string()),
                );
            }
        }
    }

    /// `list(name = function(…) …, other = 1)`: function values are methods,
    /// and with `functions_only` false the rest are fields.
    fn members(&mut self, value: Node<'a>, class: &str, functions_only: bool) {
        for argument in self.arguments(value) {
            let Some(name) = argument.name else {
                continue;
            };
            if argument.value.kind() == "function_definition" {
                let id = self.out.push_symbol(
                    name.to_string(),
                    SymbolKind::Method,
                    location(argument.value),
                    Some(class.to_string()),
                );
                self.function_body(argument.value, id, 0);
            } else if !functions_only {
                self.out.push_symbol(
                    name.to_string(),
                    SymbolKind::Field,
                    location(argument.value),
                    Some(class.to_string()),
                );
            }
        }
    }
}

/// The name a binding gives: a plain or backticked identifier, or a string.
fn binding_name<'t>(text: &'t str, kind: &str) -> Option<&'t str> {
    match kind {
        "identifier" => Some(text.trim_matches('`')),
        "string" => Some(text.trim_matches(['"', '\''])),
        _ => None,
    }
}

/// `setClass(…)`, `setRefClass(…)` and `R6Class(…)`.
fn defines_a_class(walker: &Walker, call: Node) -> bool {
    matches!(
        walker.callee(call),
        Some("setClass" | "setRefClass" | "R6Class")
    )
}
