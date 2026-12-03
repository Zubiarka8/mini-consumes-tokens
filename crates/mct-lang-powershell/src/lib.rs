//! `LanguageParser` implementation for PowerShell, via
//! `tree-sitter-powershell`.
//!
//! Node/field names below (`function_statement`, `function_name`, `command`,
//! `command_name`, `assignment_expression`, etc.) come from inspecting
//! `tree-sitter-powershell` 0.26's actual parse trees
//! (`tree_sitter::Node::to_sexp` plus a field-aware dump), not from grammar
//! docs — expression statements in this grammar are wrapped in a long,
//! undocumented chain of precedence nodes (`logical_expression` →
//! `bitwise_expression` → ... → `unary_expression`) between a `pipeline` and
//! the leaf it actually contains, which this walker deliberately never
//! names: it dispatches purely on `Node::kind()` and falls through every
//! unrecognized wrapper via the same generic recursion, so it doesn't have
//! to enumerate that chain.
//!
//! Deliberate scope, matching what static AST analysis of a script can
//! actually know without executing it:
//! - Every `command` invocation is recorded as a `Calls` relation to its
//!   literal command name — a function defined elsewhere in the repo or an
//!   external cmdlet/executable alike — same "unresolved external name"
//!   precedent every other language plugin in this workspace follows.
//! - Dot-sourcing (`. .\lib.ps1`) and `Import-Module <name>` become
//!   `Imports` when the target is a literal argument. A computed target
//!   (`Import-Module (Join-Path $PSScriptRoot 'X.psm1')`,
//!   `. "$PSScriptRoot/lib.ps1"`) is not evaluated and records no import.
//! - Only *top-level* `$var = ...` assignments become `Variable` symbols —
//!   one assigned inside a function or class body is almost always local
//!   scratch state and would just add noise, and `$x.Name = ...` or
//!   `$x[0] = ...` changes an existing value rather than declaring `x`.
//!   A variable's scope prefix
//!   (`$script:x`, `$global:x`, ...) is stripped from the recorded name.
//! - A `class` is a `Class`, its properties `Field`s and its methods
//!   (constructors included, named after the class) `Method`s; an `enum` is
//!   an `Enum` whose members are `Field`s. A method owns the commands its
//!   body runs. A command invocation names a function, cmdlet or executable,
//!   never a method, so its target must be a `Function`. `[T]::new(…)` and
//!   `New-Object T` construct a class: `calls T`, whose target must be a
//!   `Class` (a dotted or generic `T` is a .NET type, and gives none). A
//!   class's first base is `Extends` unless it is named like an interface
//!   (`IFoo`), as in C#; the rest are `Implements`.

use mct_core::{
    LanguageParser, Location, ParseError, ParsedFile, RelationKind, RelationTarget, SourceFile,
    SymbolDetail, SymbolId, SymbolKind, SymbolRecord, SymbolRelation, MAX_TRAVERSAL_DEPTH,
};
use mct_tree_sitter::{find_child, first_error, location, module_location};
use tree_sitter::{Node, Parser};

mod details;
mod http_routes;
mod literals;
mod locals;
mod tokens;

pub use tokens::PowerShellTokenSource;

pub struct PowerShellParser;

impl LanguageParser for PowerShellParser {
    fn language_id(&self) -> &'static str {
        "powershell"
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        &["ps1", "psm1"]
    }

    fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError> {
        let mut parser = Parser::new();
        #[allow(clippy::expect_used)]
        // SAFETY: `tree_sitter_powershell::LANGUAGE` is a statically linked
        // grammar compiled into this binary; `set_language` only fails on an
        // ABI mismatch between the grammar and this `tree-sitter` version,
        // which Cargo.lock pins at build time — it never depends on the
        // content of an indexed repo.
        parser
            .set_language(&tree_sitter_powershell::LANGUAGE.into())
            .expect("tree-sitter-powershell grammar is statically valid");

        let mut tree = parser
            .parse(&file.contents, None)
            .ok_or_else(|| ParseError::Syntax {
                path: file.relative_path.clone(),
                line: 1,
                message: "tree-sitter produced no parse tree".to_string(),
            })?;

        if tree.root_node().has_error() {
            let mut normalized = file.contents.as_bytes().to_vec();
            let commas = normalize_identifier_comma_arguments(
                tree.root_node(),
                &file.contents,
                &mut normalized,
                0,
            );
            let params = terminate_param_blocks(tree.root_node(), &mut normalized, 0);
            let lists = join_spaced_comma_lists(tree.root_node(), &mut normalized, 0);
            if commas || params || lists {
                if let Some(reparsed) = parser.parse(&normalized, None) {
                    if !reparsed.root_node().has_error() {
                        tree = reparsed;
                    }
                }
            }
        }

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
        let mut walker = Walker::new(&file.contents, &file.relative_path);
        let module_id = walker.push_symbol(
            module_name.clone(),
            SymbolKind::Module,
            module_location(root),
            None,
        );
        walker.visit_children(root, module_id, &module_name, module_id, 0);
        let mut parsed = walker.finish();
        parsed.literals = literals::collect(root, &file.contents);
        Ok(parsed)
    }
}

/// Repair only the pinned grammar's missing separator between bare identifiers
/// in command arguments. PowerShell permits comma lists for cmdlets and literal
/// commas for native commands. A full reparse must accept the entire file.
/// One-byte substitutions preserve locations; extraction reads original text.
fn normalize_identifier_comma_arguments(
    node: Node,
    source: &str,
    normalized: &mut [u8],
    depth: u32,
) -> bool {
    if depth >= MAX_TRAVERSAL_DEPTH {
        return false;
    }
    let mut changed = false;
    let mut cursor = node.walk();
    let children: Vec<_> = node.children(&mut cursor).collect();
    if node.kind() == "command_elements" {
        for group in children.windows(3) {
            let [previous, separator, next] = group else {
                continue;
            };
            if previous.kind() != "generic_token"
                || separator.kind() != "command_argument_sep"
                || next.kind() != "generic_token"
                || separator.start_byte() != separator.end_byte()
                || previous.end_byte() != separator.start_byte()
                || next.start_byte() != separator.end_byte()
                || separator.child_count() != 1
                || !separator
                    .child(0)
                    .is_some_and(|child| child.is_missing() && child.kind() == " ")
            {
                continue;
            }
            let before = text(*previous, source).trim_start_matches(',');
            let after = text(*next, source);
            if simple_identifier(before) && after.strip_prefix(',').is_some_and(simple_identifier) {
                if let Some(byte) = normalized.get_mut(next.start_byte()) {
                    *byte = b'_';
                    changed = true;
                }
            }
        }
    }
    for child in children {
        changed |= normalize_identifier_comma_arguments(child, source, normalized, depth + 1);
    }
    changed
}

/// Repair only the pinned grammar's rejection of a statement that follows a
/// `param(...)` block on the same line (`function F { param($a) $a + 1 }`),
/// which PowerShell accepts: the grammar leaves the block in an `ERROR` node.
/// The blank after the block becomes `;`, a one-byte substitution that keeps
/// every location. A full reparse must accept the entire file.
fn terminate_param_blocks(node: Node, normalized: &mut [u8], depth: u32) -> bool {
    if depth >= MAX_TRAVERSAL_DEPTH {
        return false;
    }
    let mut changed = false;
    if node.kind() == "param_block" && node.parent().is_some_and(|p| p.kind() == "ERROR") {
        if let Some(byte) = normalized.get_mut(node.end_byte()) {
            if matches!(*byte, b' ' | b'\t') {
                *byte = b';';
                changed = true;
            }
        }
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        changed |= terminate_param_blocks(child, normalized, depth + 1);
    }
    changed
}

/// Repair only the pinned grammar's rejection of a bare-word argument list
/// with a blank after the comma (`Remove-Item a, b -Force`), which PowerShell
/// accepts as one array argument. On every line an `ERROR` node starts on, each
/// `word, word` comma and blank become `_`, so the list reads as one word,
/// and two one-byte substitutions keep every location. The arguments are not
/// extracted, and symbols read the original text. A full reparse must accept
/// the entire file.
fn join_spaced_comma_lists(node: Node, normalized: &mut [u8], depth: u32) -> bool {
    if depth >= MAX_TRAVERSAL_DEPTH {
        return false;
    }
    let mut changed = false;
    if node.kind() == "ERROR" {
        let start = node.start_byte().min(normalized.len());
        let line_start = normalized[..start]
            .iter()
            .rposition(|&b| b == b'\n')
            .map_or(0, |n| n + 1);
        let line_end = normalized[start..]
            .iter()
            .position(|&b| b == b'\n')
            .map_or(normalized.len(), |n| start + n);
        for at in line_start..line_end.saturating_sub(2) {
            let word = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b':' | b'-' | b'.');
            if normalized[at + 1] == b','
                && normalized[at + 2] == b' '
                && word(normalized[at])
                && normalized.get(at + 3).is_some_and(|&b| word(b))
            {
                normalized[at + 1] = b'_';
                normalized[at + 2] = b'_';
                changed = true;
            }
        }
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        changed |= join_spaced_comma_lists(child, normalized, depth + 1);
    }
    changed
}

/// `IFoo`: an `I`, an upper-case letter, then a lower-case one — the .NET
/// naming convention for interfaces (`IO` or `ID` alone don't match).
fn looks_like_interface(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next() == Some('I')
        && chars.next().is_some_and(char::is_uppercase)
        && chars.next().is_some_and(char::is_lowercase)
}

fn simple_identifier(value: &str) -> bool {
    let mut bytes = value.bytes();
    bytes
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn module_name_for(relative_path: &str) -> String {
    mct_tree_sitter::module_name(relative_path, &[".psm1", ".ps1"])
}

fn text<'a>(node: Node, source: &'a str) -> &'a str {
    node.utf8_text(source.as_bytes()).unwrap_or_default()
}

fn find_descendant<'a>(node: Node<'a>, kind: &str) -> Option<Node<'a>> {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == kind {
            return Some(child);
        }
        if let Some(found) = find_descendant(child, kind) {
            return Some(found);
        }
    }
    None
}

/// Whether `var` sits under a `member_access` or `element_access` within the
/// assignment target `lhs`: `$x.Name = …` and `$x[0] = …` change a value of
/// `x` rather than assign `x` itself.
fn is_member_or_element_target(lhs: Node, var: Node) -> bool {
    let mut node = var.parent();
    while let Some(current) = node {
        if current.id() == lhs.id() {
            return false;
        }
        if matches!(current.kind(), "member_access" | "element_access") {
            return true;
        }
        node = current.parent();
    }
    false
}

/// `$Global:Foo` / `$script:Baz` / plain `$Foo` → `"Foo"`/`"Baz"`/`"Foo"` —
/// strips the sigil and a recognized scope prefix so the same variable
/// referenced with or without an explicit scope indexes under one name.
fn clean_variable_name(raw: &str) -> String {
    let without_sigil = raw.strip_prefix('$').unwrap_or(raw);
    if let Some((scope, rest)) = without_sigil.split_once(':') {
        let known_scope = matches!(
            scope.to_ascii_lowercase().as_str(),
            "global" | "script" | "local" | "private" | "using" | "env"
        );
        if known_scope && !rest.is_empty() {
            return rest.to_string();
        }
    }
    without_sigil.to_string()
}

/// Built-in cmdlets of the Management, Utility and Core modules a call can
/// name, lowercased and sorted for `binary_search`.
const CMDLETS: &[&str] = &[
    "add-content",
    "add-member",
    "add-type",
    "clear-content",
    "clear-host",
    "clear-item",
    "compare-object",
    "compress-archive",
    "convertfrom-csv",
    "convertfrom-json",
    "convertfrom-stringdata",
    "convertto-csv",
    "convertto-html",
    "convertto-json",
    "convertto-xml",
    "copy-item",
    "copy-itemproperty",
    "enter-pssession",
    "exit-pssession",
    "expand-archive",
    "export-clixml",
    "export-csv",
    "export-modulemember",
    "foreach-object",
    "format-list",
    "format-table",
    "format-wide",
    "get-alias",
    "get-childitem",
    "get-command",
    "get-content",
    "get-culture",
    "get-date",
    "get-help",
    "get-history",
    "get-item",
    "get-itemproperty",
    "get-location",
    "get-member",
    "get-module",
    "get-process",
    "get-random",
    "get-service",
    "get-unique",
    "get-variable",
    "group-object",
    "import-clixml",
    "import-csv",
    "import-module",
    "import-powershelldatafile",
    "invoke-command",
    "invoke-expression",
    "invoke-item",
    "invoke-restmethod",
    "invoke-webrequest",
    "join-path",
    "measure-command",
    "measure-object",
    "move-item",
    "new-guid",
    "new-item",
    "new-object",
    "new-timespan",
    "new-variable",
    "out-file",
    "out-host",
    "out-null",
    "out-string",
    "pop-location",
    "push-location",
    "read-host",
    "remove-item",
    "remove-itemproperty",
    "remove-variable",
    "rename-item",
    "resolve-path",
    "select-object",
    "select-string",
    "set-alias",
    "set-content",
    "set-item",
    "set-itemproperty",
    "set-location",
    "set-strictmode",
    "set-variable",
    "sort-object",
    "split-path",
    "start-process",
    "start-service",
    "start-sleep",
    "stop-process",
    "stop-service",
    "tee-object",
    "test-connection",
    "test-path",
    "wait-process",
    "where-object",
    "write-debug",
    "write-error",
    "write-host",
    "write-information",
    "write-output",
    "write-progress",
    "write-verbose",
    "write-warning",
];

#[derive(Default)]
struct Walker<'a> {
    source: &'a str,
    symbols: Vec<SymbolRecord>,
    relations: Vec<SymbolRelation>,
    relation_targets: Vec<RelationTarget>,
    details: Vec<SymbolDetail>,
    /// This file's repository-relative path, the base of relative sources.
    path: &'a str,
    next_id: SymbolId,
    /// Each `[T]` type literal of one plain name, but `[T]::new()`'s: its
    /// owner, `T` and where. `finish` keeps those naming one class or enum
    /// of this file.
    type_uses: Vec<(SymbolId, String, Location)>,
    /// HTTP endpoints this script calls (see `http_routes`).
    join_points: Vec<mct_core::JoinPoint>,
}

impl<'a> Walker<'a> {
    fn new(source: &'a str, path: &'a str) -> Self {
        Self {
            source,
            path,
            ..Self::default()
        }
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

    /// `owner` is the innermost enclosing function (calls/imports attach to
    /// it); `scope_name` is that function's name, or the file's module name
    /// at top level, used as `parent` for symbols declared directly here;
    /// `module_id` is this file's own module symbol id, used to tell
    /// top-level statements apart from ones nested inside a function body.
    fn visit_children(
        &mut self,
        node: Node,
        owner: SymbolId,
        scope_name: &str,
        module_id: SymbolId,
        depth: u32,
    ) {
        mct_tree_sitter::for_each_child(node, |child| {
            self.visit(child, owner, scope_name, module_id, depth + 1);
        });
    }

    fn visit(
        &mut self,
        node: Node,
        owner: SymbolId,
        scope_name: &str,
        module_id: SymbolId,
        depth: u32,
    ) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            return;
        }
        match node.kind() {
            "function_statement" => {
                let Some(name_node) = find_child(node, "function_name") else {
                    return;
                };
                let name = text(name_node, self.source).to_string();
                let id = self.push_symbol(
                    name.clone(),
                    SymbolKind::Function,
                    location(node),
                    Some(scope_name.to_string()),
                );
                self.details
                    .push(details::function_detail(node, id, self.source));
                // The whole block: a plain statement list or a
                // `begin`/`process`/`end` named block list, plus `param()`.
                let parameters: Vec<Node> = locals::parameter_list(node).into_iter().collect();
                mct_tree_sitter::push_parameters(
                    &mut self.symbols,
                    &mut self.next_id,
                    &self.details,
                    &parameters,
                    self.source,
                    id,
                );
                if let Some(block) = find_child(node, "script_block") {
                    self.push_locals(node, block, &name);
                    self.visit_children(block, id, &name, module_id, depth + 1);
                }
            }
            "class_statement" => self.visit_class(node, scope_name, module_id, depth),
            "enum_statement" => self.visit_enum(node, scope_name),
            "assignment_expression" => {
                // Inside a class the owner is the class or a method, so an
                // assignment there is a property value or a method local.
                if owner == module_id {
                    if let Some((lhs, var_node)) = find_child(node, "left_assignment_expression")
                        .and_then(|lhs| Some((lhs, find_descendant(lhs, "variable")?)))
                        .filter(|(lhs, var_node)| !is_member_or_element_target(*lhs, *var_node))
                    {
                        let name = clean_variable_name(text(var_node, self.source));
                        if !name.is_empty() {
                            let id = self.push_symbol(
                                name,
                                SymbolKind::Variable,
                                location(var_node),
                                Some(scope_name.to_string()),
                            );
                            self.details
                                .push(details::variable_detail(lhs, id, self.source));
                        }
                    }
                }
                // Recurse to catch calls hiding in the assigned value
                // (`$x = Get-Something arg`); re-visiting the already
                // consumed left-hand side just bottoms out on a leaf
                // `variable` node with no children.
                self.visit_children(node, owner, scope_name, module_id, depth + 1);
            }
            "command" => {
                if let Some(name_field) = node.child_by_field_name("command_name") {
                    if let Some((cmd_text, name_node)) =
                        command_literal_name(name_field, self.source)
                    {
                        if cmd_text.eq_ignore_ascii_case("Invoke-RestMethod")
                            || cmd_text.eq_ignore_ascii_case("Invoke-WebRequest")
                        {
                            self.join_points.extend(http_routes::request_use(
                                node,
                                owner,
                                self.source,
                            ));
                        }
                        let is_dot_source = find_child(node, "command_invokation_operator")
                            .map(|op| text(op, self.source) == ".")
                            .unwrap_or(false);
                        if is_dot_source {
                            self.push_file_import(owner, &cmd_text, location(name_node));
                            self.push_relation(
                                owner,
                                RelationKind::Imports,
                                cmd_text,
                                location(name_node),
                            );
                        } else if cmd_text.eq_ignore_ascii_case("Import-Module") {
                            for module in first_command_argument_texts(node, self.source) {
                                self.push_file_import(owner, &module, location(node));
                                self.push_relation(
                                    owner,
                                    RelationKind::Imports,
                                    module,
                                    location(node),
                                );
                            }
                        } else {
                            if cmd_text.eq_ignore_ascii_case("Export-ModuleMember") {
                                // An exported function is the module's public
                                // API: a use, though no caller is in the repo.
                                for (name, at) in exported_functions(node, self.source) {
                                    self.push_relation(
                                        owner,
                                        RelationKind::References,
                                        name,
                                        location(at),
                                    );
                                }
                            }
                            if cmd_text.eq_ignore_ascii_case("New-Object") {
                                if let Some(class) = new_object_class(node, self.source) {
                                    self.push_construction(owner, class);
                                }
                            }
                            let relation = self.relations.len();
                            self.push_relation(
                                owner,
                                RelationKind::Calls,
                                cmd_text,
                                location(name_node),
                            );
                            self.relation_targets.push(RelationTarget {
                                relation,
                                kind: Some(SymbolKind::Function),
                                ..Default::default()
                            });
                        }
                    }
                }
                // Arguments can hide a `$(...)` subexpression containing
                // further commands/calls — recurse into everything so those
                // are still picked up.
                self.visit_children(node, owner, scope_name, module_id, depth + 1);
            }
            "type_literal" => {
                let constructs = node
                    .parent()
                    .and_then(|p| static_new_class(p, self.source))
                    .is_some();
                if let (false, Some(name)) = (constructs, plain_type_name(node, self.source)) {
                    self.type_uses.push((
                        owner,
                        text(name, self.source).to_string(),
                        location(name),
                    ));
                }
            }
            "invokation_expression" => {
                if let Some(class) = static_new_class(node, self.source) {
                    self.push_construction(owner, class);
                }
                self.visit_children(node, owner, scope_name, module_id, depth + 1);
            }
            _ => self.visit_children(node, owner, scope_name, module_id, depth + 1),
        }
    }

    /// `calls` the class `name_node` names, which only a `Class` can answer.
    fn push_construction(&mut self, owner: SymbolId, name_node: Node) {
        let relation = self.relations.len();
        self.push_relation(
            owner,
            RelationKind::Calls,
            text(name_node, self.source).to_string(),
            location(name_node),
        );
        self.relation_targets.push(RelationTarget {
            relation,
            kind: Some(SymbolKind::Class),
            ..Default::default()
        });
    }

    /// `class Name : Base, IFoo { … }`: the first `simple_name` is the
    /// class's own name, the rest its bases. A property initializer runs as
    /// the class; a method body as the method.
    fn visit_class(&mut self, node: Node, scope_name: &str, module_id: SymbolId, depth: u32) {
        let Some(name_node) = find_child(node, "simple_name") else {
            return;
        };
        let class_name = text(name_node, self.source).to_string();
        let class_id = self.push_symbol(
            class_name.clone(),
            SymbolKind::Class,
            location(node),
            Some(scope_name.to_string()),
        );
        self.details
            .push(details::header_detail(node, class_id, self.source));
        self.push_bases(node, name_node, class_id);
        mct_tree_sitter::for_each_child(node, |member| match member.kind() {
            "class_property_definition" => {
                let Some(variable) = find_child(member, "variable") else {
                    return;
                };
                let name = clean_variable_name(text(variable, self.source));
                if name.is_empty() {
                    return;
                }
                let id = self.push_symbol(
                    name,
                    SymbolKind::Field,
                    location(member),
                    Some(class_name.clone()),
                );
                self.details
                    .push(details::property_detail(member, variable, id, self.source));
                self.visit_children(member, class_id, &class_name, module_id, depth + 1);
            }
            "class_method_definition" => {
                let Some(method_name) = find_child(member, "simple_name") else {
                    return;
                };
                let name = text(method_name, self.source).to_string();
                let id = self.push_symbol(
                    name.clone(),
                    SymbolKind::Method,
                    location(member),
                    Some(class_name.clone()),
                );
                self.details
                    .push(details::method_detail(member, id, self.source));
                // The return and parameter types are the method's too.
                mct_tree_sitter::for_each_child(member, |part| {
                    if part.kind() != "script_block" {
                        self.visit(part, id, &name, module_id, depth + 1);
                    }
                });
                if let Some(block) = find_child(member, "script_block") {
                    self.visit_children(block, id, &name, module_id, depth + 1);
                }
            }
            _ => {}
        });
    }

    /// The base list after the class's name: the base class first, then
    /// interfaces. As in C#, a first base named like an interface (`IFoo`)
    /// is one. A script declares no interface, so an `extends` target must
    /// be a `Class` and an `implements` one an `Interface`.
    fn push_bases(&mut self, node: Node, name_node: Node, class_id: SymbolId) {
        let mut cursor = node.walk();
        let bases: Vec<Node> = node
            .named_children(&mut cursor)
            .filter(|c| c.kind() == "simple_name" && c.id() != name_node.id())
            .collect();
        for (i, base) in bases.into_iter().enumerate() {
            let name = text(base, self.source).trim().to_string();
            if name.is_empty() {
                continue;
            }
            let (kind, target) = if i == 0 && !looks_like_interface(&name) {
                (RelationKind::Extends, SymbolKind::Class)
            } else {
                (RelationKind::Implements, SymbolKind::Interface)
            };
            let relation = self.relations.len();
            self.push_relation(class_id, kind, name, location(base));
            self.relation_targets.push(RelationTarget {
                relation,
                kind: Some(target),
                ..Default::default()
            });
        }
    }

    /// `enum Name { A; B = 2 }`: each `enum_member` is a field of the enum.
    fn visit_enum(&mut self, node: Node, scope_name: &str) {
        let Some(name_node) = find_child(node, "simple_name") else {
            return;
        };
        let enum_name = text(name_node, self.source).to_string();
        let enum_id = self.push_symbol(
            enum_name.clone(),
            SymbolKind::Enum,
            location(node),
            Some(scope_name.to_string()),
        );
        self.details
            .push(details::header_detail(node, enum_id, self.source));
        mct_tree_sitter::for_each_child(node, |member| {
            if member.kind() != "enum_member" {
                return;
            }
            let Some(member_name) = find_child(member, "simple_name") else {
                return;
            };
            let id = self.push_symbol(
                text(member_name, self.source).to_string(),
                SymbolKind::Field,
                location(member),
                Some(enum_name.clone()),
            );
            self.details
                .push(details::member_detail(member, id, self.source));
        });
    }

    fn finish(mut self) -> ParsedFile {
        // A call of a built-in cmdlet the file does not redefine as a
        // function can only reach PowerShell's own, never another script's
        // function of that name. PowerShell names ignore case.
        let defined: Vec<String> = self
            .symbols
            .iter()
            .filter(|s| s.kind == SymbolKind::Function)
            .map(|s| s.name.to_ascii_lowercase())
            .collect();
        for target in &mut self.relation_targets {
            let relation = &self.relations[target.relation];
            if relation.kind != RelationKind::Calls || target.kind != Some(SymbolKind::Function) {
                continue;
            }
            let name = relation.to_name.to_ascii_lowercase();
            if CMDLETS.binary_search(&name.as_str()).is_ok() && !defined.contains(&name) {
                target.external = true;
            }
        }
        // A script class is visible in another file only through `using
        // module`, so a `[T]` reaches a class or enum of this file or none.
        // PowerShell type names ignore case.
        // The target is that type, never a method or field named like it.
        let types: Vec<(String, SymbolKind)> = self
            .symbols
            .iter()
            .filter(|s| matches!(s.kind, SymbolKind::Class | SymbolKind::Enum))
            .map(|s| (s.name.clone(), s.kind))
            .collect();
        for (owner, name, loc) in std::mem::take(&mut self.type_uses) {
            let mut declared = types.iter().filter(|(t, _)| t.eq_ignore_ascii_case(&name));
            let (Some((declared, kind)), None) = (declared.next(), declared.next()) else {
                continue;
            };
            let relation = self.relations.len();
            self.push_relation(owner, RelationKind::References, declared.clone(), loc);
            self.relation_targets.push(RelationTarget {
                relation,
                path: Some(self.path.to_string()),
                kind: Some(*kind),
                ..Default::default()
            });
        }
        ParsedFile {
            symbols: self.symbols,
            relations: self.relations,
            relation_targets: self.relation_targets,
            symbol_details: self.details,
            join_points: self.join_points,
            ..Default::default()
        }
    }

    /// Dot-sourcing or `Import-Module` of a script/module file by relative
    /// path depends on that file: an `Imports` relation to its `Module`
    /// symbol, pinned to the exact path. The path is read against the
    /// importing script's directory (PowerShell resolves it against the
    /// working directory); a mismatch leaves the import unresolved.
    fn push_file_import(&mut self, owner: SymbolId, spec: &str, loc: Location) {
        let spec = spec.replace('\\', "/");
        let file = spec.rsplit('/').next().unwrap_or(&spec);
        let Some(stem) = file
            .strip_suffix(".psm1")
            .or_else(|| file.strip_suffix(".ps1"))
            .filter(|stem| !stem.is_empty())
        else {
            return;
        };
        if spec.contains(['$', '`', '*', '(', '~']) || spec.starts_with('/') || spec.contains(':') {
            return;
        }
        let relative = if spec.starts_with("./") || spec.starts_with("../") {
            spec.clone()
        } else {
            format!("./{spec}")
        };
        let Some(resolved) = mct_core::resolve_reference_path(self.path, &relative) else {
            return;
        };
        let relation = self.relations.len();
        self.push_relation(owner, RelationKind::Imports, stem.to_string(), loc);
        self.relation_targets.push(RelationTarget {
            relation,
            path: Some(resolved),
            kind: Some(SymbolKind::Module),
            ..Default::default()
        });
    }
}

/// The class `[T]::new(…)` constructs: a `T` of one plain identifier, as a
/// script class is named; a dotted or generic type is .NET's.
fn static_new_class<'a>(node: Node<'a>, source: &str) -> Option<Node<'a>> {
    let literal = node.named_child(0).filter(|n| n.kind() == "type_literal")?;
    let member = find_child(node, "member_name").and_then(|m| find_child(m, "simple_name"))?;
    if !text(member, source).eq_ignore_ascii_case("new") {
        return None;
    }
    plain_type_name(literal, source)
}

/// The `type_identifier` of a type literal of one plain identifier
/// (`[Spot]`), as a script class or enum is named; a dotted or generic type
/// is .NET's.
fn plain_type_name<'a>(literal: Node<'a>, source: &str) -> Option<Node<'a>> {
    let type_name = find_child(find_child(literal, "type_spec")?, "type_name")?;
    if type_name.named_child_count() != 1 {
        return None;
    }
    type_name
        .named_child(0)
        .filter(|n| n.kind() == "type_identifier")
        .filter(|n| simple_identifier(text(*n, source)))
}

/// The class `New-Object T` constructs: a first argument of one plain
/// identifier, unless a `-ComObject` parameter (any `-c…` abbreviation)
/// makes it a COM ProgID.
fn new_object_class<'a>(command: Node<'a>, source: &str) -> Option<Node<'a>> {
    let elements = command.child_by_field_name("command_elements")?;
    let mut cursor = elements.walk();
    let com = elements
        .named_children(&mut cursor)
        .filter(|c| c.kind() == "command_parameter")
        .any(|c| {
            text(c, source)
                .get(..2)
                .is_some_and(|p| p.eq_ignore_ascii_case("-c"))
        });
    if com {
        return None;
    }
    first_command_argument_node(command)
        .filter(|arg| arg.kind() == "generic_token")
        .filter(|arg| simple_identifier(text(*arg, source)))
}

/// A `command`'s `command_name` field is either the literal name directly
/// (`command_name` node holding the text itself, the common case) or —
/// specifically for dot-sourcing — a `command_name_expr` wrapping an inner
/// `command_name` that holds the target path instead.
fn command_literal_name<'a>(name_field: Node<'a>, source: &str) -> Option<(String, Node<'a>)> {
    match name_field.kind() {
        "command_name" => Some((text(name_field, source).to_string(), name_field)),
        "command_name_expr" => {
            if let Some(inner) = find_child(name_field, "command_name") {
                let trimmed = text(inner, source).trim_matches(|c| c == '"' || c == '\'');
                return Some((trimmed.to_string(), inner));
            }
            // `& Invoke-Thing`: the call operator runs a command by name. A
            // path (`& ./build.ps1`) names a script, not a function.
            let inner = find_child(name_field, "path_command_name")?;
            let name = text(inner, source);
            command_name_like(name).then(|| (name.to_string(), inner))
        }
        _ => None,
    }
}

/// A bare command or function name: `Verb-Noun`, letters, digits, `_`.
fn command_name_like(value: &str) -> bool {
    value.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// The function names after `-Function` in `Export-ModuleMember`, one per
/// comma-separated name; a wildcard or a variable is no name.
fn exported_functions<'a>(command: Node<'a>, source: &str) -> Vec<(String, Node<'a>)> {
    let Some(elements) = command.child_by_field_name("command_elements") else {
        return Vec::new();
    };
    let mut cursor = elements.walk();
    let mut in_functions = false;
    let mut out = Vec::new();
    for element in elements.named_children(&mut cursor) {
        match element.kind() {
            "command_parameter" => {
                in_functions = text(element, source).eq_ignore_ascii_case("-Function");
            }
            "command_argument_sep" => {}
            _ if in_functions => {
                for name in text(element, source).split(',').map(str::trim) {
                    if command_name_like(name) {
                        out.push((name.to_string(), element));
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// The literal text of a `command`'s first real argument (skipping
/// whitespace separators and named `-Parameter` flags), quotes trimmed —
/// used for `Import-Module`'s target name.
fn first_command_argument_texts(command_node: Node, source: &str) -> Vec<String> {
    first_command_argument_node(command_node)
        .map(|arg| {
            let raw = text(arg, source);
            if arg.kind() == "generic_token"
                && raw.contains(',')
                && raw.split(',').all(simple_identifier)
            {
                return raw.split(',').map(str::to_string).collect();
            }
            let trimmed = raw.trim_matches(|c| c == '"' || c == '\'');
            if trimmed.is_empty() || trimmed.contains('$') || trimmed.starts_with(['(', '@']) {
                Vec::new()
            } else {
                vec![trimmed.to_string()]
            }
        })
        .unwrap_or_default()
}

fn first_command_argument_node(command_node: Node) -> Option<Node> {
    let elements = command_node.child_by_field_name("command_elements")?;
    let mut cursor = elements.walk();
    let candidates: Vec<Node> = elements.named_children(&mut cursor).collect();
    let arg = candidates
        .into_iter()
        .find(|c| c.kind() != "command_argument_sep" && c.kind() != "command_parameter")?;
    Some(arg)
}
