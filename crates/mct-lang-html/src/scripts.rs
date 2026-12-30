//! What the JavaScript of a page uses from other files: the functions its
//! inline `<script>` blocks and event handler attributes call by bare name
//! (or through `window.`), and the modules its scripts import. The code is
//! read in place, so positions are those of the page. Its own declarations
//! are not symbols.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use mct_core::Location;
use mct_tree_sitter::{decode_references, find_named_child, location};
use tree_sitter::{Node, Parser, Tree};

use crate::templates::PRINTED;

/// The page's scripts, read against `text`: the page with its template tags
/// masked.
pub(crate) struct Scripts<'a> {
    text: &'a str,
    parser: Parser,
    /// Global names the page's own scripts declare: every script and handler
    /// of the page sees them.
    page_names: HashSet<String>,
}

/// What one piece of code uses, in source order.
#[derive(Default)]
pub(crate) struct Uses {
    pub(crate) calls: Vec<Call>,
    /// Module specifiers that name a file or a URL, not a package.
    pub(crate) imports: Vec<(String, Location)>,
}

pub(crate) struct Call {
    pub(crate) name: String,
    /// The specifier of the file or URL the name is imported from.
    pub(crate) module: Option<String>,
    pub(crate) location: Location,
}

impl<'a> Scripts<'a> {
    /// Reads the global names the inline scripts under `root` declare.
    pub(crate) fn new(text: &'a str, root: Node) -> Self {
        let mut parser = Parser::new();
        #[allow(clippy::expect_used)]
        // SAFETY: the grammar is linked into this binary and its ABI is
        // pinned by Cargo.lock; no indexed content can make this fail.
        parser
            .set_language(&tree_sitter_javascript::LANGUAGE.into())
            .expect("tree-sitter-javascript grammar is statically valid");
        let mut scripts = Self {
            text,
            parser,
            page_names: HashSet::new(),
        };
        let mut names = HashSet::new();
        visit(root, |node| {
            let Some(script) = script(node, text) else {
                return;
            };
            let Some(tree) = scripts.parse(script.body) else {
                return;
            };
            visit(tree.root_node(), |node| {
                let top_level = |node: Node| node.parent().is_some_and(|p| p.kind() == "program");
                let global = match node.kind() {
                    "assignment_expression" => true,
                    "function_declaration"
                    | "generator_function_declaration"
                    | "class_declaration" => !script.module && top_level(node),
                    "variable_declarator" => !script.module && node.parent().is_some_and(top_level),
                    _ => false,
                };
                if global {
                    declared(node, text, &mut names);
                }
            });
        });
        scripts.page_names = names;
        scripts
    }

    fn parse(&mut self, code: Node) -> Option<Tree> {
        self.parser.set_included_ranges(&[code.range()]).ok()?;
        self.parser.parse(self.text, None)
    }

    /// The uses of a script body.
    pub(crate) fn uses(&mut self, body: Node) -> Uses {
        self.parse(body)
            .map(|tree| self.read(&tree, self.text))
            .unwrap_or_default()
    }

    /// The uses of a handler attribute's value as written. Their locations
    /// are in the decoded value, not in the page.
    pub(crate) fn handler_uses(&mut self, value: Node) -> Uses {
        let code = decode_references(node_text(value, self.text));
        if self.parser.set_included_ranges(&[]).is_err() {
            return Uses::default();
        }
        let tree = self.parser.parse(&code, None);
        tree.map(|tree| self.read(&tree, &code)).unwrap_or_default()
    }

    fn read(&self, tree: &Tree, text: &str) -> Uses {
        let mut uses = Uses::default();
        let mut bound = HashSet::new();
        let mut modules = Modules::default();
        let mut calls = Vec::new();
        // Parameters that hold a loaded module, not a value of this code.
        let mut callbacks = HashSet::new();
        // `let m;` and the names a module is assigned to later.
        let (mut empty, mut filled) = (HashSet::new(), HashSet::new());
        visit(tree.root_node(), |node| match node.kind() {
            "import_statement" => {
                let Some(source) = node.child_by_field_name("source") else {
                    return;
                };
                let module = Module::named_by(source, text);
                if let Module::File(spec) = &module {
                    uses.imports.push((spec.clone(), location(source)));
                }
                if let Some(clause) = find_named_child(node, "import_clause") {
                    let scope = tree.root_node();
                    modules.bind_clause(clause, scope, &module, text, &mut bound);
                }
            }
            "variable_declarator" => {
                let name = node.child_by_field_name("name");
                let value = node.child_by_field_name("value");
                let scope = declaration_scope(node);
                let together = value.and_then(|v| modules_together(v, text));
                if let (Some(name), Some(loaded), Some(scope)) = (name, together, scope) {
                    if name.kind() == "array_pattern" {
                        let mut loaded = loaded.into_iter();
                        for part in elements(name) {
                            let module = loaded.next().flatten();
                            match (part, module) {
                                (Some(part), Some(module))
                                    if matches!(part.kind(), "identifier" | "object_pattern") =>
                                {
                                    modules.bind(part, scope, &module, text, &mut bound);
                                }
                                (Some(part), _) => names_of(part, text, &mut bound),
                                (None, _) => {}
                            }
                        }
                        return;
                    }
                }
                match (name, value.and_then(|v| awaited_module(v, text)), scope) {
                    (Some(name), Some(module), Some(scope)) => {
                        modules.bind(name, scope, &module, text, &mut bound);
                    }
                    (Some(name), None, _)
                        if value.is_none_or(|v| matches!(v.kind(), "null" | "undefined")) =>
                    {
                        empty.insert(node_text(name, text).to_string());
                    }
                    _ => declared(node, text, &mut bound),
                }
            }
            // `window.save = …` declares a global, not a name of this code.
            // `m = await import(…)` fills a variable declared elsewhere.
            "assignment_expression" | "augmented_assignment_expression" => {
                let module = node
                    .child_by_field_name("right")
                    .and_then(|value| awaited_module(value, text));
                let name = node
                    .child_by_field_name("left")
                    .filter(|name| name.kind() == "identifier");
                if let (Some(module), Some(name)) = (module, name) {
                    filled.insert(node_text(name, text).to_string());
                    modules.bind(name, tree.root_node(), &module, text, &mut bound);
                }
            }
            "call_expression" => {
                if let Some((module, source)) = loaded_module(node, text) {
                    if let Module::File(spec) = module {
                        uses.imports.push((spec, location(source)));
                    }
                    return;
                }
                if let Some((module, callback, parameter)) = then_callback(node, text) {
                    callbacks.extend(parameter.parent().map(|list| list.id()));
                    modules.bind(parameter, callback, &module, text, &mut bound);
                }
                if let Some(callee) = node.child_by_field_name("function") {
                    if let Some((object, name)) = callee_name(callee, text) {
                        calls.push((object, name, callee));
                    }
                }
            }
            _ if callbacks.contains(&node.id()) => {}
            _ => declared(node, text, &mut bound),
        });
        bound.extend(empty.difference(&filled).cloned());
        for (object, name, callee) in calls {
            if name.contains(PRINTED) {
                continue;
            }
            let call = |name: &str, module: &Module| match module {
                Module::Elsewhere => None,
                Module::Unknown => Some((name.to_string(), None)),
                Module::File(spec) => Some((name.to_string(), Some(spec.clone()))),
            };
            // `save()` is the nearest binding of the name: this code's own,
            // then its import, then a global. `m.save()` is a function of the
            // module `m`, and `window.save()` the global, unless `window` or
            // `self` is a variable here.
            let found = match object {
                None if bound.contains(name) => None,
                None => match modules.at(name, callee) {
                    Some(Import { name, module }) => {
                        name.as_deref().and_then(|name| call(name, module))
                    }
                    None => (!self.page_names.contains(name)).then(|| (name.to_string(), None)),
                },
                Some(object) if object.kind() == "identifier" => {
                    let object = node_text(object, text);
                    match modules.at(object, callee) {
                        _ if bound.contains(object) => None,
                        Some(Import { name: None, module }) => call(name, module),
                        Some(_) => None,
                        None => (is_window(object) && !self.page_names.contains(name))
                            .then(|| (name.to_string(), None)),
                    }
                }
                Some(object) => awaited_module(object, text).and_then(|module| call(name, &module)),
            };
            if let Some((name, module)) = found {
                uses.calls.push(Call {
                    name,
                    module,
                    location: location(callee),
                });
            }
        }
        uses
    }
}

/// The module an `import` names.
#[derive(Clone)]
enum Module {
    /// The specifier of a file or a URL.
    File(String),
    /// A package, or a URL with a computed part.
    Elsewhere,
    /// Computed, or written by a template: most likely a file of the project.
    Unknown,
}

impl Module {
    /// The module the specifier `source` names.
    fn named_by(source: Node, text: &str) -> Self {
        if !matches!(source.kind(), "string" | "template_string") {
            return Module::Unknown;
        }
        let spec = node_text(source, text).trim_matches(['"', '\'', '`']);
        // Masked statement tags are spaces.
        let known = spec
            .find(|c: char| c == PRINTED || c.is_whitespace())
            .into_iter()
            .chain(spec.find("${"))
            .min()
            .map_or(spec, |computed| &spec[..computed]);
        let url = known.contains("://") || known.starts_with("//");
        if !(url || known.is_empty() || known.starts_with(['.', '/'])) {
            return Module::Elsewhere;
        }
        // `./a.js?v=${version}` names its file all the same.
        if known.len() == spec.len() || known.contains(['?', '#']) {
            return Module::File(known.to_string());
        }
        if url {
            Module::Elsewhere
        } else {
            Module::Unknown
        }
    }
}

/// A local name for a module, or for one of its functions.
struct Import {
    /// The module's name for the function; `None` for the module itself.
    name: Option<String>,
    module: Module,
}

/// The names bound to modules, each with the bytes it is bound in.
#[derive(Default)]
struct Modules(HashMap<String, Vec<(Range<usize>, Import)>>);

impl Modules {
    /// What `local` is bound to at `node`: its innermost binding.
    fn at(&self, local: &str, node: Node) -> Option<&Import> {
        let bindings = self.0.get(local)?.iter();
        bindings
            .filter(|(scope, _)| scope.contains(&node.start_byte()))
            .min_by_key(|(scope, _)| scope.len())
            .map(|(_, import)| import)
    }

    fn insert(&mut self, local: &str, name: Option<&str>, scope: Node, module: &Module) {
        let import = Import {
            name: name.map(str::to_string),
            module: module.clone(),
        };
        let bindings = self.0.entry(local.to_string()).or_default();
        bindings.push((scope.byte_range(), import));
    }

    /// Binds the names of an `import` statement.
    fn bind_clause(
        &mut self,
        clause: Node,
        scope: Node,
        module: &Module,
        text: &str,
        bound: &mut HashSet<String>,
    ) {
        visit(clause, |part| {
            let parent = part.parent().map_or("", |parent| parent.kind());
            match (part.kind(), parent) {
                ("import_specifier", _) => {
                    if let Some(name) = part.child_by_field_name("name") {
                        let local = part.child_by_field_name("alias").unwrap_or(name);
                        self.insert_function(local, name, scope, module, text);
                    }
                }
                ("identifier", "import_clause") => {
                    self.insert_function(part, part, scope, module, text);
                }
                ("identifier", "namespace_import") => self.bind(part, scope, module, text, bound),
                _ => {}
            }
        });
    }

    /// Binds `pattern` to a module: `m`, or `{ save, load: l = other }`. A
    /// name it takes from deeper is one of this code (`bound`).
    fn bind(
        &mut self,
        pattern: Node,
        scope: Node,
        module: &Module,
        text: &str,
        bound: &mut HashSet<String>,
    ) {
        if pattern.kind() == "identifier" {
            self.insert(node_text(pattern, text), None, scope, module);
            return;
        }
        let mut cursor = pattern.walk();
        for part in pattern.named_children(&mut cursor) {
            let (key, value) = if part.kind() == "pair_pattern" {
                (
                    part.child_by_field_name("key"),
                    part.child_by_field_name("value"),
                )
            } else {
                (None, Some(part))
            };
            // `save = other` is `save` with a default value.
            let local = value.map(|value| value.child_by_field_name("left").unwrap_or(value));
            match local {
                Some(local)
                    if matches!(
                        local.kind(),
                        "identifier" | "shorthand_property_identifier_pattern"
                    ) =>
                {
                    self.insert_function(local, key.unwrap_or(local), scope, module, text);
                }
                _ => names_of(part, text, bound),
            }
        }
    }

    /// Binds `local` to the function a module exports as `name`. The name of a
    /// default export is not known; its function often has the local one.
    fn insert_function(
        &mut self,
        local: Node,
        name: Node,
        scope: Node,
        module: &Module,
        text: &str,
    ) {
        let local = node_text(local, text);
        let name = match node_text(name, text) {
            "default" => local,
            name => name,
        };
        self.insert(local, Some(name), scope, module);
    }
}

/// The module `import(…)` loads and its specifier, if `call` is one.
fn loaded_module<'t>(call: Node<'t>, text: &str) -> Option<(Module, Node<'t>)> {
    if call.kind() != "call_expression" || call.child_by_field_name("function")?.kind() != "import"
    {
        return None;
    }
    let source = first_argument(call)?;
    Some((Module::named_by(source, text), source))
}

/// The module `await import(…)` gives, in parentheses or not.
fn awaited_module(value: Node, text: &str) -> Option<Module> {
    loaded_module(awaited(value)?, text).map(|(module, _)| module)
}

/// What `await` waits for in `value`.
fn awaited(mut value: Node) -> Option<Node> {
    while value.kind() == "parenthesized_expression" {
        value = value.named_child(0)?;
    }
    if value.kind() != "await_expression" {
        return None;
    }
    value.named_child(0)
}

/// The modules `await Promise.all([import(…), …])` gives, by position; `None`
/// for a value that is not one.
fn modules_together(value: Node, text: &str) -> Option<Vec<Option<Module>>> {
    let call = awaited(value)?;
    if node_text(call.child_by_field_name("function")?, text) != "Promise.all" {
        return None;
    }
    let list = first_argument(call).filter(|list| list.kind() == "array")?;
    // The positions after a `...list` are not known.
    let known = elements(list)
        .into_iter()
        .take_while(|value| value.is_none_or(|value| value.kind() != "spread_element"));
    let module = |value: Option<Node>| loaded_module(value?, text).map(|(module, _)| module);
    Some(known.map(module).collect())
}

/// The elements of an array or an array pattern; `None` for a hole.
fn elements(array: Node) -> Vec<Option<Node>> {
    let mut found = vec![None];
    let mut cursor = array.walk();
    for part in array.children(&mut cursor) {
        if part.kind() == "," {
            found.push(None);
        } else if part.is_named() && part.kind() != "comment" {
            found.pop();
            found.push(Some(part));
        }
    }
    found
}

/// In `import(…).then(m => …)`: the module, the callback and its parameter.
fn then_callback<'t>(call: Node<'t>, text: &str) -> Option<(Module, Node<'t>, Node<'t>)> {
    let callee = call.child_by_field_name("function")?;
    if callee.kind() != "member_expression"
        || node_text(callee.child_by_field_name("property")?, text) != "then"
    {
        return None;
    }
    let (module, _) = loaded_module(callee.child_by_field_name("object")?, text)?;
    let callback = first_argument(call)?;
    let parameter = match callback.child_by_field_name("parameter") {
        Some(parameter) => parameter,
        None => callback.child_by_field_name("parameters")?.named_child(0)?,
    };
    Some((module, callback, parameter))
}

fn first_argument(call: Node) -> Option<Node> {
    let arguments = call.child_by_field_name("arguments")?;
    let mut cursor = arguments.walk();
    let first = arguments
        .named_children(&mut cursor)
        .find(|argument| argument.kind() != "comment");
    first
}

fn node_text<'t>(node: Node, text: &'t str) -> &'t str {
    node.utf8_text(text.as_bytes()).unwrap_or_default()
}

/// The object and the name of a callee: `save`, `m.save`, or `m?.save`.
fn callee_name<'n, 't>(callee: Node<'n>, text: &'t str) -> Option<(Option<Node<'n>>, &'t str)> {
    match callee.kind() {
        "identifier" => Some((None, node_text(callee, text))),
        "member_expression" => Some((
            Some(callee.child_by_field_name("object")?),
            node_text(callee.child_by_field_name("property")?, text),
        )),
        _ => None,
    }
}

fn is_window(object: &str) -> bool {
    matches!(object, "window" | "globalThis" | "self")
}

/// Where the names of `declarator` are known: the function around a `var`,
/// the block around a `let` or a `const`.
fn declaration_scope(declarator: Node) -> Option<Node> {
    let declaration = declarator.parent()?;
    let mut scope = declaration.parent()?;
    let hoisted = declaration.kind() == "variable_declaration";
    while scope.kind() == "export_statement" || (hoisted && !is_function(scope)) {
        let Some(parent) = scope.parent() else {
            break;
        };
        scope = parent;
    }
    Some(scope)
}

fn is_function(node: Node) -> bool {
    matches!(
        node.kind(),
        "function_declaration"
            | "function_expression"
            | "generator_function_declaration"
            | "generator_function"
            | "arrow_function"
            | "method_definition"
    )
}

/// Adds the names `node` itself declares, if it is a declaration.
fn declared(node: Node, text: &str, names: &mut HashSet<String>) {
    let pattern = match node.kind() {
        "function_declaration"
        | "generator_function_declaration"
        | "function_expression"
        | "class_declaration"
        | "variable_declarator" => node.child_by_field_name("name"),
        "formal_parameters" => Some(node),
        "arrow_function" | "catch_clause" => node.child_by_field_name("parameter"),
        // `for (const cb of list)`; without a keyword `cb` is only assigned.
        "for_in_statement" => node
            .child_by_field_name("kind")
            .and_then(|_| node.child_by_field_name("left")),
        // `window.save = function () {}`. Another value (`window.save = save`)
        // may publish a function of another file, and `self` is often a
        // variable (`var self = this`).
        "assignment_expression" => {
            let function = node
                .child_by_field_name("right")
                .is_some_and(|v| matches!(v.kind(), "function_expression" | "arrow_function"));
            let target = node
                .child_by_field_name("left")
                .filter(|_| function)
                .and_then(|target| callee_name(target, text))
                .filter(|(object, _)| {
                    object.is_some_and(|o| matches!(node_text(o, text), "window" | "globalThis"))
                });
            names.extend(target.map(|(_, name)| name.to_string()));
            None
        }
        _ => None,
    };
    if let Some(pattern) = pattern {
        names_of(pattern, text, names);
    }
}

/// Adds the names a binding pattern gives.
fn names_of(pattern: Node, text: &str, names: &mut HashSet<String>) {
    let mut pending = vec![pattern];
    while let Some(part) = pending.pop() {
        match part.kind() {
            "identifier" | "shorthand_property_identifier_pattern" => {
                names.insert(node_text(part, text).to_string());
            }
            // The default value and the key are uses, not names.
            "assignment_pattern" | "object_assignment_pattern" => {
                pending.extend(part.child_by_field_name("left"));
            }
            "pair_pattern" => pending.extend(part.child_by_field_name("value")),
            _ => {
                let mut cursor = part.walk();
                pending.extend(part.named_children(&mut cursor));
            }
        }
    }
}

/// An inline script a browser runs as JavaScript.
pub(crate) struct Script<'t> {
    pub(crate) body: Node<'t>,
    /// `type="module"`: its top-level names are its own.
    module: bool,
}

/// The inline JavaScript of `node`, a `<script>` with no `src` and with no
/// `type`, an empty one, `module` or a JavaScript media type.
pub(crate) fn script<'t>(node: Node<'t>, text: &str) -> Option<Script<'t>> {
    if node.kind() != "script_element" {
        return None;
    }
    let attributes = crate::collect_attributes(find_named_child(node, "start_tag")?, text);
    let value = |key: &str| {
        let found = attributes.iter().find(|(name, _, _)| name == key);
        found.map(|(_, value, _)| value.trim().to_ascii_lowercase())
    };
    let kind = value("type").unwrap_or_default();
    let module = kind == "module";
    let runs = kind.is_empty() || module || kind.ends_with("/javascript");
    if !runs || value("src").is_some() {
        return None;
    }
    let body = find_named_child(node, "raw_text")?;
    Some(Script { body, module })
}

/// Calls `f` on `node` and everything under it, in source order, without
/// recursion.
fn visit<'t>(node: Node<'t>, mut f: impl FnMut(Node<'t>)) {
    let mut pending = vec![node];
    while let Some(node) = pending.pop() {
        f(node);
        let mut cursor = node.walk();
        let from = pending.len();
        pending.extend(node.named_children(&mut cursor));
        pending[from..].reverse();
    }
}
