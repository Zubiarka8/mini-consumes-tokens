//! `LanguageParser` implementation for Lua, via `tree-sitter-lua`.
//!
//! Lua was deliberately chosen for this crate because it is *not* one of the
//! project's seven initial languages — it exists purely to prove the plugin
//! architecture: everything needed to support it lives here, in a single new
//! crate, with zero changes to `mct-core`, `mct-index`, or `mct-mcp-server`.
//!
//! Node/field names below (`function_declaration`, `dot_index_expression`,
//! `method_index_expression`, `variable_list`/`expression_list` pairing,
//! etc.) come from inspecting `tree-sitter-lua` 0.5.0's actual parse trees
//! (`tree_sitter::Node::to_sexp`), not from grammar docs — Lua's grammar is
//! less standardized across tree-sitter-lua forks than Rust's or Python's.

mod details;
mod globals;
mod http_routes;
mod libraries;
mod literals;
mod tokens;

pub use tokens::LuaTokenSource;

use mct_core::{
    LanguageParser, Location, ParseError, ParsedFile, RelationKind, RelationTarget, SourceFile,
    SymbolDetail, SymbolId, SymbolKind, SymbolRecord, SymbolRelation, MAX_TRAVERSAL_DEPTH,
};
use mct_tree_sitter::{first_error, location, module_location};
use std::collections::{HashMap, HashSet};
use tree_sitter::{Node, Parser};

pub struct LuaParser;

impl LanguageParser for LuaParser {
    fn language_id(&self) -> &'static str {
        "lua"
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        &["lua"]
    }

    fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError> {
        let mut parser = Parser::new();
        #[allow(clippy::expect_used)]
        // SAFETY: `tree_sitter_lua::LANGUAGE` is a statically linked grammar
        // compiled into this binary; `set_language` only fails on an ABI
        // mismatch between the grammar and this `tree-sitter` version, which
        // Cargo.lock pins at build time — it never depends on the content of
        // an indexed repo.
        parser
            .set_language(&tree_sitter_lua::LANGUAGE.into())
            .expect("tree-sitter-lua grammar is statically valid");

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
        let mut walker = Walker::new(&file.contents, &file.relative_path, root);
        let module_id =
            walker.push_symbol(module_name, SymbolKind::Module, module_location(root), None);
        walker.visit_children(root, module_id, 0);
        let mut parsed = walker.finish();
        parsed.literals = literals::collect(root, &file.contents);
        Ok(parsed)
    }
}

/// The module a file defines: its stem, except that a package's `init.lua`
/// is named after its directory, because `require("a.b")` loads either
/// `a/b.lua` or `a/b/init.lua`.
fn module_name_for(relative_path: &str) -> String {
    let mut segments = relative_path.rsplit('/');
    let file = segments.next().unwrap_or(relative_path);
    if file == "init.lua" {
        if let Some(directory) = segments.next().filter(|d| !d.is_empty()) {
            return directory.to_string();
        }
    }
    file.trim_end_matches(".lua").to_string()
}

fn text<'a>(node: Node, source: &'a str) -> &'a str {
    node.utf8_text(source.as_bytes()).unwrap_or_default()
}

/// A module a local name was bound to by a literal `require`, possibly through
/// one of its fields (`require("a.b").C`).
#[derive(Clone)]
struct Import {
    /// The dotted module path as written.
    module: String,
    field: Option<String>,
}

/// What the walk knows about one lexically scoped local name.
#[derive(Clone, Default)]
struct Binding {
    /// A symbol for the name exists already, so assigning it again is a
    /// reassignment, not a declaration.
    indexed: bool,
    import: Option<Import>,
    /// The in-file name an alias such as `local B = Child` stands for.
    alias_of: Option<String>,
    /// The name is a function of this file (`local function f`,
    /// `local f = function`, or `local f` assigned a function later).
    function: bool,
    /// A parameter, loop variable or other local of a function: its symbol,
    /// if it has one, is a `Variable`.
    variable: bool,
    /// The function its symbol belongs to (the symbol's `parent`), which
    /// tells it from a namesake in another function of the file.
    parent: Option<String>,
    /// Initialised from a namesake (`local f = f`, `local f = T.f`): calls
    /// mean that other definition, which this file may not declare.
    forwards: bool,
    /// Uses of a `local f` that has no value yet, settled when a function is
    /// assigned to it.
    pending: Vec<PendingUse>,
    /// The class of this file an instance local is built from
    /// (`local self = setmetatable({}, T)`): its `x.f = …` are fields of `T`.
    instance_of: Option<String>,
}

/// A use of a declared but still unassigned local.
#[derive(Clone)]
enum PendingUse {
    /// `f(…)`, recorded as this relation.
    Call(usize),
    /// `register(f)`, by this owner at this place.
    Value(SymbolId, Location),
}

/// A member of a table of this file, used before the file is fully read.
struct MemberUse {
    /// The dotted path of the table, as written.
    table: String,
    name: String,
    /// The table is a local of this file, so no other file adds to it under
    /// this name.
    local: bool,
    site: PendingUse,
}

/// The target of an `Extends` or `References` relation: the name to link and
/// the proof of where it was imported from, when there is one.
struct TargetRef {
    name: String,
    import: Option<Import>,
}

struct Walker<'a> {
    source: &'a str,
    /// This file's path, the target of a reference to one of its classes.
    path: &'a str,
    /// Call qualifiers naming a table of this file (`Animal` in
    /// `Animal.new()`, `W.Widget` in `W.Widget.make()`): the caller, the
    /// dotted table path and where it is written. `finish` keeps those that
    /// name a class.
    qualifier_uses: Vec<(SymbolId, String, Location)>,
    /// Calls and value uses of a member of a table of this file (`M.f(…)`,
    /// `register(M.f)`). `finish` links those the file declares.
    member_uses: Vec<MemberUse>,
    /// Bare names used as values that no local binds. `finish` keeps those
    /// that name a global function of this file.
    global_uses: Vec<(SymbolId, String, Location)>,
    global_functions: HashSet<String>,
    symbols: Vec<SymbolRecord>,
    relations: Vec<SymbolRelation>,
    relation_targets: Vec<RelationTarget>,
    details: Vec<SymbolDetail>,
    next_id: SymbolId,
    /// Function bodies (named or anonymous) the walk is currently inside.
    function_depth: u32,
    /// Names of the named functions the walk is inside, innermost last: the
    /// parent of a named function declared in one of them.
    enclosing: Vec<String>,
    /// The table `T` of the innermost enclosing `function T:m()`, whose
    /// implicit `self` a colon call's receiver is; `None` when `self` is
    /// unknown or an explicit parameter.
    self_table: Option<String>,
    /// Lexical scopes, innermost last; the first is the file's.
    scopes: Vec<HashMap<String, Binding>>,
    /// Globals already indexed: the first assignment declares one.
    globals: HashSet<String>,
    /// Which Lua standard globals this file can only mean as the host's.
    std_globals: globals::StdGlobals,
    /// HTTP endpoints this file uses, and routes waiting for their handler
    /// (see `http_routes`).
    join_points: Vec<mct_core::JoinPoint>,
    routes: Vec<http_routes::Route>,
    lapis: bool,
}

impl<'a> Walker<'a> {
    fn new(source: &'a str, path: &'a str, root: Node) -> Self {
        Self {
            std_globals: globals::StdGlobals::of(root, source),
            source,
            path,
            qualifier_uses: Vec::new(),
            member_uses: Vec::new(),
            global_uses: Vec::new(),
            global_functions: HashSet::new(),
            join_points: Vec::new(),
            routes: Vec::new(),
            lapis: http_routes::mentions_lapis(source),
            symbols: Vec::new(),
            relations: Vec::new(),
            relation_targets: Vec::new(),
            details: Vec::new(),
            next_id: 0,
            function_depth: 0,
            enclosing: Vec::new(),
            self_table: None,
            scopes: vec![HashMap::new()],
            globals: HashSet::new(),
        }
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn declare(&mut self, name: &str, binding: Binding) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), binding);
        }
    }

    fn lookup(&self, name: &str) -> Option<&Binding> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    fn lookup_mut(&mut self, name: &str) -> Option<&mut Binding> {
        self.scopes
            .iter_mut()
            .rev()
            .find_map(|scope| scope.get_mut(name))
    }

    /// Whether assigning `var` declares a symbol (`true`) or only reassigns a
    /// name that has one already. Only a plain name can be a reassignment:
    /// a declared local, or a global assigned before.
    fn declares(&mut self, var: Node, is_local: bool) -> bool {
        if is_local || var.kind() != "identifier" {
            return true;
        }
        let name = text(var, self.source).to_string();
        if let Some(binding) = self.lookup_mut(&name) {
            return !std::mem::replace(&mut binding.indexed, true);
        }
        self.globals.insert(name)
    }

    /// The name of the function symbol `owner`, when `owner` is one.
    fn function_name(&self, owner: SymbolId) -> Option<String> {
        if owner == FILE_MODULE {
            return None;
        }
        self.symbols
            .get(owner as usize)
            .map(|s| s.name.clone())
            .filter(|n| !n.is_empty())
    }

    /// Outside every function body: a declaration here belongs to the file.
    fn at_file_scope(&self) -> bool {
        self.function_depth == 0
    }

    fn push_symbol(
        &mut self,
        name: String,
        kind: SymbolKind,
        location: Location,
        parent: Option<String>,
    ) -> SymbolId {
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

    fn visit_children(&mut self, node: Node, owner: SymbolId, depth: u32) {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            self.visit(child, owner, depth + 1);
        }
    }

    /// `depth` bounds native stack usage against adversarially deep/nested
    /// input (see `MAX_TRAVERSAL_DEPTH`) — every recursive call below passes
    /// `depth + 1`, and this early-return prunes the subtree instead of
    /// recursing further once the ceiling is hit.
    fn visit(&mut self, node: Node, owner: SymbolId, depth: u32) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            return;
        }
        match node.kind() {
            // `function foo() end`, `local function foo() end`,
            // `function M.new() end`, `function M:greet() end` — same node
            // kind for all four; `local` and dotted/method names only
            // differ in which *field of the parent* points here, which a
            // kind-based match never sees, so this one arm covers all of
            // them uniformly.
            "function_declaration" => {
                if let Some(name_node) = node.child_by_field_name("name") {
                    let (name, parent, is_method) = target_name(name_node, self.source);
                    let kind = if is_method || parent.is_some() {
                        SymbolKind::Method
                    } else {
                        SymbolKind::Function
                    };
                    // A plain name inside a function belongs to it.
                    let parent = parent.or_else(|| self.enclosing.last().cloned());
                    let declared_in = parent.clone();
                    let is_local = node.prev_sibling().is_some_and(|s| s.kind() == "local")
                        || text(node, self.source).starts_with("local ");
                    if name_node.kind() == "identifier" {
                        if is_local {
                            let binding = Binding {
                                indexed: true,
                                function: true,
                                parent: declared_in,
                                ..Binding::default()
                            };
                            self.declare(&name, binding);
                        } else {
                            self.globals.insert(name.clone());
                            self.assigned_function(&name, declared_in);
                        }
                    }
                    let id = self.push_symbol(name.clone(), kind, location(node), parent);
                    self.details.push(details::function_detail(
                        node,
                        node.start_byte(),
                        node,
                        name_node.kind() == "method_index_expression",
                        id,
                        self.source,
                    ));
                    self.push_parameters(node, id);
                    self.visit_named_body(node, name, id, depth);
                }
            }
            "assignment_statement" => self.visit_assignment(node, owner, depth),
            // `return handler` hands the function to the caller.
            "return_statement" => {
                let mut cursor = node.walk();
                let values: Vec<Node> = node
                    .named_children(&mut cursor)
                    .flat_map(|list| {
                        if list.kind() == "expression_list" {
                            let mut inner = list.walk();
                            list.named_children(&mut inner).collect()
                        } else {
                            vec![list]
                        }
                    })
                    .collect();
                for value in values {
                    self.reference_function_value(value, owner);
                }
                self.visit_children(node, owner, depth);
            }
            "variable_declaration" => self.visit_declaration(node, owner, depth),
            "block" => {
                self.push_scope();
                self.visit_children(node, owner, depth);
                self.pop_scope();
            }
            "for_statement" => self.visit_for(node, owner, depth),
            "function_call" => {
                if let Some(callee) = node.child_by_field_name("name") {
                    self.join_points
                        .extend(http_routes::use_of(node, callee, owner, self.source));
                    if self.lapis {
                        self.routes
                            .extend(http_routes::route_of(node, callee, self.source));
                    }
                    let (name, name_node) = call_target_name(callee, self.source);
                    if let Some((kind, path)) = self.file_loader(callee, &name, node) {
                        self.push_relation(owner, kind, path, location(node));
                    } else if name == "setmetatable" && callee.kind() == "identifier" {
                        self.visit_setmetatable(node);
                        self.push_instance_keys(node);
                        let relation = self.relations.len();
                        let to_name = name.clone();
                        self.push_relation(
                            owner,
                            RelationKind::Calls,
                            to_name,
                            location(name_node),
                        );
                        self.push_std_evidence(relation, callee);
                        self.push_local_evidence(relation, callee, &name);
                    } else if name == "require" && callee.kind() == "identifier" {
                        if let Some(module) = require_argument(node, self.source) {
                            let merged = self.push_module_import(owner, &module, location(node));
                            if !merged {
                                self.push_relation(
                                    owner,
                                    RelationKind::Imports,
                                    module,
                                    location(node),
                                );
                            }
                        }
                    } else if !name.is_empty() {
                        // location(name_node), not location(node): a chained
                        // call (`a:f(x):f(y)`) has its outer and inner
                        // function_call both start at `a`, which would make
                        // two same-named chained calls collide into one
                        // indistinguishable row.
                        let relation = self.relations.len();
                        self.push_relation(
                            owner,
                            RelationKind::Calls,
                            name.clone(),
                            location(name_node),
                        );
                        if self.relations.len() > relation
                            && callee.kind() == "method_index_expression"
                        {
                            self.push_receiver_evidence(relation, callee);
                        } else if self.relations.len() > relation {
                            self.push_instance_member_evidence(relation, callee);
                        }
                        self.push_std_evidence(relation, callee);
                        self.push_import_evidence(relation, callee, &name);
                        self.push_local_evidence(relation, callee, &name);
                        if let Some(table) = callee.child_by_field_name("table") {
                            self.push_qualifier_use(owner, table);
                        }
                    }
                    // `money.gross(net):to_json()`: the call this one is
                    // chained on sits in the callee's table expression; in
                    // `f(a)(b)`, `(f or g)(x)` and `t[f(x)]()` it is, or is
                    // part of, the callee itself.
                    if callee.kind() == "method_index_expression"
                        || member(callee, self.source).is_some()
                    {
                        if let Some(table) = callee.child_by_field_name("table") {
                            self.visit(table, owner, depth + 1);
                        }
                    } else if callee.kind() != "identifier" {
                        self.reference_function_value(callee, owner);
                        self.visit(callee, owner, depth + 1);
                    }
                }
                if let Some(arguments) = node.child_by_field_name("arguments") {
                    self.reference_function_values(arguments, owner);
                    self.visit_children(arguments, owner, depth + 1);
                }
            }
            // An anonymous function not caught by the assignment-statement
            // special case below (e.g. passed inline as a callback
            // argument): no symbol to record, but calls inside it still
            // attach to whatever function currently owns this scope.
            "function_definition" => self.visit_function_body(node, None, owner, depth),
            "table_constructor" => self.visit_table(node, None, owner, depth),
            // `Cache[key]`, `Config.limit`: reading a class table uses it.
            "dot_index_expression" | "bracket_index_expression" => {
                if let Some(table) = node.child_by_field_name("table") {
                    self.push_qualifier_use(owner, table);
                }
                self.visit_children(node, owner, depth + 1);
            }
            _ => self.visit_children(node, owner, depth + 1),
        }
    }

    /// The parameters of `function_node`, which declares the function `id`,
    /// as variables of it. An anonymous function has no symbol, so none.
    fn push_parameters(&mut self, function_node: Node, id: SymbolId) {
        let list: Vec<Node> = function_node
            .child_by_field_name("parameters")
            .into_iter()
            .collect();
        mct_tree_sitter::push_parameters(
            &mut self.symbols,
            &mut self.next_id,
            &self.details,
            &list,
            self.source,
            id,
        );
    }

    /// The body of `function_node`, indexed as the function `name`.
    fn visit_named_body(&mut self, function_node: Node, name: String, id: SymbolId, depth: u32) {
        self.enclosing.push(name.clone());
        self.visit_function_body(function_node, Some(name), id, depth);
        self.enclosing.pop();
    }

    /// `name` is `None` for an anonymous function: its parameters have no
    /// symbol, so a call to one must match nothing.
    fn visit_function_body(
        &mut self,
        function_node: Node,
        name: Option<String>,
        owner: SymbolId,
        depth: u32,
    ) {
        self.function_depth += 1;
        self.push_scope();
        let parameter = Binding {
            indexed: true,
            variable: true,
            parent: name,
            ..Binding::default()
        };
        let outer_self = self.self_table.clone();
        if let Some(name) = function_node
            .child_by_field_name("name")
            .filter(|n| n.kind() == "method_index_expression")
        {
            self.declare("self", parameter.clone());
            self.self_table = target_name(name, self.source).1;
        }
        if let Some(params) = function_node.child_by_field_name("parameters") {
            let mut cursor = params.walk();
            let names: Vec<String> = params
                .named_children(&mut cursor)
                .filter(|n| n.kind() == "identifier")
                .map(|n| text(n, self.source).to_string())
                .collect();
            for name in names {
                if name == "self" {
                    self.self_table = None;
                }
                self.declare(&name, parameter.clone());
            }
        }
        if let Some(body) = function_node.child_by_field_name("body") {
            self.visit_children(body, owner, depth + 1);
        }
        self.self_table = outer_self;
        self.pop_scope();
        self.function_depth -= 1;
    }

    /// `local a, b` with no value. Inside a function the names are variables
    /// of it; at file level they are only scoped, because the assignment that
    /// defines them (`local M` … `M = {}`) is what declares the symbol.
    fn visit_declaration(&mut self, node: Node, owner: SymbolId, depth: u32) {
        let mut cursor = node.walk();
        let children: Vec<Node> = node.named_children(&mut cursor).collect();
        let Some(variables) = children.iter().find(|n| n.kind() == "variable_list") else {
            self.visit_children(node, owner, depth + 1);
            return;
        };
        let mut names_cursor = variables.walk();
        let names: Vec<Node> = variables
            .named_children(&mut names_cursor)
            .filter(|n| n.kind() == "identifier")
            .collect();
        for name in names {
            let in_function = !self.at_file_scope() && owner != FILE_MODULE;
            if in_function {
                self.push_loop_or_local(name, owner);
            }
            let binding = Binding {
                indexed: in_function,
                variable: in_function,
                parent: self.function_name(owner),
                ..Binding::default()
            };
            self.declare(text(name, self.source), binding);
        }
    }

    /// A variable declared inside the function `owner`.
    fn push_loop_or_local(&mut self, name: Node, owner: SymbolId) {
        let function = self.function_name(owner);
        self.push_symbol(
            text(name, self.source).to_string(),
            SymbolKind::Variable,
            span(name, name),
            function,
        );
    }

    /// `for i = a, b do … end` and `for k, v in pairs(t) do … end`: the loop
    /// variables are locals of the loop, and variables of the enclosing
    /// function.
    fn visit_for(&mut self, node: Node, owner: SymbolId, depth: u32) {
        self.push_scope();
        if let Some(clause) = node.child_by_field_name("clause") {
            let mut names: Vec<Node> = Vec::new();
            if clause.kind() == "for_numeric_clause" {
                for field in ["start", "end", "step"] {
                    if let Some(expression) = clause.child_by_field_name(field) {
                        self.visit(expression, owner, depth + 1);
                    }
                }
                names.extend(clause.child_by_field_name("name"));
            } else {
                let mut cursor = clause.walk();
                let children: Vec<Node> = clause.named_children(&mut cursor).collect();
                for child in children {
                    if child.kind() == "variable_list" {
                        let mut inner = child.walk();
                        names.extend(
                            child
                                .named_children(&mut inner)
                                .filter(|n| n.kind() == "identifier"),
                        );
                    } else {
                        self.visit_children(child, owner, depth + 1);
                    }
                }
            }
            for name in names {
                if !self.at_file_scope() && owner != FILE_MODULE {
                    self.push_loop_or_local(name, owner);
                }
                let binding = Binding {
                    indexed: true,
                    variable: true,
                    parent: self.function_name(owner),
                    ..Binding::default()
                };
                self.declare(text(name, self.source), binding);
            }
        }
        if let Some(body) = node.child_by_field_name("body") {
            self.visit(body, owner, depth + 1);
        }
        self.pop_scope();
    }

    /// `local M = {}` (or a plain global `M = {}`), and `local x = function()
    /// ... end` — Lua has no `class`/`module` keyword, so both patterns are
    /// only visible as an assignment whose right-hand side is a
    /// `table_constructor` or `function_definition`. Pairs `variable_list`
    /// and `expression_list` positionally (Lua's own multiple-assignment
    /// semantics); anything else on the right just gets recursed into for
    /// nested calls/requires, without producing a symbol.
    fn visit_assignment(&mut self, node: Node, owner: SymbolId, depth: u32) {
        // `variable_list`/`expression_list` are plain positional children of
        // `assignment_statement` in this grammar, not named fields on it
        // (only the identifiers *inside* each one carry field names) — found
        // by kind rather than `child_by_field_name`, which returns nothing here.
        let mut cursor = node.walk();
        let children: Vec<Node> = node.children(&mut cursor).collect();
        let Some(variables) = children
            .iter()
            .find(|n| n.kind() == "variable_list")
            .copied()
        else {
            return;
        };
        let Some(values) = children
            .iter()
            .find(|n| n.kind() == "expression_list")
            .copied()
        else {
            return;
        };
        let mut var_cursor = variables.walk();
        let vars: Vec<Node> = variables
            .named_children(&mut var_cursor)
            .filter(|n| n.kind() != "attribute")
            .collect();
        let mut val_cursor = values.walk();
        let vals: Vec<Node> = values.named_children(&mut val_cursor).collect();

        let is_local = node
            .parent()
            .is_some_and(|p| p.kind() == "variable_declaration");
        for var in &vars {
            self.visit_target(*var, owner, depth);
        }
        for (i, value) in vals.iter().enumerate() {
            let matching_var = vars.get(i);
            // `alias = handler` and `M.slot = handler` use the function, but
            // a class wired to itself (`T.__index = T`) is not used by that.
            let wires_itself = matching_var
                .and_then(|var| member(*var, self.source))
                .is_some_and(|(table, _, name)| {
                    name.starts_with("__") && text(table, self.source) == text(*value, self.source)
                });
            if !wires_itself {
                self.reference_function_value(*value, owner);
            }
            // Every name is declared (or found to be a reassignment) once,
            // whatever the value turns out to be.
            let new = matching_var.is_none_or(|var| self.declares(*var, is_local));
            match value.kind() {
                "function_definition" => {
                    if let Some(var) = matching_var.filter(|_| new) {
                        let (name, parent, _) = target_name(*var, self.source);
                        // `T.f = function` is a method of T, as `function
                        // T.f()` is; it spans the target through `end`.
                        let kind = if parent.is_some() {
                            SymbolKind::Method
                        } else {
                            SymbolKind::Function
                        };
                        // `local f = function` inside a function belongs to
                        // it, as `local function f` does.
                        let parent =
                            parent.or_else(|| self.enclosing.last().filter(|_| is_local).cloned());
                        let id = self.push_symbol(name.clone(), kind, span(*var, *value), parent);
                        // `local f = function`: the annotations precede the
                        // whole `local` statement, and the header starts
                        // there unless the assignment has several targets.
                        let statement = node
                            .parent()
                            .filter(|p| p.kind() == "variable_declaration")
                            .unwrap_or(node);
                        let start = if vars.len() == 1 {
                            statement.start_byte()
                        } else {
                            var.start_byte()
                        };
                        self.details.push(details::function_detail(
                            statement,
                            start,
                            *value,
                            false,
                            id,
                            self.source,
                        ));
                        self.push_parameters(*value, id);
                        self.visit_named_body(*value, name, id, depth);
                        if !is_local && var.kind() == "identifier" {
                            self.assigned_function(text(*var, self.source), None);
                        }
                        continue;
                    }
                    self.visit_function_body(*value, None, owner, depth);
                }
                "table_constructor" => {
                    // A table bound to a name at file level is a module; a
                    // local table in a function, or one stored through an
                    // index (`t[#t + 1] = {}`), is just a value.
                    let module = match matching_var {
                        Some(var) if new && self.at_file_scope() && is_name_target(*var) => {
                            let (name, parent, _) = target_name(*var, self.source);
                            let qualified = parent
                                .as_ref()
                                .map_or_else(|| name.clone(), |p| format!("{p}.{name}"));
                            self.push_symbol(name, SymbolKind::Module, span(*var, *value), parent);
                            Some(qualified)
                        }
                        Some(var) if new => {
                            self.push_assigned(*var, *value, is_local, owner, false);
                            None
                        }
                        _ => None,
                    };
                    self.visit_table(*value, module, owner, depth);
                }
                _ => {
                    if let Some(var) = matching_var.filter(|_| new) {
                        if !self.mark_class_by_index(*var, *value)
                            && !self.push_class_from_setmetatable(*var, *value)
                            && !self.push_class_from_helper(*var, *value)
                            && !self.is_import_call(*value)
                        {
                            let literal = is_literal_value(*value);
                            self.push_assigned(*var, *value, is_local, owner, literal);
                            self.push_delegation(*var, *value);
                        }
                    }
                    self.visit(*value, owner, depth + 1);
                }
            }
        }
        // `local a, b = f()`: a trailing call supplies every remaining name.
        if vals.last().is_some_and(|v| v.kind() == "function_call") {
            if let Some(last) = vals.last() {
                for var in vars.iter().skip(vals.len()) {
                    if self.declares(*var, is_local) {
                        self.push_assigned(*var, *last, is_local, owner, false);
                    }
                }
            }
        }
        // `x = …` rebinds a local: it is an instance of what it now holds.
        if !is_local {
            for (i, var) in vars.iter().enumerate() {
                if var.kind() != "identifier" {
                    continue;
                }
                let instance = vals.get(i).and_then(|v| self.instance_class(*v));
                if let Some(binding) = self.lookup_mut(text(*var, self.source)) {
                    binding.instance_of = instance;
                }
            }
        }
        // A local is in scope after its own declaration, never inside the
        // values it is initialised from (`local x = x`).
        if is_local {
            for (i, var) in vars.iter().enumerate() {
                if var.kind() != "identifier" {
                    continue;
                }
                let name = text(*var, self.source);
                let binding = self.binding_for(name, vals.get(i).copied(), owner);
                self.declare(name, binding);
            }
        }
    }

    /// The expressions inside an assignment target: `t[key(x)] = v` and
    /// `find(id).name = v` call `key` and `find`.
    fn visit_target(&mut self, target: Node, owner: SymbolId, depth: u32) {
        let mut node = target;
        while matches!(
            node.kind(),
            "dot_index_expression" | "bracket_index_expression"
        ) {
            if node.kind() == "bracket_index_expression" {
                if let Some(key) = node.child_by_field_name("field") {
                    self.visit(key, owner, depth + 1);
                }
            }
            let Some(table) = node.child_by_field_name("table") else {
                return;
            };
            node = table;
        }
        if node.kind() != "identifier" {
            self.visit(node, owner, depth + 1);
        }
    }

    /// What a local initialised from `value` stands for: the module it
    /// required, or the in-file name it aliases.
    fn binding_for(&self, local: &str, value: Option<Node>, owner: SymbolId) -> Binding {
        let function = value.is_some_and(|v| v.kind() == "function_definition");
        let mut binding = Binding {
            indexed: true,
            function,
            variable: !function && !self.at_file_scope(),
            parent: if function {
                self.enclosing.last().cloned()
            } else {
                self.function_name(owner)
            },
            ..Binding::default()
        };
        let Some(value) = value else {
            return binding;
        };
        binding.import = self.import_of(value);
        binding.instance_of = self.instance_class(value);
        binding.forwards = names_member(value, local, self.source) && !self.is_host_value(value);
        if binding.import.is_none() && value.kind() == "identifier" {
            let name = text(value, self.source);
            binding.alias_of = Some(
                self.lookup(name)
                    .and_then(|b| b.alias_of.clone())
                    .unwrap_or_else(|| name.to_string()),
            );
        }
        binding
    }

    /// `type` or `string.find` where no local rebinds `type` or `string`: a
    /// local caching it (`local type = type`) stands for nothing indexed.
    fn is_host_value(&self, value: Node) -> bool {
        let root = match member(value, self.source) {
            Some((table, _, _)) => table,
            None => value,
        };
        let name = text(root, self.source);
        root.kind() == "identifier"
            && globals::is_host_name(name)
            && self.lookup(name).is_none()
            && !self.globals.contains(name)
    }

    /// The module `node` evaluates to when that is provable from the source:
    /// a literal `require`, a local bound to one, or a field of either.
    fn import_of(&self, node: Node) -> Option<Import> {
        match node.kind() {
            "function_call" => self.required_module(node).map(|module| Import {
                module,
                field: None,
            }),
            "identifier" => self.lookup(text(node, self.source))?.import.clone(),
            "dot_index_expression" | "bracket_index_expression" => {
                let (table, _, field) = member(node, self.source)?;
                let base = self.import_of(table).filter(|i| i.field.is_none())?;
                Some(Import {
                    field: Some(field),
                    ..base
                })
            }
            _ => None,
        }
    }

    /// The literal module a `require("m")` call loads, unless `require` has
    /// been rebound in this file.
    fn required_module(&self, call: Node) -> Option<String> {
        let callee = call.child_by_field_name("name")?;
        if callee.kind() != "identifier"
            || text(callee, self.source) != "require"
            || self.lookup("require").is_some()
        {
            return None;
        }
        require_argument(call, self.source)
    }

    /// A variable, constant or table field bound by an assignment. File-level
    /// targets are always indexed, whatever the value; inside a function a
    /// plain `local` name is, as a variable of that function, and a global's
    /// first assignment is, as a variable of no scope. Inside a colon method
    /// `function T:m()`, the first `self.x = …` is a field of `T`, unless `T`
    /// already declares `x`; other assignments to fields from within a
    /// function are not declarations.
    /// A computed `__…` slot (`Class.__index = Class`) is metatable wiring,
    /// not a field worth a symbol.
    fn push_assigned(
        &mut self,
        var: Node,
        end: Node,
        is_local: bool,
        owner: SymbolId,
        literal: bool,
    ) {
        if !is_name_target(var) && member(var, self.source).is_none() {
            return;
        }
        let (name, parent, _) = target_name(var, self.source);
        if self.at_file_scope() {
            if !literal && name.starts_with("__") {
                return;
            }
            let is_const = var.next_named_sibling().is_some_and(|n| {
                n.kind() == "attribute" && text(n, self.source).trim() == "<const>"
            });
            let kind = if parent.is_some() {
                SymbolKind::Field
            } else if is_const {
                SymbolKind::Constant
            } else {
                SymbolKind::Variable
            };
            self.push_symbol(name, kind, span(var, end), parent);
        } else if let Some(table) = self.self_table_of(var) {
            let declared = self
                .symbols
                .iter()
                .any(|s| s.name == name && s.parent.as_deref() == Some(table.as_str()));
            if !declared {
                self.push_symbol(name, SymbolKind::Field, span(var, end), Some(table));
            }
        } else if is_local && var.kind() == "identifier" && owner != FILE_MODULE {
            let function = self.function_name(owner);
            self.push_symbol(name, SymbolKind::Variable, span(var, end), function);
        } else if !is_local && var.kind() == "identifier" {
            // A global first assigned inside a function belongs to no scope.
            self.push_symbol(name, SymbolKind::Variable, span(var, end), None);
        }
    }

    /// `require(...)`, `dofile(...)` or `loadfile(...)`: a name bound to one
    /// is an alias of the imported module, already an `Imports` relation, and
    /// would only duplicate the module's own symbol.
    fn is_import_call(&self, value: Node) -> bool {
        value.kind() == "function_call"
            && value.child_by_field_name("name").is_some_and(|callee| {
                callee.kind() == "identifier"
                    && matches!(text(callee, self.source), "require" | "dofile" | "loadfile")
            })
    }

    /// The table symbol (`Module` or already `Class`) a file-level name
    /// declared, promoted to a `Class`: a table is a class once a metatable
    /// is wired to it.
    fn promote_to_class(&mut self, name: &str) -> Option<SymbolId> {
        let symbol = self.symbols.iter_mut().rev().find(|s| {
            s.id != FILE_MODULE
                && s.parent.is_none()
                && s.name == name
                && matches!(s.kind, SymbolKind::Module | SymbolKind::Class)
        })?;
        symbol.kind = SymbolKind::Class;
        Some(symbol.id)
    }

    /// `Class.__index = Class` makes the table `Class` a class, and
    /// `W.Widget.__index = W.Widget` the nested table `Widget` of `W`.
    /// Returns whether the assignment was that idiom (and so declares
    /// nothing else).
    fn mark_class_by_index(&mut self, var: Node, value: Node) -> bool {
        if var.kind() != "dot_index_expression" || !self.at_file_scope() {
            return false;
        }
        let (field, table, _) = target_name(var, self.source);
        if field != "__index" {
            return false;
        }
        let Some(table) = table else {
            return false;
        };
        match value.kind() {
            "identifier" if text(value, self.source) == table => {
                self.promote_to_class(&table);
            }
            "dot_index_expression" if flatten_table(value, self.source) == table => {
                if let Some((outer, name)) = table.rsplit_once('.') {
                    self.promote_nested_to_class(outer, name);
                }
            }
            _ => return false,
        }
        true
    }

    /// The table `name` of `outer` (`W.Widget = {}`), promoted to a `Class`.
    fn promote_nested_to_class(&mut self, outer: &str, name: &str) {
        if let Some(symbol) = self.symbols.iter_mut().rev().find(|s| {
            s.name == name
                && s.parent.as_deref() == Some(outer)
                && matches!(s.kind, SymbolKind::Module | SymbolKind::Class)
        }) {
            symbol.kind = SymbolKind::Class;
        }
    }

    /// `local Dog = setmetatable({}, { __index = Animal })` at file level
    /// declares the class `Dog` extending `Animal`, and `W.Dog = …` the
    /// class `Dog` of `W`; without a base it is an ordinary value. Returns
    /// whether a class was declared.
    fn push_class_from_setmetatable(&mut self, var: Node, value: Node) -> bool {
        if !self.at_file_scope() || !is_name_target(var) || value.kind() != "function_call" {
            return false;
        }
        let Some(callee) = value.child_by_field_name("name") else {
            return false;
        };
        if callee.kind() != "identifier" || text(callee, self.source) != "setmetatable" {
            return false;
        }
        let Some(base) = self.metatable_base(value, 1) else {
            return false;
        };
        let (name, parent, _) = target_name(var, self.source);
        let id = self.push_symbol(name, SymbolKind::Class, span(var, value), parent);
        self.push_extends(id, base);
        true
    }

    /// `local Dog = class(Animal)`, `class("Dog", Animal)` and
    /// `Animal:extend()` / `Animal:subclass("Dog")` at file level declare the
    /// class `Dog`. The helper must be provable: `class` is not defined in
    /// this file, and a base (or the receiver of `extend`) is an imported
    /// module or a class of this file. Anything else stays an ordinary value.
    fn push_class_from_helper(&mut self, var: Node, value: Node) -> bool {
        if !self.at_file_scope() || var.kind() != "identifier" || value.kind() != "function_call" {
            return false;
        }
        let Some(callee) = value.child_by_field_name("name") else {
            return false;
        };
        let base = match callee.kind() {
            "identifier" if text(callee, self.source) == "class" => {
                if self.lookup("class").is_some_and(|b| b.import.is_none()) {
                    return false;
                }
                let Some(arguments) = value.child_by_field_name("arguments") else {
                    return false;
                };
                let mut cursor = arguments.walk();
                let found = arguments
                    .named_children(&mut cursor)
                    .find(|a| a.kind() != "string" && self.is_known_class(*a));
                found
            }
            "method_index_expression" => {
                let method = callee
                    .child_by_field_name("method")
                    .map(|m| text(m, self.source));
                let receiver = callee.child_by_field_name("table");
                match (method, receiver) {
                    (Some("extend" | "subclass"), Some(receiver))
                        if self.is_known_class(receiver) =>
                    {
                        Some(receiver)
                    }
                    _ => return false,
                }
            }
            _ => return false,
        };
        let id = self.push_symbol(
            text(var, self.source).to_string(),
            SymbolKind::Class,
            span(var, value),
            None,
        );
        if let Some(base) = base {
            self.push_extends(id, base);
        }
        true
    }

    /// Whether `node` is provably a class or a module: an imported module (or
    /// a field of one), or a class declared in this file.
    fn is_known_class(&self, node: Node) -> bool {
        if self.import_of(node).is_some() {
            return true;
        }
        node.kind() == "identifier" && {
            let name = text(node, self.source);
            self.symbols
                .iter()
                .any(|s| s.name == name && s.parent.is_none() && s.kind == SymbolKind::Class)
        }
    }

    /// The symbol a base expression stands for. A local bound by `require`
    /// names the required module (or the field taken from it); a local alias
    /// of an in-file name names that name; anything else is read as written.
    fn resolve_target(&self, node: Node) -> TargetRef {
        if let Some(import) = self.import_of(node) {
            let name = import.field.clone().unwrap_or_else(|| {
                import
                    .module
                    .rsplit('.')
                    .next()
                    .unwrap_or_default()
                    .to_string()
            });
            return TargetRef {
                name,
                import: Some(import),
            };
        }
        if node.kind() == "identifier" {
            if let Some(alias) = self
                .lookup(text(node, self.source))
                .and_then(|b| b.alias_of.clone())
            {
                return TargetRef {
                    name: alias,
                    import: None,
                };
            }
        }
        TargetRef {
            name: base_name(node, self.source),
            import: None,
        }
    }

    /// An `Extends` (or other) relation to the base `node`, carrying the
    /// import it was reached through as resolution evidence.
    fn push_link(&mut self, from: SymbolId, kind: RelationKind, node: Node) {
        let target = self.resolve_target(node);
        let relation = self.relations.len();
        self.push_relation(from, kind, target.name.clone(), location(node));
        if self.relations.len() == relation {
            return;
        }
        if target.import.is_none() && self.is_nested_class_of_file(node) {
            self.relation_targets.push(RelationTarget {
                relation,
                path: Some(self.path.to_string()),
                kind: Some(SymbolKind::Class),
                ..Default::default()
            });
            return;
        }
        if let Some(import) = target.import {
            let mut segments = import.module.rsplit('.');
            let stem = segments.next().map(str::to_string);
            let directory = segments.next().map(str::to_string);
            self.relation_targets.push(RelationTarget {
                relation,
                module: directory,
                target_module: stem,
                kind: import.field.is_none().then_some(SymbolKind::Module),
                ..Default::default()
            });
        }
    }

    /// Whether `node` (`W.Animal`) names a class this file declared in its
    /// table `W`, so the name is that class, never a namesake elsewhere.
    fn is_nested_class_of_file(&self, node: Node) -> bool {
        if node.kind() != "dot_index_expression" {
            return false;
        }
        let path = flatten_table(node, self.source);
        let Some((outer, name)) = path.rsplit_once('.') else {
            return false;
        };
        self.symbols.iter().any(|s| {
            s.kind == SymbolKind::Class && s.name == name && s.parent.as_deref() == Some(outer)
        })
    }

    /// `self:m()` inside `function T:x()` is qualified by `T`; any other
    /// colon call's receiver has an unknown type, so it is a member call.
    /// `print(…)` or `math.floor(…)` just pushed as `relation`, when the
    /// called name (or the table it is read from) is a standard global this
    /// file never binds: the call is the host's, outside the repository.
    fn push_std_evidence(&mut self, relation: usize, callee: Node) {
        if self.relations.len() <= relation {
            return;
        }
        let global = match callee.kind() {
            "identifier" => Some(callee),
            "dot_index_expression" => callee
                .child_by_field_name("table")
                .filter(|t| t.kind() == "identifier"),
            _ => None,
        };
        if global.is_some_and(|g| self.std_globals.is_std(text(g, self.source))) {
            self.relation_targets.push(RelationTarget {
                relation,
                external: true,
                ..Default::default()
            });
        }
    }

    /// The table `T` whose implicit `self` `node` (`self.x`) is reached
    /// through, inside a colon method `function T:m()`.
    fn self_table_of(&self, node: Node) -> Option<String> {
        if node.kind() != "dot_index_expression" {
            return None;
        }
        self.instance_table(node.child_by_field_name("table")?)
    }

    /// The table an instance name stands for: a local built by
    /// `setmetatable({…}, T)`, or the implicit `self` of `function T:m()`.
    fn instance_table(&self, name: Node) -> Option<String> {
        if name.kind() != "identifier" {
            return None;
        }
        let name = text(name, self.source);
        let binding = self.lookup(name);
        if let Some(class) = binding.and_then(|b| b.instance_of.clone()) {
            return Some(class);
        }
        (name == "self").then(|| self.self_table.clone()).flatten()
    }

    /// The class of this file `setmetatable({…}, T)` (or `{ __index = T }`)
    /// makes `value` an instance of, when `setmetatable` is the global or a
    /// local alias of it (`local setmetatable = setmetatable`).
    fn instance_class(&self, value: Node) -> Option<String> {
        let global = self
            .lookup("setmetatable")
            .is_none_or(|b| b.import.is_none() && b.alias_of.as_deref() == Some("setmetatable"));
        if value.kind() != "function_call" || !global {
            return None;
        }
        let callee = value.child_by_field_name("name")?;
        if callee.kind() != "identifier" || text(callee, self.source) != "setmetatable" {
            return None;
        }
        let arguments = value.child_by_field_name("arguments")?;
        let mut cursor = arguments.walk();
        let first = arguments.named_children(&mut cursor).next()?;
        if first.kind() != "table_constructor" {
            return None;
        }
        let base = self.metatable_base(value, 1)?;
        if base.kind() != "identifier" {
            return None;
        }
        let name = text(base, self.source);
        let binding = self.lookup(name);
        if binding.is_some_and(|b| b.import.is_some() || b.alias_of.is_some()) {
            return None;
        }
        self.symbols
            .iter()
            .any(|s| s.kind == SymbolKind::Class && s.parent.is_none() && s.name == name)
            .then(|| name.to_string())
    }

    /// `setmetatable({ k = v }, T)`: each named key is a field of the class
    /// `T` of this file, unless `T` declares that name already.
    fn push_instance_keys(&mut self, call: Node) {
        let Some(class) = self.instance_class(call) else {
            return;
        };
        let Some(arguments) = call.child_by_field_name("arguments") else {
            return;
        };
        let mut cursor = arguments.walk();
        let Some(table) = arguments.named_children(&mut cursor).next() else {
            return;
        };
        let mut fields = table.walk();
        let keys: Vec<Node> = table
            .named_children(&mut fields)
            .filter(|f| f.kind() == "field")
            .filter_map(|f| f.child_by_field_name("name"))
            .filter(|n| n.kind() == "identifier")
            .collect();
        for key in keys {
            let name = text(key, self.source).to_string();
            let declared = self
                .symbols
                .iter()
                .any(|s| s.name == name && s.parent.as_deref() == Some(class.as_str()));
            if !declared {
                let field = key.parent().unwrap_or(key);
                self.push_symbol(
                    name,
                    SymbolKind::Field,
                    location(field),
                    Some(class.clone()),
                );
            }
        }
    }

    /// The table a call is read from (`Animal` in `Animal.new()` or
    /// `Animal:speak()`, `W.Widget` in `W.Widget.make()`), when it is a
    /// dotted path of names whose first name means this file's table: one
    /// declared at file scope that no local or parameter shadows and no
    /// `require` binds.
    fn push_qualifier_use(&mut self, owner: SymbolId, table: Node) {
        if self.file_table(table).is_some() {
            let path = flatten_table(table, self.source);
            self.qualifier_uses.push((owner, path, location(table)));
        }
    }

    /// Whether `table` is a dotted path of names whose first name means this
    /// file's table: `Some(true)` for a local of the file, `Some(false)` for a
    /// global.
    fn file_table(&self, table: Node) -> Option<bool> {
        let mut root = table;
        while root.kind() == "dot_index_expression" {
            match root.child_by_field_name("table") {
                Some(inner) => root = inner,
                None => return None,
            }
        }
        if root.kind() != "identifier" {
            return None;
        }
        let name = text(root, self.source);
        let innermost = self
            .scopes
            .iter()
            .rposition(|scope| scope.contains_key(name));
        let file_binding = match innermost {
            Some(depth) => self.scopes[depth].get(name),
            None => None,
        };
        // A table local to a file-level `do … end` is the file's too, unless
        // it hides an outer one of the same name.
        if innermost.is_some_and(|depth| {
            depth > 0
                && (file_binding.is_some_and(|b| b.variable)
                    || self.scopes[..depth].iter().any(|s| s.contains_key(name)))
        }) {
            return None;
        }
        if file_binding.is_some_and(|b| b.import.is_some() || b.alias_of.is_some()) {
            return None;
        }
        Some(file_binding.is_some())
    }

    /// `f(…)` where `f` is a local of this file means that local, never a
    /// namesake of another file; `M.f(…)` on a table of this file waits for
    /// `finish`, because `M.f` may be declared further down.
    fn push_local_evidence(&mut self, relation: usize, callee: Node, name: &str) {
        if self.relations.len() <= relation {
            return;
        }
        if callee.kind() == "identifier" {
            if self
                .relation_targets
                .last()
                .is_some_and(|t| t.relation == relation)
            {
                return;
            }
            let path = self.path.to_string();
            let Some(binding) = self.lookup_mut(name) else {
                return;
            };
            if binding.import.is_some() || binding.forwards {
                return;
            }
            if !binding.indexed && !binding.function {
                binding.pending.push(PendingUse::Call(relation));
                return;
            }
            let kind = if binding.function {
                Some(SymbolKind::Function)
            } else {
                binding.variable.then_some(SymbolKind::Variable)
            };
            let qualifier = if binding.variable && binding.parent.is_none() {
                Some(NO_SYMBOL.to_string())
            } else {
                binding.parent.clone()
            };
            self.relation_targets.push(RelationTarget {
                relation,
                qualifier,
                path: Some(path),
                kind,
                ..Default::default()
            });
        } else if let Some(table) = callee.child_by_field_name("table") {
            self.push_member_use(table, name, PendingUse::Call(relation));
        }
    }

    fn push_member_use(&mut self, table: Node, name: &str, site: PendingUse) {
        if let Some(local) = self.file_table(table) {
            self.member_uses.push(MemberUse {
                table: flatten_table(table, self.source),
                name: name.to_string(),
                local,
                site,
            });
        }
    }

    /// `name` (no `local` here) was assigned or declared a function: uses of
    /// a `local name` written before this point mean it.
    fn assigned_function(&mut self, name: &str, parent: Option<String>) {
        let Some(binding) = self.lookup_mut(name) else {
            self.global_functions.insert(name.to_string());
            return;
        };
        binding.function = true;
        binding.parent = parent.clone();
        for site in std::mem::take(&mut binding.pending) {
            self.link_function(name, parent.clone(), site);
        }
    }

    /// Links a use of `name` to the function of that name in this file.
    fn link_function(&mut self, name: &str, parent: Option<String>, site: PendingUse) {
        let relation = match site {
            PendingUse::Call(relation) => relation,
            PendingUse::Value(owner, loc) => {
                let relation = self.relations.len();
                self.push_relation(owner, RelationKind::References, name.to_string(), loc);
                if self.relations.len() == relation {
                    return;
                }
                relation
            }
        };
        self.relation_targets.push(RelationTarget {
            relation,
            qualifier: parent,
            path: Some(self.path.to_string()),
            kind: Some(SymbolKind::Function),
            ..Default::default()
        });
    }

    /// `self.f()` on an instance of `T` (see [`Walker::instance_table`]) is
    /// qualified by `T` when this file declares `f` in `T`, a field holding
    /// a function or a method; otherwise `f` may come from elsewhere.
    fn push_instance_member_evidence(&mut self, relation: usize, callee: Node) {
        if callee.kind() != "dot_index_expression" {
            return;
        }
        let (Some(table), Some(field)) = (
            callee.child_by_field_name("table"),
            callee.child_by_field_name("field"),
        ) else {
            return;
        };
        let Some(class) = self.instance_table(table) else {
            return;
        };
        let name = text(field, self.source);
        let declared = self
            .symbols
            .iter()
            .any(|s| s.name == name && s.parent.as_deref() == Some(class.as_str()));
        if declared {
            self.relation_targets.push(RelationTarget {
                relation,
                qualifier: Some(class),
                ..Default::default()
            });
        }
    }

    /// `a.render(1)` after `local a = require("a")`, or `render(3)` after
    /// `local render = require("b").render`: the call reaches a module a
    /// literal `require` loaded, so the target is declared in that module's
    /// file, never in a namesake elsewhere. Only when no other evidence
    /// already claimed the relation.
    fn push_import_evidence(&mut self, relation: usize, callee: Node, name: &str) {
        if self.relation_targets.iter().any(|t| t.relation == relation) {
            return;
        }
        let import = match callee.kind() {
            "dot_index_expression" | "bracket_index_expression" => member(callee, self.source)
                .and_then(|(table, _, _)| self.import_of(table))
                .filter(|import| import.field.is_none()),
            "identifier" => self.import_of(callee).filter(|import| match &import.field {
                Some(field) => field == name,
                // `Set{…}` after `local Set = require("pl.Set")` calls
                // the class that module is named after.
                None => import.module.rsplit('.').next() == Some(name),
            }),
            _ => None,
        };
        let Some(import) = import else {
            return;
        };
        let mut segments = import.module.rsplit('.');
        let stem = segments.next().map(str::to_string);
        let directory = segments.next().map(str::to_string);
        self.relation_targets.push(RelationTarget {
            relation,
            module: directory,
            target_module: stem,
            ..Default::default()
        });
    }

    fn push_receiver_evidence(&mut self, relation: usize, callee: Node) {
        let qualifier = callee
            .child_by_field_name("table")
            .and_then(|t| self.instance_table(t));
        self.relation_targets.push(RelationTarget {
            relation,
            member: qualifier.is_none(),
            qualifier,
            ..Default::default()
        });
    }

    fn push_extends(&mut self, from: SymbolId, base: Node) {
        self.push_link(from, RelationKind::Extends, base);
    }

    /// `setmetatable(T, { __index = function(_, k) return Base[k] end })`
    /// delegates lookups to `Base` without declaring inheritance: a
    /// `References` relation from `T` to `Base`. A function that computes its
    /// result proves no target and records nothing.
    fn push_delegation(&mut self, var: Node, value: Node) {
        if value.kind() != "function_call"
            || value
                .child_by_field_name("name")
                .is_none_or(|c| c.kind() != "identifier" || text(c, self.source) != "setmetatable")
        {
            return;
        }
        let name = text(var, self.source).to_string();
        let Some(from) = self.symbol_id_of(&name) else {
            return;
        };
        if let Some(table) = self.delegate_table(value) {
            self.push_link(from, RelationKind::References, table);
        }
    }

    fn symbol_id_of(&self, name: &str) -> Option<SymbolId> {
        self.symbols
            .iter()
            .rev()
            .find(|s| s.id != FILE_MODULE && s.parent.is_none() && s.name == name)
            .map(|s| s.id)
    }

    /// The table a functional `__index` of a `setmetatable` call's metatable
    /// reads from, when the function is exactly `return Table[key]` with the
    /// key being its second parameter.
    fn delegate_table<'t>(&self, call: Node<'t>) -> Option<Node<'t>> {
        let arguments = call.child_by_field_name("arguments")?;
        let mut cursor = arguments.walk();
        let metatable = arguments.named_children(&mut cursor).nth(1)?;
        if metatable.kind() != "table_constructor" {
            return None;
        }
        let mut fields = metatable.walk();
        let function = metatable.named_children(&mut fields).find_map(|field| {
            let name = field.child_by_field_name("name")?;
            if text(name, self.source) != "__index" {
                return None;
            }
            field
                .child_by_field_name("value")
                .filter(|v| v.kind() == "function_definition")
        })?;
        let parameters = function.child_by_field_name("parameters")?;
        let mut names = parameters.walk();
        let key = parameters.named_children(&mut names).nth(1)?;
        let body = function.child_by_field_name("body")?;
        let mut statements = body.walk();
        let mut statements = body.named_children(&mut statements);
        let (Some(statement), None) = (statements.next(), statements.next()) else {
            return None;
        };
        if statement.kind() != "return_statement" {
            return None;
        }
        let mut returned = statement.walk();
        let list = statement
            .named_children(&mut returned)
            .find(|n| n.kind() == "expression_list")?;
        let mut items = list.walk();
        let mut items = list.named_children(&mut items);
        let (Some(index), None) = (items.next(), items.next()) else {
            return None;
        };
        if index.kind() != "bracket_index_expression" {
            return None;
        }
        let looked_up = index.child_by_field_name("field")?;
        if looked_up.kind() != "identifier"
            || text(looked_up, self.source) != text(key, self.source)
        {
            return None;
        }
        index
            .child_by_field_name("table")
            .filter(|t| matches!(t.kind(), "identifier" | "dot_index_expression"))
    }

    /// `setmetatable(Cat, { __index = Animal })` as a statement: `Cat` is a
    /// class, extending `Animal` when a base is named.
    fn visit_setmetatable(&mut self, call: Node) {
        if !self.at_file_scope() {
            return;
        }
        let Some(arguments) = call.child_by_field_name("arguments") else {
            return;
        };
        let mut cursor = arguments.walk();
        let Some(first) = arguments.named_children(&mut cursor).next() else {
            return;
        };
        if first.kind() != "identifier" {
            return;
        }
        let name = text(first, self.source).to_string();
        if self.metatable_base(call, 1).is_none() {
            if let (Some(from), Some(table)) = (self.symbol_id_of(&name), self.delegate_table(call))
            {
                self.push_link(from, RelationKind::References, table);
            }
            return;
        }
        let Some(class) = self.promote_to_class(&name) else {
            return;
        };
        if let Some(base) = self.metatable_base(call, 1) {
            self.push_extends(class, base);
        }
    }

    /// The base-class node of a `setmetatable(x, metatable)` call: the
    /// metatable argument itself (`setmetatable(Bird, Animal)`) or the value
    /// of its `__index` field (`{ __index = Animal }`), when that is a name.
    fn metatable_base<'t>(&self, call: Node<'t>, argument: usize) -> Option<Node<'t>> {
        let arguments = call.child_by_field_name("arguments")?;
        let mut cursor = arguments.walk();
        let metatable = arguments.named_children(&mut cursor).nth(argument)?;
        match metatable.kind() {
            "identifier" | "dot_index_expression" => Some(metatable),
            "function_call" if self.required_module(metatable).is_some() => Some(metatable),
            "table_constructor" => {
                let mut fields = metatable.walk();
                let found = metatable.named_children(&mut fields).find_map(|field| {
                    let name = field.child_by_field_name("name")?;
                    if text(name, self.source) != "__index" {
                        return None;
                    }
                    field.child_by_field_name("value").filter(|v| {
                        matches!(v.kind(), "identifier" | "dot_index_expression")
                            || (v.kind() == "function_call" && self.required_module(*v).is_some())
                    })
                });
                found
            }
            _ => None,
        }
    }

    /// A table constructor's fields: in a module table, `name = function …
    /// end` is a method of the table and a literal value is a field; any
    /// other value is visited for calls. A key that is not an identifier is
    /// named by its source: `["api-key"]` by the string, `[10]` and
    /// `[prefix .. "x"]` by the bracketed expression as written, so no value
    /// is invented for a computed key.
    fn visit_table(&mut self, table: Node, module: Option<String>, owner: SymbolId, depth: u32) {
        let mut cursor = table.walk();
        let fields: Vec<Node> = table.named_children(&mut cursor).collect();
        for field in fields {
            if let Some(value) = field.child_by_field_name("value") {
                self.reference_function_value(value, owner);
            }
            let name = field
                .child_by_field_name("name")
                .and_then(|key| self.key_name(key));
            let value = field.child_by_field_name("value");
            match (&module, name, value) {
                (Some(table_name), Some(name), Some(value))
                    if value.kind() == "function_definition" =>
                {
                    let id = self.push_symbol(
                        name.clone(),
                        SymbolKind::Method,
                        location(field),
                        Some(table_name.clone()),
                    );
                    self.details.push(details::function_detail(
                        field,
                        field.start_byte(),
                        value,
                        false,
                        id,
                        self.source,
                    ));
                    self.push_parameters(value, id);
                    self.visit_named_body(value, name, id, depth);
                }
                (Some(table_name), Some(name), Some(value)) if is_literal_value(value) => {
                    self.push_symbol(
                        name,
                        SymbolKind::Field,
                        location(field),
                        Some(table_name.clone()),
                    );
                    self.visit_children(field, owner, depth + 1);
                }
                _ => self.visit_children(field, owner, depth + 1),
            }
        }
    }

    /// Each argument of a call that names a function of this file.
    fn reference_function_values(&mut self, arguments: Node, owner: SymbolId) {
        let mut cursor = arguments.walk();
        let values: Vec<Node> = arguments.named_children(&mut cursor).collect();
        for value in values {
            self.reference_function_value(value, owner);
        }
    }

    /// `value` is a name that stands for a function or class of this file, or
    /// for a member of a module a `require` loaded, also as an operand
    /// (`f or g`, LPeg's `pattern / f`): a `References` relation from `owner`. Any other name (a
    /// parameter, a variable, an unknown name) records nothing.
    fn reference_function_value(&mut self, value: Node, owner: SymbolId) {
        // A loop, so a long `a or b or c` costs heap, never stack.
        let mut pending = vec![value];
        while let Some(value) = pending.pop() {
            match value.kind() {
                "parenthesized_expression" => pending.extend(value.named_child(0)),
                "binary_expression" => {
                    pending.extend(value.child_by_field_name("right"));
                    pending.extend(value.child_by_field_name("left"));
                }
                "identifier" => self.reference_name(value, owner),
                "dot_index_expression" | "bracket_index_expression" => {
                    self.reference_member(value, owner);
                }
                _ => {}
            }
        }
    }

    fn reference_name(&mut self, value: Node, owner: SymbolId) {
        let name = text(value, self.source);
        let site = PendingUse::Value(owner, location(value));
        match self.lookup_mut(name) {
            Some(binding) if binding.function => {
                let parent = binding.parent.clone();
                self.link_function(name, parent, site);
            }
            Some(binding) => {
                if !binding.indexed && binding.import.is_none() {
                    binding.pending.push(site);
                }
                self.push_qualifier_use(owner, value);
            }
            None => {
                self.global_uses
                    .push((owner, name.to_string(), location(value)));
                self.push_qualifier_use(owner, value);
            }
        }
    }

    /// `register(M.f)`: a use of the function `f` of a table of this file, or
    /// of the member `f` of a required module.
    fn reference_member(&mut self, value: Node, owner: SymbolId) {
        let Some((table, leaf, name)) = member(value, self.source) else {
            return;
        };
        if self.import_of(table).is_some_and(|i| i.field.is_none()) {
            let relation = self.relations.len();
            self.push_relation(
                owner,
                RelationKind::References,
                name.clone(),
                location(leaf),
            );
            if self.relations.len() > relation {
                self.push_import_evidence(relation, value, &name);
            }
        } else {
            self.push_member_use(table, &name, PendingUse::Value(owner, location(leaf)));
        }
    }

    /// The symbol name of a table key, or `None` when it names nothing.
    fn key_name(&self, key: Node) -> Option<String> {
        table_key_name(key, self.source)
    }

    fn finish(mut self) -> ParsedFile {
        self.join_points.extend(http_routes::resolve(
            std::mem::take(&mut self.routes),
            &self.symbols,
        ));
        // A qualifier references the class it names only when this file
        // declares that class: `Animal` a file-level class, `W.Widget` the
        // class `Widget` of `W`. The target is that class, never a function
        // or field named like it.
        let classes: HashSet<String> = self
            .symbols
            .iter()
            .filter(|s| s.kind == SymbolKind::Class)
            .map(|s| match &s.parent {
                Some(parent) => format!("{parent}.{}", s.name),
                None => s.name.clone(),
            })
            .collect();
        for (owner, path, loc) in std::mem::take(&mut self.qualifier_uses) {
            if !classes.contains(&path) {
                continue;
            }
            let name = path.rsplit('.').next().unwrap_or(&path);
            let relation = self.relations.len();
            self.push_relation(owner, RelationKind::References, name.to_string(), loc);
            if self.relations.len() > relation {
                self.relation_targets.push(RelationTarget {
                    relation,
                    path: Some(self.path.to_string()),
                    kind: Some(SymbolKind::Class),
                    ..Default::default()
                });
            }
        }
        for (owner, name, loc) in std::mem::take(&mut self.global_uses) {
            if self.global_functions.contains(&name) {
                self.push_relation(owner, RelationKind::References, name, loc);
            }
        }
        self.link_member_uses();
        ParsedFile {
            symbols: self.symbols,
            relations: self.relations,
            relation_targets: self.relation_targets,
            symbol_details: self.details,
            join_points: self.join_points,
            ..Default::default()
        }
    }

    /// Qualifies each use of a member this file declares (`M.f`) by its table.
    /// A value use counts only for a function: other fields are plain data.
    fn link_member_uses(&mut self) {
        let mut members: HashMap<(String, String), bool> = HashMap::new();
        for symbol in &self.symbols {
            if let Some(parent) = &symbol.parent {
                *members
                    .entry((parent.clone(), symbol.name.clone()))
                    .or_default() |= symbol.kind == SymbolKind::Method;
            }
        }
        let mut targets = Vec::new();
        for MemberUse {
            table,
            name,
            local,
            site,
        } in std::mem::take(&mut self.member_uses)
        {
            let key = (table, name);
            let Some(&is_method) = members.get(&key) else {
                continue;
            };
            let (table, name) = key;
            let relation = match site {
                PendingUse::Call(relation) => relation,
                PendingUse::Value(owner, loc) if is_method => {
                    let relation = self.relations.len();
                    self.push_relation(owner, RelationKind::References, name, loc);
                    if self.relations.len() == relation {
                        continue;
                    }
                    relation
                }
                PendingUse::Value(..) => continue,
            };
            targets.push(RelationTarget {
                relation,
                qualifier: Some(table),
                path: local.then(|| self.path.to_string()),
                ..Default::default()
            });
        }
        // Naming the table proves more than the "some receiver" evidence a
        // colon call got when it was read.
        let proven: HashSet<usize> = targets.iter().map(|t| t.relation).collect();
        self.relation_targets
            .retain(|t| !proven.contains(&t.relation));
        self.relation_targets.extend(targets);
    }

    /// `dofile("p")` (runs the file) or `loadfile("p")` (compiles it, runs
    /// nothing) with a literal path, when the callee is that bare global.
    /// Both take their path relative to the process working directory, which
    /// the source cannot prove: not the repository root, not this file's
    /// directory. The path is kept exactly as written and never resolved.
    fn file_loader(&self, callee: Node, name: &str, call: Node) -> Option<(RelationKind, String)> {
        if callee.kind() != "identifier" || self.lookup(name).is_some() {
            return None;
        }
        let kind = match name {
            "dofile" => RelationKind::Imports,
            "loadfile" => RelationKind::References,
            _ => return None,
        };
        let path = require_argument(call, self.source).filter(|p| !p.is_empty())?;
        Some((kind, path))
    }

    /// `require("a.b.c")` loads `a/b/c.lua`: an `Imports` relation to the
    /// `Module` symbol named `c` of a file under a `b` path segment. A
    /// package's `a/b/init.lua` is named `b` (see [`module_name_for`]), so
    /// `require("a.b")` matches it the same way.
    ///
    /// Returns whether the relation is named exactly like `module_path`
    /// (a single-segment path), so the caller's plain name relation would
    /// only duplicate it.
    fn push_module_import(&mut self, owner: SymbolId, module_path: &str, loc: Location) -> bool {
        let segments: Vec<&str> = module_path.split('.').collect();
        let Some(name) = segments.last().filter(|n| !n.is_empty()) else {
            return false;
        };
        if segments.iter().any(|s| s.is_empty() || s.contains('/')) {
            return false;
        }
        let module = segments
            .len()
            .checked_sub(2)
            .and_then(|i| segments.get(i))
            .map(|m| m.to_string());
        let relation = self.relations.len();
        self.push_relation(owner, RelationKind::Imports, name.to_string(), loc);
        self.relation_targets.push(RelationTarget {
            relation,
            module,
            kind: Some(SymbolKind::Module),
            ..Default::default()
        });
        segments.len() == 1
    }
}

fn is_literal_value(node: Node) -> bool {
    matches!(node.kind(), "number" | "string" | "true" | "false" | "nil")
        || (node.kind() == "unary_expression"
            && node
                .child_by_field_name("operand")
                .is_some_and(|operand| operand.kind() == "number"))
}

/// Qualifies a call to a local that has no symbol. A keyword names no
/// function, so the call matches nothing instead of an outer namesake.
const NO_SYMBOL: &str = "function";

/// The file-level module symbol: the walker pushes it first.
const FILE_MODULE: SymbolId = 0;

/// `start`'s first line through `end`'s last: `x = function … end` spans
/// its target and its body.
fn span(start: Node, end: Node) -> Location {
    let mut loc = location(start);
    loc.end_line = Some(end.end_position().row as u32 + 1);
    loc.byte_len = end.end_byte().saturating_sub(start.start_byte()) as u32;
    loc
}

/// A target that names something (`M`, `M.sub`), not an indexed slot
/// (`t[#t + 1]`).
fn is_name_target(node: Node) -> bool {
    matches!(node.kind(), "identifier" | "dot_index_expression")
}

/// Extracts `(name, enclosing_table_name, is_method_call_syntax)` from an
/// assignment/declaration target: a plain `identifier`, a dotted
/// `table.field` (`dot_index_expression`), or a colon `table:method`
/// (`method_index_expression`). The enclosing table's own name is flattened
/// through nested dots (`Foo.Bar.baz` → parent `"Foo.Bar"`, name `"baz"`).
fn target_name(node: Node, source: &str) -> (String, Option<String>, bool) {
    match node.kind() {
        "identifier" => (text(node, source).to_string(), None, false),
        "dot_index_expression" => {
            let field_name = node
                .child_by_field_name("field")
                .map(|n| text(n, source).to_string())
                .unwrap_or_default();
            let table_name = node
                .child_by_field_name("table")
                .map(|n| flatten_table(n, source));
            (field_name, table_name, false)
        }
        "method_index_expression" => {
            let method_name = node
                .child_by_field_name("method")
                .map(|n| text(n, source).to_string())
                .unwrap_or_default();
            let table_name = node
                .child_by_field_name("table")
                .map(|n| flatten_table(n, source));
            (method_name, table_name, true)
        }
        // `T["f"]` names the member `f` of `T`; a computed `T[k]` is named
        // `[k]`, as the same key in a table constructor is.
        "bracket_index_expression" => {
            let name = node
                .child_by_field_name("field")
                .and_then(|key| table_key_name(key, source));
            let table = node.child_by_field_name("table");
            match (name, table) {
                (Some(name), Some(table)) => (name, Some(flatten_table(table, source)), false),
                _ => (text(node, source).to_string(), None, false),
            }
        }
        _ => (text(node, source).to_string(), None, false),
    }
}

/// `T.f` or `T["f"]`: the table, the node naming the member, and its name.
/// `None` for a computed key, which names no member.
fn member<'t>(node: Node<'t>, source: &str) -> Option<(Node<'t>, Node<'t>, String)> {
    let field = node.child_by_field_name("field")?;
    let named = match node.kind() {
        "dot_index_expression" => true,
        "bracket_index_expression" => field.kind() == "string",
        _ => false,
    };
    if !named {
        return None;
    }
    let name = table_key_name(field, source)?;
    Some((node.child_by_field_name("table")?, field, name))
}

/// Whether `value` is `name` itself or a member called `name`, possibly behind
/// `and`/`or` (`table.unpack or unpack`).
fn names_member(value: Node, name: &str, source: &str) -> bool {
    let mut pending = vec![value];
    while let Some(value) = pending.pop() {
        let found = match value.kind() {
            "identifier" => text(value, source) == name,
            "binary_expression" => {
                pending.extend(value.child_by_field_name("left"));
                pending.extend(value.child_by_field_name("right"));
                false
            }
            _ => member(value, source).is_some_and(|(_, _, field)| field == name),
        };
        if found {
            return true;
        }
    }
    false
}

/// The callee's own name node for a `function_call` — never the whole
/// callee expression, whose start position is shared with any nested call
/// it's chained from. See [`target_name`] for the general table/method-name
/// shape; this only needs the specific leaf node the name text came from.
fn call_target_name<'a>(node: Node<'a>, source: &str) -> (String, Node<'a>) {
    match node.kind() {
        "dot_index_expression" => match node.child_by_field_name("field") {
            Some(field) => (text(field, source).to_string(), field),
            None => (text(node, source).to_string(), node),
        },
        "method_index_expression" => match node.child_by_field_name("method") {
            Some(method) => (text(method, source).to_string(), method),
            None => (text(node, source).to_string(), node),
        },
        "identifier" => (text(node, source).to_string(), node),
        // `f(a)(b)`, `t[k]()`: the callee is computed and names nothing.
        _ => match member(node, source) {
            Some((_, leaf, name)) => (name, leaf),
            None => (String::new(), node),
        },
    }
}

fn flatten_table(node: Node, source: &str) -> String {
    match node.kind() {
        "dot_index_expression" => {
            let table = node
                .child_by_field_name("table")
                .map(|n| flatten_table(n, source))
                .unwrap_or_default();
            let field = node
                .child_by_field_name("field")
                .map(|n| text(n, source))
                .unwrap_or_default();
            if table.is_empty() {
                field.to_string()
            } else {
                format!("{table}.{field}")
            }
        }
        _ => text(node, source).to_string(),
    }
}

/// The last segment of a base-class expression: `Animal` for both
/// `Animal` and `zoo.Animal`.
fn base_name(node: Node, source: &str) -> String {
    text(node, source)
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_string()
}

/// `require('module_name')`'s argument (also the path literal of `dofile` and
/// `loadfile`): the literal module name, or `None`
/// for a non-literal argument (`require(computedName())`) — nothing static
/// to record in that case.
fn require_argument(call_node: Node, source: &str) -> Option<String> {
    let arguments = call_node.child_by_field_name("arguments")?;
    let mut cursor = arguments.walk();
    let first = arguments.named_children(&mut cursor).next()?;
    if first.kind() != "string" {
        return None;
    }
    first
        .child_by_field_name("content")
        .map(|n| text(n, source).to_string())
}

/// Shared spelling of indexed table keys for parsing and token boundaries.
fn table_key_name(key: Node, source: &str) -> Option<String> {
    let name = match key.kind() {
        "identifier" => text(key, source).to_string(),
        "string" => text(key.child_by_field_name("content")?, source).to_string(),
        _ => format!(
            "[{}]",
            text(key, source)
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        ),
    };
    (!name.is_empty()).then_some(name)
}
