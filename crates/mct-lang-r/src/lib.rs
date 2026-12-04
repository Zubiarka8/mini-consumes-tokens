//! `LanguageParser` implementation for R, via `tree-sitter-r`.
//!
//! - `name <- function(…)` (also `=`, `<<-`, `->`, and `\(x)` lambdas) at
//!   file scope is a `Function`; any other file-scope binding is a
//!   `Variable`. A function bound inside a function is a `Function` of it,
//!   and its calls are its own. Every function and method has details
//!   (ADR-034): its header and parameters with their defaults (`...` is
//!   variadic; R writes no types). Parameters and locals (`<-`, `=`, `->`
//!   bindings and `for` variables) are `Variable`s of their function.
//! - Classes come from `setClass("A", …)`, `setRefClass("A", …)` and
//!   `R6Class("A", …)` (also `R6::R6Class`), each a `Class`. `slots` and
//!   `representation` entries, `fields` and R6 non-function members are
//!   `Field`s; `methods` and R6 function members are `Method`s;
//!   `contains` and `inherit` give `Extends`. `setGeneric("g", …)` is a
//!   `Function` and `setMethod("g", "A", function…)` a `Method` of `A`.
//! - `library(x)`, `require(x)`, `requireNamespace("x")` and
//!   `loadNamespace("x")` are `Imports` of the package, marked external;
//!   `source("R/f.R")` is an `Imports` of the module `f`, pinned to that
//!   path from the project root (where R scripts are run from).
//! - A call records a `Calls` relation to the function name (`pkg::f(x)` and
//!   `obj$f(x)` call `f`). `Cls$new(…)` and `new("Cls", …)` call `Cls`;
//!   `callSuper(…)` calls `super`.
//! - String text is collected for exact-text search, and [`RTokenSource`]
//!   feeds `duplicates`.

mod details;
mod literals;
mod tokens;

pub use tokens::RTokenSource;

use std::collections::HashSet;

use mct_core::{
    LanguageParser, ParseError, ParsedFile, RelationKind, RelationTarget, SourceFile, SymbolId,
    SymbolKind, MAX_TRAVERSAL_DEPTH,
};
use mct_tree_sitter::{
    location, module_location, module_name, parse_tree, LocalGrammar, ParseBuilder,
};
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
            targets: Vec::new(),
            nested: Vec::new(),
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
            function: None,
        };
        walker.visit_children(root, ctx, 0);
        let mut parsed = walker.out.finish();
        parsed.literals = literals::collect(root, &file.contents);
        parsed.relation_targets = walker.targets;
        Ok(parsed)
    }
}

#[derive(Clone, Copy)]
struct Ctx<'a> {
    /// The enclosing function or the file module: calls attach to it.
    owner: SymbolId,
    /// Inside a function body: classes and generics declared here are not
    /// symbols, and a plain binding is a local.
    local: bool,
    /// The function whose body this is: a function bound here is its
    /// nested function.
    function: Option<&'a str>,
}

/// One argument of a call: its name, if given, and its value.
struct Argument<'a> {
    /// The whole `name = value` argument.
    node: Node<'a>,
    name: Option<&'a str>,
    value: Node<'a>,
}

struct Walker<'a> {
    source: &'a str,
    out: ParseBuilder,
    /// Evidence for the `Imports` relations, by relation index.
    targets: Vec<RelationTarget>,
    /// Names bound to nested functions in the body being walked: they are
    /// functions, not locals.
    nested: Vec<&'a str>,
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
            "binary_operator" => self.binary(node, ctx, depth),
            "call" => self.call(node, None, ctx, depth),
            // An anonymous function (`lapply(x, function(v) …)`): its calls
            // belong to the function around it.
            "function_definition" => {
                let inside = Ctx { local: true, ..ctx };
                self.visit_children(node, inside, depth);
            }
            _ => self.visit_children(node, ctx, depth),
        }
    }

    /// An assignment (`name <- value`) binds a name; other operators (`+`,
    /// `%>%`, `|>`) just contain calls.
    fn binary(&mut self, node: Node<'a>, ctx: Ctx<'a>, depth: u32) {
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
        // `<<-` and `->>` assign in an enclosing scope, not here.
        let local_binding = !matches!(operator, "<<-" | "->>");
        if ctx.local {
            match binding {
                Some(name) if local_binding && value.kind() == "function_definition" => {
                    let id = self.out.push_symbol(
                        name.to_string(),
                        SymbolKind::Function,
                        location(node),
                        ctx.function.map(str::to_string),
                    );
                    self.nested.push(name);
                    self.function_body(node, value, id, name, depth);
                }
                _ => self.visit(value, ctx, depth + 1),
            }
            return;
        }
        let Some(binding) = binding else {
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
                self.function_body(node, value, id, binding, depth);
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

    /// Details and parameters of the function `id`, bound at `start`; then
    /// its body, whose calls belong to it and whose bindings are its locals
    /// (except the names bound to nested functions).
    fn function_body(
        &mut self,
        start: Node<'a>,
        function: Node<'a>,
        id: SymbolId,
        name: &'a str,
        depth: u32,
    ) {
        self.out
            .push_detail(details::function_detail(start, function, id, self.source));
        let parameters: Vec<Node> = function
            .child_by_field_name("parameters")
            .into_iter()
            .collect();
        self.out.push_parameters(&parameters, self.source, id);
        let inside = Ctx {
            owner: id,
            local: true,
            function: Some(name),
        };
        let Some(body) = function.child_by_field_name("body") else {
            return;
        };
        let outer = std::mem::take(&mut self.nested);
        self.visit(body, inside, depth + 1);
        let nested = std::mem::replace(&mut self.nested, outer);
        let excluded: HashSet<&str> = nested.into_iter().collect();
        self.out
            .push_locals(body, self.source, &LOCALS, id, &excluded);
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
                Some(Argument {
                    node: argument,
                    name,
                    value,
                })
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

    fn call(&mut self, node: Node<'a>, binding: Option<&'a str>, ctx: Ctx<'a>, depth: u32) {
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
                        let target = RelationTarget {
                            external: true,
                            kind: Some(SymbolKind::Module),
                            ..Default::default()
                        };
                        self.import(ctx, package.to_string(), target, node);
                    }
                }
                return;
            }
            "source" | "sys.source" => {
                if let Some(path) = first.and_then(|first| self.string_value(first.value)) {
                    let (module, target) = source_target(path);
                    if !module.is_empty() {
                        self.import(ctx, module, target, node);
                    }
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
        // `Cls$new(…)` and `new("Cls")` run `Cls`'s constructor;
        // `callSuper(…)` runs the parent's method.
        let target = match name {
            "callSuper" => "super",
            "new" => self.constructed(node, first).unwrap_or(name),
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

    fn import(&mut self, ctx: Ctx<'a>, name: String, target: RelationTarget, node: Node<'a>) {
        let relation = self.out.relation_count();
        self.out
            .push_relation(ctx.owner, RelationKind::Imports, name, location(node));
        self.targets.push(RelationTarget { relation, ..target });
    }

    /// The class a `new` call constructs: `Cls` of `Cls$new(…)` (also
    /// `pkg::Cls$new`), or the first argument of `new("Cls", …)`.
    fn constructed(&self, call: Node<'a>, first: Option<&Argument<'a>>) -> Option<&'a str> {
        let function = call.child_by_field_name("function")?;
        match function.kind() {
            "extract_operator" => {
                let class = function.child_by_field_name("lhs")?;
                let class = match class.kind() {
                    "identifier" => class,
                    "namespace_operator" => class.child_by_field_name("rhs")?,
                    _ => return None,
                };
                Some(self.text(class).trim_matches('`'))
            }
            "identifier" => first.and_then(|first| self.string_value(first.value)),
            _ => None,
        }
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
        self.function_body(node, function, id, generic, depth);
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
                self.function_body(argument.node, argument.value, id, name, 0);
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

/// Local bindings of an R function body. A function defined in it opens
/// its own scope.
const LOCALS: LocalGrammar = LocalGrammar {
    opens_scope: |node| node.kind() == "function_definition",
    names: local_names,
};

fn local_names<'t>(node: Node<'t>, source: &str, out: &mut Vec<Node<'t>>) {
    match node.kind() {
        "binary_operator" => {
            let operator = node
                .child_by_field_name("operator")
                .and_then(|o| o.utf8_text(source.as_bytes()).ok());
            let target = match operator {
                Some("<-" | "=" | ":=") => node.child_by_field_name("lhs"),
                Some("->") => node.child_by_field_name("rhs"),
                _ => None,
            };
            out.extend(target.filter(|t| t.kind() == "identifier"));
        }
        "for_statement" => {
            out.extend(
                node.child_by_field_name("variable")
                    .filter(|v| v.kind() == "identifier"),
            );
        }
        _ => {}
    }
}

/// `source("R/cart.R")`: the module `cart`, pinned to `R/cart.R` from the
/// project root (a leading `./` is the same place).
fn source_target(path: &str) -> (String, RelationTarget) {
    let file = path.rsplit('/').next().unwrap_or(path);
    let stem = file
        .strip_suffix(".R")
        .or_else(|| file.strip_suffix(".r"))
        .unwrap_or(file);
    let relative = path.trim_start_matches("./");
    let pinned = !relative.starts_with("../") && !relative.starts_with('/');
    let target = RelationTarget {
        path: pinned.then(|| relative.to_string()),
        kind: Some(SymbolKind::Module),
        ..Default::default()
    };
    (stem.to_string(), target)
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
