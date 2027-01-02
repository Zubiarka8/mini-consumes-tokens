//! `LanguageParser` implementation for R, via `tree-sitter-r`.
//!
//! - `name <- function(…)` (also `=`, `<<-`, `->`, and `\(x)` lambdas) at
//!   file scope is a `Function`; any other file-scope binding is a
//!   `Variable`. A function bound inside a function is a `Function` of it,
//!   and its calls are its own. Every function and method has details
//!   (ADR-034): its header and parameters with their defaults (`...` is
//!   variadic; R writes no types). Parameters and locals (`<-`, `=`, `->`
//!   bindings and `for` variables) are `Variable`s of their function.
//!   `:=` binds nothing: it names a data.table column.
//! - Classes come from `setClass("A", …)`, `setRefClass("A", …)`,
//!   `R6Class("A", …)` and S7's `new_class("A", …)` (also `A := new_class(…)`),
//!   each a `Class`, and from `setClassUnion`. `slots`, `representation`,
//!   `fields` and `properties` entries and R6 non-function members are
//!   `Field`s; `methods` and R6 function members are `Method`s; `contains`,
//!   `inherit`, `parent` and unnamed `representation` entries give `Extends`.
//!   Code in the rest of a declaration belongs to the class. A generator of
//!   another name (`.A <- setClass("A")`) is a `Variable` that references it.
//! - `setGeneric("g", …)` and `new_generic("g", …)` are `Function`s;
//!   `setMethod("g", "A", …)` and `method(g, A) <- …` a `Method` of `A`, and
//!   `setReplaceMethod("g", "A", …)` one named `g<-`.
//! - `library(x)`, `require(x)`, `requireNamespace("x")` and
//!   `loadNamespace("x")` are `Imports` of the package, marked external;
//!   `source("R/f.R")` is an `Imports` of the module `f`, pinned to that
//!   path from the project root (where R scripts are run from).
//! - A call records a `Calls` relation to the function name (`pkg::f(x)` and
//!   `obj$f(x)` call `f`, `f(x) <- v` calls `f<-`). `Cls$new(…)` and
//!   `new("Cls", …)` call `Cls`; `callSuper(…)`, `callNextMethod(…)` and
//!   `NextMethod(…)` call `super`. A nested function, a function of the file,
//!   a method reached through `self$` and a function of a base package carry
//!   that evidence; a parameter or a local of the same name removes it.
//! - A function or class of the file named without a call is a `References`,
//!   and so is a name given to `lapply`, `do.call` and the like, wherever it
//!   is defined. `UseMethod("g")` references the file's `g.*` functions.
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
            path: &file.relative_path,
            targets: Vec::new(),
            frames: Vec::new(),
            bare_calls: Vec::new(),
            self_calls: Vec::new(),
            uses: Vec::new(),
            dispatches: Vec::new(),
            generics: HashSet::new(),
            formula: 0,
            taken: HashSet::new(),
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
        let mut parsed = walker.finish();
        parsed.literals = literals::collect(root, &file.contents);
        Ok(parsed)
    }
}

#[derive(Clone, Copy)]
struct Ctx {
    /// The enclosing function or the file module: calls attach to it.
    owner: SymbolId,
    /// Inside a function body: classes and generics declared here are not
    /// symbols, and a plain binding is a local.
    local: bool,
}

/// The scope of a function being walked, named or anonymous.
struct Frame<'a> {
    /// Name of the function symbol around: the parent of a function bound
    /// here. An anonymous function has that of the scope it is in.
    function: Option<String>,
    /// The class whose member this is, which `self` is an object of.
    class: Option<&'a str>,
    /// Parameters and locals, nested functions included.
    bound: HashSet<&'a str>,
    /// Those of `bound` that a nested function is bound to, as written.
    functions: HashSet<&'a str>,
}

/// A function or class named without calling it.
struct ValueUse<'a> {
    owner: SymbolId,
    name: &'a str,
    at: Node<'a>,
    /// The place takes a function (`lapply(x, f)`), so a name this file
    /// does not define is one of another file.
    function: bool,
}

/// One argument of a call: its name, if given, and its value.
#[derive(Clone, Copy)]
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
    path: &'a str,
    frames: Vec<Frame<'a>>,
    /// Calls of a name no enclosing function binds, by relation index. They
    /// wait for the end of the file, which may define the name later.
    bare_calls: Vec<(usize, &'a str)>,
    /// `self$f()` calls with the class of `self`, by relation index.
    self_calls: Vec<(usize, &'a str, &'a str)>,
    uses: Vec<ValueUse<'a>>,
    /// `UseMethod("g")` calls: the function around each, and `g`.
    dispatches: Vec<(SymbolId, &'a str, Node<'a>)>,
    /// S4 and S7 generics: a call of one may run a method instead.
    generics: HashSet<&'a str>,
    /// How many formulas are open: names in them are columns.
    formula: u32,
    /// Names already recorded as the function argument of a call.
    taken: HashSet<usize>,
}

impl<'a> Walker<'a> {
    fn text(&self, node: Node) -> &'a str {
        node.utf8_text(self.source.as_bytes()).unwrap_or_default()
    }

    /// The parsed file, once the calls and uses that wait for its
    /// definitions are resolved.
    fn finish(mut self) -> ParsedFile {
        let mut functions: HashSet<String> = HashSet::new();
        let mut classes: HashSet<String> = HashSet::new();
        let mut methods: HashSet<(String, String)> = HashSet::new();
        for symbol in self.out.symbols() {
            match (symbol.kind, &symbol.parent) {
                (SymbolKind::Function, None) => drop(functions.insert(symbol.name.clone())),
                (SymbolKind::Class, _) => drop(classes.insert(symbol.name.clone())),
                (SymbolKind::Method, Some(class)) => {
                    methods.insert((class.clone(), symbol.name.clone()));
                }
                _ => {}
            }
        }
        let here = RelationTarget {
            path: Some(self.path.to_string()),
            ..Default::default()
        };
        for (relation, name) in std::mem::take(&mut self.bare_calls) {
            if functions.contains(name) && !self.generics.contains(name) {
                self.targets.push(RelationTarget {
                    relation,
                    top_level: true,
                    ..here.clone()
                });
            }
        }
        for (relation, class, name) in std::mem::take(&mut self.self_calls) {
            if methods.contains(&(class.to_string(), name.to_string())) {
                self.targets.push(RelationTarget {
                    relation,
                    qualifier: Some(class.to_string()),
                    ..here.clone()
                });
            }
        }
        for used in std::mem::take(&mut self.uses) {
            let target = if functions.contains(used.name) || classes.contains(used.name) {
                RelationTarget {
                    top_level: true,
                    ..here.clone()
                }
            } else if used.function {
                RelationTarget {
                    top_level: true,
                    kind: Some(SymbolKind::Function),
                    ..Default::default()
                }
            } else {
                continue;
            };
            self.reference(used.owner, used.name, used.at, target);
        }
        let mut names: Vec<String> = functions.into_iter().collect();
        names.sort_unstable();
        // One dispatch per generic and a search by prefix keep a file with
        // many of both from costing their product.
        let mut dispatched = HashSet::new();
        for (owner, generic, at) in std::mem::take(&mut self.dispatches) {
            if !dispatched.insert(generic) {
                continue;
            }
            let prefix = format!("{generic}.");
            let first = names.partition_point(|name| *name < prefix);
            for name in names[first..].iter().take_while(|n| n.starts_with(&prefix)) {
                if name.len() > prefix.len() {
                    self.reference(owner, name, at, here.clone());
                }
            }
        }
        self.targets.sort_by_key(|target| target.relation);
        let mut parsed = self.out.finish();
        for symbol in &mut parsed.symbols {
            if symbol.kind == SymbolKind::Variable && symbol.name.starts_with('`') {
                symbol.name = symbol.name.trim_matches('`').to_string();
            }
        }
        parsed.relation_targets = self.targets;
        parsed
    }

    fn reference(&mut self, owner: SymbolId, name: &str, at: Node, target: RelationTarget) {
        let relation = self.out.relation_count();
        self.out.push_relation(
            owner,
            RelationKind::References,
            name.to_string(),
            location(at),
        );
        self.targets.push(RelationTarget { relation, ..target });
    }

    /// Evidence for a name used inside the functions around it: the nested
    /// function it is, `Err` when it is a parameter or a local, and `None`
    /// when none of them binds it.
    fn nested_target(&self, name: &str) -> Option<Result<RelationTarget, ()>> {
        let frame = self.frames.iter().rev().find(|f| f.bound.contains(name))?;
        Some(if frame.functions.contains(name) {
            Ok(RelationTarget {
                qualifier: frame.function.clone(),
                path: Some(self.path.to_string()),
                ..Default::default()
            })
        } else {
            Err(())
        })
    }

    /// `name` is read at `at` and not called.
    fn value_use(&mut self, name: &'a str, at: Node<'a>, owner: SymbolId, function: bool) {
        match self.nested_target(name) {
            Some(Ok(target)) => self.reference(owner, name.trim_matches('`'), at, target),
            Some(Err(())) => {}
            None => self.uses.push(ValueUse {
                owner,
                name: name.trim_matches('`'),
                at,
                function,
            }),
        }
    }

    /// Opens the scope of `function`, whose nested functions belong to
    /// `name`.
    fn open_frame(&mut self, function: Node<'a>, name: Option<String>, class: Option<&'a str>) {
        let mut bound = HashSet::new();
        if let Some(parameters) = function.child_by_field_name("parameters") {
            let mut cursor = parameters.walk();
            for parameter in parameters.named_children(&mut cursor) {
                if let Some(name) = parameter.child_by_field_name("name") {
                    bound.insert(self.text(name));
                }
            }
        }
        let mut functions = HashSet::new();
        if let Some(body) = function.child_by_field_name("body") {
            self.bindings(body, &mut bound, &mut functions, 0);
        }
        self.frames.push(Frame {
            function: name,
            class,
            bound,
            functions,
        });
    }

    /// The names `node` binds outside nested functions, and which of them a
    /// function is bound to.
    fn bindings(
        &self,
        node: Node<'a>,
        bound: &mut HashSet<&'a str>,
        functions: &mut HashSet<&'a str>,
        depth: u32,
    ) {
        if depth >= MAX_TRAVERSAL_DEPTH || node.kind() == "function_definition" {
            return;
        }
        let mut names = Vec::new();
        local_names(node, self.source, &mut names);
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if child.kind() == "function_definition" {
                functions.extend(names.iter().map(|name| self.text(*name)));
            }
            self.bindings(child, bound, functions, depth + 1);
        }
        bound.extend(names.into_iter().map(|name| self.text(name)));
    }

    fn visit_field(&mut self, node: Node<'a>, field: &str, ctx: Ctx, depth: u32) {
        if let Some(child) = node.child_by_field_name(field) {
            self.visit(child, ctx, depth + 1);
        }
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
            // An anonymous function (`lapply(x, function(v) …)`): its calls
            // belong to the function around it.
            "function_definition" => {
                let inside = Ctx { local: true, ..ctx };
                let outer = self.frames.last();
                let class = outer.and_then(|frame| frame.class);
                let name = outer.and_then(|frame| frame.function.clone());
                self.open_frame(node, name, class);
                self.visit_children(node, inside, depth);
                self.frames.pop();
            }
            "identifier" if self.formula == 0 && !self.taken.contains(&node.id()) => {
                self.value_use(self.text(node), node, ctx.owner, false);
            }
            // The names these write are no uses of a definition.
            "argument" => self.visit_field(node, "value", ctx, depth),
            "parameter" => self.visit_field(node, "default", ctx, depth),
            "extract_operator" => self.visit_field(node, "lhs", ctx, depth),
            "namespace_operator" => {}
            "unary_operator" if self.operator(node) == "~" => self.formula(node, ctx, depth),
            _ => self.visit_children(node, ctx, depth),
        }
    }

    fn operator(&self, node: Node<'a>) -> &'a str {
        node.child_by_field_name("operator")
            .map(|operator| self.text(operator))
            .unwrap_or_default()
    }

    fn formula(&mut self, node: Node<'a>, ctx: Ctx, depth: u32) {
        self.formula += 1;
        self.visit_children(node, ctx, depth);
        self.formula -= 1;
    }

    /// What an assignment writes to when it is not a plain name:
    /// `f(x) <- v` calls `f<-`, and `x[[f(i)]] <- v` calls `f`.
    fn assigned(&mut self, target: Node<'a>, ctx: Ctx, depth: u32) {
        let replacement = (target.kind() == "call")
            .then(|| self.callee(target))
            .flatten();
        let Some(name) = replacement else {
            self.visit(target, ctx, depth + 1);
            return;
        };
        self.out.push_relation(
            ctx.owner,
            RelationKind::Calls,
            format!("{name}<-"),
            location(target),
        );
        self.visit_field(target, "arguments", ctx, depth);
    }

    /// An assignment (`name <- value`) binds a name; other operators (`+`,
    /// `%>%`, `|>`) just contain calls.
    fn binary(&mut self, node: Node<'a>, ctx: Ctx, depth: u32) {
        let operator = self.operator(node);
        let (target, value) = match operator {
            "<-" | "<<-" | "=" => (
                node.child_by_field_name("lhs"),
                node.child_by_field_name("rhs"),
            ),
            "->" | "->>" => (
                node.child_by_field_name("rhs"),
                node.child_by_field_name("lhs"),
            ),
            "~" => {
                self.formula(node, ctx, depth);
                return;
            }
            // `dt[, column := value]` names a column, not a variable.
            // S7 also names a class or a generic with it.
            ":=" => {
                let value = node.child_by_field_name("rhs");
                let name = node.child_by_field_name("lhs").and_then(|n| self.named(n));
                if let (Some(value), Some(name), false) = (value, name, ctx.local) {
                    if matches!(self.callee(value), Some("new_class" | "new_generic")) {
                        self.call(value, Some(name), ctx, depth + 1);
                        return;
                    }
                }
                self.visit_field(node, "rhs", ctx, depth);
                return;
            }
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
        if binding.is_none() {
            if !ctx.local && self.s7_method(node, target, value, depth) {
                return;
            }
            self.assigned(target, ctx, depth);
        }
        // `<<-` and `->>` assign in an enclosing scope, not here.
        let local_binding = !matches!(operator, "<<-" | "->>");
        if ctx.local {
            match binding {
                Some(name) if local_binding && value.kind() == "function_definition" => {
                    let id = self.out.push_symbol(
                        name.to_string(),
                        SymbolKind::Function,
                        location(node),
                        self.frames.last().and_then(|frame| frame.function.clone()),
                    );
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
            "call" if defines_by_name(self, value) => {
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
        name: &str,
        depth: u32,
    ) {
        let class = self.frames.last().and_then(|frame| frame.class);
        self.member_body(start, function, id, name, class, depth);
    }

    /// [`Self::function_body`] of a method of `class`.
    fn member_body(
        &mut self,
        start: Node<'a>,
        function: Node<'a>,
        id: SymbolId,
        name: &str,
        class: Option<&'a str>,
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
        };
        self.open_frame(function, Some(name.to_string()), class);
        self.visit_field(function, "parameters", inside, depth);
        self.visit_field(function, "body", inside, depth);
        let nested = self.frames.pop().map(|frame| frame.functions);
        if let Some(body) = function.child_by_field_name("body") {
            self.out
                .push_locals(body, self.source, &LOCALS, id, &nested.unwrap_or_default());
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
                    .map(|name| self.text(name).trim_matches(['`', '"', '\'']));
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

    fn call(&mut self, node: Node<'a>, binding: Option<&'a str>, ctx: Ctx, depth: u32) {
        let Some(name) = self.callee(node) else {
            self.visit_children(node, ctx, depth);
            return;
        };
        let arguments = self.arguments(node);
        let function = node.child_by_field_name("function");
        // `obj$source(…)` is a member of `obj`, not R's `source`.
        let member = function.is_some_and(|f| f.kind() == "extract_operator");
        match name {
            _ if member => {}
            "library" | "require" | "requireNamespace" | "loadNamespace" => {
                if let Some(package) = self.package(&arguments) {
                    let target = RelationTarget {
                        external: true,
                        kind: Some(SymbolKind::Module),
                        ..Default::default()
                    };
                    self.import(ctx, package.to_string(), target, node);
                    return;
                }
            }
            "source" | "sys.source" => {
                let path = formal(&arguments, &["file"], "file");
                if let Some(path) = path.and_then(|path| self.string_value(path)) {
                    let (module, target) = source_target(path);
                    if !module.is_empty() {
                        self.import(ctx, module, target, node);
                    }
                    return;
                }
            }
            "setClass" | "setRefClass" | "R6Class" | "new_class" if !ctx.local => {
                if self.class_definition(node, name, binding, &arguments, depth) {
                    return;
                }
            }
            "setClassUnion" if !ctx.local && self.class_union(node, &arguments) => return,
            "setGeneric" | "new_generic" if !ctx.local => {
                if self.generic(node, name, binding, &arguments, depth) {
                    return;
                }
            }
            "setMethod" | "setReplaceMethod"
                if !ctx.local && self.set_method(node, name, &arguments, ctx, depth) =>
            {
                return;
            }
            "UseMethod" => {
                let generic = arguments.first().and_then(|a| self.string_value(a.value));
                if let Some(generic) = generic {
                    self.dispatches.push((ctx.owner, generic, node));
                }
            }
            _ => {}
        }
        // `Cls$new(…)` and `new("Cls")` run `Cls`'s constructor;
        // `callSuper(…)` and the like run the parent's method.
        let target = match name {
            "callSuper" | "callNextMethod" | "NextMethod" => "super",
            "new" => self.constructed(node, arguments.first()).unwrap_or(name),
            _ => name,
        };
        if target == name {
            if let Some(function) = function {
                self.call_evidence(function, name);
            }
        }
        self.out.push_relation(
            ctx.owner,
            RelationKind::Calls,
            target.to_string(),
            location(node),
        );
        self.function_arguments(node, name, &arguments, ctx);
        if function.is_some_and(|f| f.kind() != "identifier") {
            self.visit_field(node, "function", ctx, depth);
        }
        self.visit_field(node, "arguments", ctx, depth);
    }

    /// What the source proves about the call of `name` pushed next.
    fn call_evidence(&mut self, function: Node<'a>, name: &'a str) {
        let relation = self.out.relation_count();
        let left = function.child_by_field_name("lhs").map(|l| self.text(l));
        match function.kind() {
            "identifier" => match self.nested_target(self.text(function)) {
                Some(Ok(target)) => self.targets.push(RelationTarget { relation, ..target }),
                // R skips a local that is no function, so it may still be
                // the definition of a file.
                Some(Err(())) => {}
                None => self.bare_calls.push((relation, name)),
            },
            "namespace_operator" if left.is_some_and(|l| BASE_PACKAGES.contains(&l)) => {
                self.targets.push(RelationTarget {
                    relation,
                    external: true,
                    ..Default::default()
                });
            }
            "extract_operator" if matches!(left, Some("self" | "private" | ".self")) => {
                if let Some(class) = self.frames.last().and_then(|frame| frame.class) {
                    self.self_calls.push((relation, class, name));
                }
            }
            _ => {}
        }
    }

    /// The argument a caller such as `lapply` takes a function in, written
    /// as a name or a string.
    fn function_arguments(
        &mut self,
        call: Node<'a>,
        name: &str,
        arguments: &[Argument<'a>],
        ctx: Ctx,
    ) {
        let Some((_, formals)) = TAKES_FUNCTION.iter().find(|(caller, _)| *caller == name) else {
            return;
        };
        let Some(wanted) = formals.last() else {
            return;
        };
        let (piped, mut filled) = self.piped_arguments(call, arguments);
        filled.extend(arguments.iter().map(|argument| match piped {
            Some((placeholder, value)) if self.text(argument.value) == placeholder => {
                Argument { value, ..*argument }
            }
            _ => *argument,
        }));
        let Some(mut value) = formal(&filled, formals, wanted) else {
            return;
        };
        while value.kind() == "parenthesized_expression" {
            let Some(body) = value.child_by_field_name("body") else {
                return;
            };
            value = body;
        }
        if let Some(text) = self.string_value(value) {
            self.value_use(text, value, ctx.owner, true);
        } else if value.kind() == "identifier" {
            let name = self.text(value);
            let left =
                piped.is_some_and(|(_, left)| left.byte_range().contains(&value.start_byte()));
            if left && self.formula == 0 {
                // The walk read the left side before this call.
                if let Some(read) = self.uses.last_mut().filter(|used| used.at == value) {
                    read.function = true;
                }
                return;
            }
            self.taken.insert(value.id());
            self.value_use(name, value, ctx.owner, true);
        }
    }

    /// For a call on the right of a pipe, the placeholder of that pipe and
    /// its left side; and that side as the first unnamed argument, which it
    /// is unless an argument is the placeholder.
    fn piped_arguments(
        &self,
        call: Node<'a>,
        arguments: &[Argument<'a>],
    ) -> (Option<(&'static str, Node<'a>)>, Vec<Argument<'a>>) {
        let piped = call.parent().and_then(|parent| {
            let placeholder = match self.operator(parent) {
                "|>" => "_",
                "%>%" => ".",
                _ => return None,
            };
            (parent.child_by_field_name("rhs") == Some(call)).then_some(())?;
            Some((placeholder, parent.child_by_field_name("lhs")?))
        });
        let first = piped
            .filter(|(placeholder, _)| {
                !arguments.iter().any(|a| self.text(a.value) == *placeholder)
            })
            .map(|(_, value)| Argument {
                node: value,
                name: None,
                value,
            });
        (piped, first.into_iter().collect())
    }

    /// The package `library(…)` and the like load, when it is written: with
    /// `character.only` a name is a variable that holds it.
    fn package(&self, arguments: &[Argument<'a>]) -> Option<&'a str> {
        let value = formal(arguments, &["package"], "package")?;
        let variable = arguments
            .iter()
            .any(|a| a.name == Some("character.only") && self.text(a.value) != "FALSE");
        self.string_value(value).or_else(|| {
            (value.kind() == "identifier" && !variable).then(|| self.text(value).trim_matches('`'))
        })
    }

    fn import(&mut self, ctx: Ctx, name: String, target: RelationTarget, node: Node<'a>) {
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

    /// `setMethod("g", "A", function(…) …)`: a method `g` of class `A`;
    /// `setReplaceMethod` gives `g<-`.
    fn set_method(
        &mut self,
        node: Node<'a>,
        setter: &str,
        arguments: &[Argument<'a>],
        ctx: Ctx,
        depth: u32,
    ) -> bool {
        const FORMALS: &[&str] = &["f", "signature", "definition"];
        let generic = formal(arguments, FORMALS, "f").and_then(|v| self.string_value(v));
        let class = formal(arguments, FORMALS, "signature").and_then(|value| {
            // `signature("A")` or `signature(x = "A")`.
            self.string_value(value).or_else(|| {
                self.arguments(value)
                    .iter()
                    .find_map(|argument| self.string_value(argument.value))
            })
        });
        let definition = formal(arguments, FORMALS, "definition");
        let (Some(generic), Some(class), Some(definition)) = (generic, class, definition) else {
            return false;
        };
        let suffix = if setter == "setReplaceMethod" {
            "<-"
        } else {
            ""
        };
        let name = format!("{generic}{suffix}");
        let id = self.out.push_symbol(
            name.clone(),
            SymbolKind::Method,
            location(node),
            Some(class.to_string()),
        );
        match definition.kind() {
            "function_definition" => self.function_body(node, definition, id, &name, depth),
            "identifier" => self.value_use(self.text(definition), definition, id, true),
            _ => self.visit(definition, Ctx { owner: id, ..ctx }, depth + 1),
        }
        true
    }

    /// S7's `method(g, A) <- function(…) …`: a method `g` of class `A`.
    fn s7_method(&mut self, node: Node<'a>, target: Node<'a>, value: Node<'a>, depth: u32) -> bool {
        if target.kind() != "call"
            || self.callee(target) != Some("method")
            || value.kind() != "function_definition"
        {
            return false;
        }
        let arguments = self.arguments(target);
        let generic = arguments.first().and_then(|a| self.named(a.value));
        let class = arguments.get(1).and_then(|a| {
            // `list(A, B)` dispatches on several arguments.
            self.named(a.value)
                .or_else(|| self.named(self.arguments(a.value).first()?.value))
        });
        let (Some(generic), Some(class)) = (generic, class) else {
            return false;
        };
        let id = self.out.push_symbol(
            generic.to_string(),
            SymbolKind::Method,
            location(node),
            Some(class.to_string()),
        );
        self.function_body(node, value, id, generic, depth);
        true
    }

    /// The name `f` or `pkg::f` writes.
    fn named(&self, node: Node<'a>) -> Option<&'a str> {
        let name = match node.kind() {
            "identifier" => node,
            "namespace_operator" => node.child_by_field_name("rhs")?,
            _ => return None,
        };
        Some(self.text(name).trim_matches('`'))
    }

    /// `setGeneric("g", function(…) …)` and S7's `g <- new_generic("g", …)`.
    fn generic(
        &mut self,
        node: Node<'a>,
        setter: &str,
        binding: Option<&'a str>,
        arguments: &[Argument<'a>],
        depth: u32,
    ) -> bool {
        let (mut formals, function): (&[&str], _) = match setter {
            "setGeneric" => (&["name", "def"], "def"),
            _ => (&["name", "dispatch_args", "fun"], "fun"),
        };
        if self.named_by_walrus(node) {
            formals = &formals[1..];
        }
        let written = formal(arguments, formals, "name").and_then(|v| self.string_value(v));
        let Some(name) = binding.or(written) else {
            return false;
        };
        let id = self
            .out
            .push_symbol(name.to_string(), SymbolKind::Function, location(node), None);
        self.generics.insert(name);
        let function = formal(arguments, formals, function);
        if let Some(function) = function.filter(|f| f.kind() == "function_definition") {
            self.function_body(node, function, id, name, depth);
        }
        true
    }

    /// `A := new_class(…)`: S7 passes the name on, so no argument gives it.
    fn named_by_walrus(&self, call: Node<'a>) -> bool {
        call.parent().is_some_and(|parent| {
            parent.kind() == "binary_operator" && self.operator(parent) == ":="
        })
    }

    /// `setClassUnion("U", c("A", "B"))`: a class that `A` and `B`, when
    /// this file declares them, extend.
    fn class_union(&mut self, node: Node<'a>, arguments: &[Argument<'a>]) -> bool {
        const FORMALS: &[&str] = &["name", "members"];
        let name = formal(arguments, FORMALS, "name").and_then(|v| self.string_value(v));
        let Some(name) = name else {
            return false;
        };
        self.out
            .push_symbol(name.to_string(), SymbolKind::Class, location(node), None);
        let Some(members) = formal(arguments, FORMALS, "members") else {
            return true;
        };
        let mut names: Vec<&str> = self.string_value(members).into_iter().collect();
        let listed = self.arguments(members);
        names.extend(listed.iter().filter_map(|a| self.string_value(a.value)));
        let ids: Vec<SymbolId> = self
            .out
            .symbols()
            .iter()
            .filter(|s| s.kind == SymbolKind::Class && names.contains(&s.name.as_str()))
            .map(|s| s.id)
            .collect();
        for id in ids {
            self.parent(id, name, node);
        }
        true
    }

    /// `setClass`, `setRefClass`, `R6Class` and S7's `new_class`: a class,
    /// its fields, methods and parents. Returns false when no class name can
    /// be found.
    fn class_definition(
        &mut self,
        node: Node<'a>,
        constructor: &str,
        binding: Option<&'a str>,
        arguments: &[Argument<'a>],
        depth: u32,
    ) -> bool {
        let mut formals: &[&str] = match constructor {
            "setClass" => &["Class", "representation", "prototype", "contains"],
            "setRefClass" => &["Class", "fields", "contains", "methods"],
            "R6Class" => &["classname", "public", "private", "active", "inherit"],
            _ => &["name", "parent", "package", "properties"],
        };
        let name = formals[0];
        if self.named_by_walrus(node) {
            formals = &formals[1..];
        }
        let written = formal(arguments, formals, name).and_then(|v| self.string_value(v));
        let Some(name) = written.or(binding) else {
            return false;
        };
        let id = self
            .out
            .push_symbol(name.to_string(), SymbolKind::Class, location(node), None);
        let inside = Ctx {
            owner: id,
            local: true,
        };
        for (label, value) in labeled(arguments, formals) {
            match (constructor, label) {
                (_, "contains") => self.parents(id, value),
                ("R6Class", "inherit") | ("new_class", "parent") => match self.named(value) {
                    Some(parent) => self.parent(id, parent, value),
                    None => self.visit(value, inside, depth + 1),
                },
                ("setClass", "representation") => self.representation(id, value, name),
                ("setClass", "slots") | ("setRefClass", "fields") | ("new_class", "properties") => {
                    self.fields(value, name, inside, depth);
                }
                ("setRefClass", "methods") => self.members(value, name, true, inside, depth),
                ("R6Class", "public" | "private" | "active") => {
                    self.members(value, name, false, inside, depth);
                }
                // A prototype, a validity function and the like.
                _ => self.visit(value, inside, depth + 1),
            }
        }
        if let Some(generator) = binding.filter(|binding| *binding != name) {
            // `.A <- setClass("A")`: code constructs the class through it.
            let variable = self.out.push_symbol(
                generator.to_string(),
                SymbolKind::Variable,
                location(node),
                None,
            );
            let target = RelationTarget {
                path: Some(self.path.to_string()),
                kind: Some(SymbolKind::Class),
                ..Default::default()
            };
            self.reference(variable, name, node, target);
        }
        true
    }

    /// `representation("Base", x = "numeric")`: an unnamed entry is a parent,
    /// a named one a field.
    fn representation(&mut self, id: SymbolId, value: Node<'a>, class: &str) {
        if let Some(parent) = self.string_value(value) {
            self.parent(id, parent, value);
        }
        for argument in self.arguments(value) {
            match (argument.name, self.string_value(argument.value)) {
                (Some(field), _) => self.field(field, argument.value, class),
                (None, Some(parent)) => self.parent(id, parent, argument.value),
                (None, None) => {}
            }
        }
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
        // `"VIRTUAL"` marks an abstract S4 class.
        if !name.is_empty() && name != "NULL" && name != "VIRTUAL" {
            self.out
                .push_relation(id, RelationKind::Extends, name.to_string(), location(at));
        }
    }

    fn field(&mut self, name: &str, at: Node<'a>, class: &str) {
        self.out.push_symbol(
            name.trim_matches('`').to_string(),
            SymbolKind::Field,
            location(at),
            Some(class.to_string()),
        );
    }

    /// `list(a = "numeric")`, `c(a = "numeric")` or `c("a", "b")`: each name
    /// is a field of the class, which owns the calls in the values.
    fn fields(&mut self, value: Node<'a>, class: &str, inside: Ctx, depth: u32) {
        for argument in self.arguments(value) {
            let field = argument.name.or_else(|| self.string_value(argument.value));
            if let Some(field) = field {
                self.field(field, argument.value, class);
            }
            self.visit(argument.value, inside, depth + 1);
        }
    }

    /// `list(name = function(…) …, other = 1)`: function values are methods,
    /// and with `functions_only` false the rest are fields.
    fn members(
        &mut self,
        value: Node<'a>,
        class: &'a str,
        functions_only: bool,
        inside: Ctx,
        depth: u32,
    ) {
        for argument in self.arguments(value) {
            let Some(name) = argument.name else {
                continue;
            };
            if argument.value.kind() == "function_definition" {
                let name = name.trim_matches('`');
                let id = self.out.push_symbol(
                    name.to_string(),
                    SymbolKind::Method,
                    location(argument.value),
                    Some(class.to_string()),
                );
                self.member_body(argument.node, argument.value, id, name, Some(class), depth);
            } else {
                if !functions_only {
                    self.field(name, argument.value, class);
                }
                self.visit(argument.value, inside, depth + 1);
            }
        }
    }
}

/// Packages every R installation has: `stats::sd` is never the project's.
const BASE_PACKAGES: &[&str] = &[
    "base",
    "compiler",
    "datasets",
    "grDevices",
    "graphics",
    "grid",
    "methods",
    "parallel",
    "splines",
    "stats",
    "stats4",
    "tcltk",
    "tools",
    "utils",
];

/// Callers that run a function given by name, with their parameters up to
/// the one that takes it.
const TAKES_FUNCTION: &[(&str, &[&str])] = &[
    ("lapply", &["X", "FUN"]),
    ("sapply", &["X", "FUN"]),
    ("vapply", &["X", "FUN"]),
    ("eapply", &["env", "FUN"]),
    ("apply", &["X", "MARGIN", "FUN"]),
    ("tapply", &["X", "INDEX", "FUN"]),
    ("outer", &["X", "Y", "FUN"]),
    ("mapply", &["FUN"]),
    ("Map", &["f"]),
    ("Filter", &["f"]),
    ("Reduce", &["f"]),
    ("Find", &["f"]),
    ("Position", &["f"]),
    ("do.call", &["what"]),
    ("match.fun", &["FUN"]),
    ("Vectorize", &["FUN"]),
    ("map", &[".x", ".f"]),
    ("map_chr", &[".x", ".f"]),
    ("map_dbl", &[".x", ".f"]),
    ("map_int", &[".x", ".f"]),
    ("map_lgl", &[".x", ".f"]),
    ("map2", &[".x", ".y", ".f"]),
    ("walk", &[".x", ".f"]),
];

/// Every argument with the formal parameter it fills, matched as R does: by
/// its whole name, by the start of one formal's name, and for an unnamed one
/// the next of `formals` no other argument names.
fn labeled<'a, 'f: 'a>(
    arguments: &[Argument<'a>],
    formals: &'f [&'f str],
) -> Vec<(&'a str, Node<'a>)> {
    let exact = |formal: &str| arguments.iter().any(|a| a.name == Some(formal));
    let full_name = |name: &'a str| -> &'a str {
        let mut started = formals
            .iter()
            .filter(|formal| formal.starts_with(name) && !exact(formal));
        match (started.next(), started.next()) {
            (Some(formal), None) if !formals.contains(&name) => formal,
            _ => name,
        }
    };
    let names: Vec<Option<&str>> = arguments.iter().map(|a| a.name.map(full_name)).collect();
    let mut free = formals
        .iter()
        .filter(|formal| !names.contains(&Some(**formal)));
    arguments
        .iter()
        .zip(&names)
        .filter_map(|(argument, name)| {
            let label = name.or_else(|| free.next().copied())?;
            Some((label, argument.value))
        })
        .collect()
}

/// The value `arguments` give to the parameter `wanted`.
fn formal<'a>(
    arguments: &[Argument<'a>],
    formals: &'static [&'static str],
    wanted: &str,
) -> Option<Node<'a>> {
    labeled(arguments, formals)
        .into_iter()
        .find(|(label, _)| *label == wanted)
        .map(|(_, value)| value)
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
                Some("<-" | "=") => node.child_by_field_name("lhs"),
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

/// A call that declares what it is assigned to: a class or an S7 generic.
fn defines_by_name(walker: &Walker, call: Node) -> bool {
    matches!(
        walker.callee(call),
        Some("setClass" | "setRefClass" | "R6Class" | "new_class" | "new_generic")
    )
}
