//! What the JavaScript of a page uses from other files: the functions its
//! inline `<script>` blocks and event handler attributes call by bare name
//! (or through `window.`), and the modules its scripts import. The code is
//! read in place, so positions are those of the page. Its own declarations
//! are not symbols.

use std::collections::{HashMap, HashSet};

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

    /// The functions a handler attribute calls, from its value as written.
    pub(crate) fn handler_calls(&mut self, value: Node) -> Vec<String> {
        let code = decode_references(node_text(value, self.text));
        if self.parser.set_included_ranges(&[]).is_err() {
            return Vec::new();
        }
        let tree = self.parser.parse(&code, None);
        tree.map(|tree| self.read(&tree, &code).calls)
            .unwrap_or_default()
            .into_iter()
            .map(|call| call.name)
            .collect()
    }

    fn read(&self, tree: &Tree, text: &str) -> Uses {
        let mut uses = Uses::default();
        let mut bound = HashSet::new();
        // Local name to the module's name for it and the module.
        let mut imported: HashMap<&str, (&str, &str)> = HashMap::new();
        let mut calls = Vec::new();
        visit(tree.root_node(), |node| match node.kind() {
            "import_statement" => {
                let Some(source) = node.child_by_field_name("source") else {
                    return;
                };
                let spec = node_text(source, text).trim_matches(['"', '\'']);
                let package = !(spec.starts_with(['.', '/']) || spec.contains("://"));
                if !package {
                    uses.imports.push((spec.to_string(), location(source)));
                }
                let Some(clause) = find_named_child(node, "import_clause") else {
                    return;
                };
                visit(clause, |part| {
                    let parent = part.parent().map_or("", |parent| parent.kind());
                    let (local, name) = match (part.kind(), parent) {
                        ("import_specifier", _) => {
                            let Some(name) = part.child_by_field_name("name") else {
                                return;
                            };
                            (part.child_by_field_name("alias").unwrap_or(name), name)
                        }
                        // A default import: its function often has this name.
                        ("identifier", "import_clause") => (part, part),
                        ("identifier", "namespace_import") => {
                            bound.insert(node_text(part, text).to_string());
                            return;
                        }
                        _ => return,
                    };
                    if package {
                        bound.insert(node_text(local, text).to_string());
                    } else {
                        imported.insert(node_text(local, text), (node_text(name, text), spec));
                    }
                });
            }
            "call_expression" => {
                if let Some(callee) = node.child_by_field_name("function") {
                    if let Some((object, name)) = global_name(callee, text) {
                        calls.push((object, name, location(callee)));
                    }
                }
            }
            // `window.save = …` declares a global, not a name of this code.
            "assignment_expression" => {}
            _ => declared(node, text, &mut bound),
        });
        uses.calls = calls
            .into_iter()
            .filter_map(|(object, name, location)| {
                // `save()` is the nearest binding of the name: this code's
                // own, then its import, then a global. `window.save()` is
                // the global, unless `self` is a variable here.
                if bound.contains(object.unwrap_or(name)) || name.contains(PRINTED) {
                    return None;
                }
                let import = imported.get(name).filter(|_| object.is_none());
                if import.is_none() && self.page_names.contains(name) {
                    return None;
                }
                Some(Call {
                    name: import.map_or(name, |(name, _)| name).to_string(),
                    module: import.map(|(_, module)| (*module).to_string()),
                    location,
                })
            })
            .collect();
        uses
    }
}

fn node_text<'t>(node: Node, text: &'t str) -> &'t str {
    node.utf8_text(text.as_bytes()).unwrap_or_default()
}

/// `save` for `save` and `window.save`, after the object it is a member of;
/// `None` for any other member.
fn global_name<'t>(callee: Node, text: &'t str) -> Option<(Option<&'t str>, &'t str)> {
    match callee.kind() {
        "identifier" => Some((None, node_text(callee, text))),
        "member_expression" => {
            let object = node_text(callee.child_by_field_name("object")?, text);
            matches!(object, "window" | "globalThis" | "self")
                .then(|| callee.child_by_field_name("property"))
                .flatten()
                .map(|property| (Some(object), node_text(property, text)))
        }
        _ => None,
    }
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
                .and_then(|target| global_name(target, text))
                .filter(|(object, _)| matches!(object, Some("window" | "globalThis")));
            names.extend(target.map(|(_, name)| name.to_string()));
            None
        }
        _ => None,
    };
    let mut pending: Vec<Node> = pattern.into_iter().collect();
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
