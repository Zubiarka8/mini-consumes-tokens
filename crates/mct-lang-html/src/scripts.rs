//! What the JavaScript of a page uses from other files: the functions its
//! inline `<script>` blocks and event handler attributes call by bare name
//! (or through `window.`), and the modules its scripts import. The code is
//! read in place, so positions are those of the page. Its own declarations
//! are not symbols.

use std::collections::{HashMap, HashSet};

use mct_core::Location;
use mct_tree_sitter::{find_named_child, location};
use tree_sitter::{Node, Parser, Tree};

/// The page's scripts, read against `text`: the page with its template tags
/// masked.
pub(crate) struct Scripts<'a> {
    text: &'a str,
    parser: Parser,
    /// Names the page's scripts declare at their top level: every script and
    /// handler of the page sees them.
    page_names: HashSet<String>,
}

/// What one piece of code uses, in source order.
#[derive(Default)]
pub(crate) struct Uses {
    pub(crate) calls: Vec<(String, Location)>,
    /// Module specifiers that name a file or a URL, not a package.
    pub(crate) imports: Vec<(String, Location)>,
}

impl<'a> Scripts<'a> {
    /// Reads the top-level names of every inline script under `root`.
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
            if let Some(body) = script_body(node, text) {
                if let Some(tree) = scripts.parse(body) {
                    let mut cursor = tree.root_node().walk();
                    for statement in tree.root_node().named_children(&mut cursor) {
                        scripts.declared(statement, &mut names);
                        let mut inner = statement.walk();
                        for declarator in statement.named_children(&mut inner) {
                            if declarator.kind() == "variable_declarator" {
                                scripts.declared(declarator, &mut names);
                            }
                        }
                    }
                }
            }
        });
        scripts.page_names = names;
        scripts
    }

    fn parse(&mut self, code: Node) -> Option<Tree> {
        self.parser.set_included_ranges(&[code.range()]).ok()?;
        self.parser.parse(self.text, None)
    }

    fn text(&self, node: Node) -> &'a str {
        node.utf8_text(self.text.as_bytes()).unwrap_or_default()
    }

    /// The uses of `code`: a script body or a handler attribute's value.
    pub(crate) fn uses(&mut self, code: Node) -> Uses {
        let mut uses = Uses::default();
        let Some(tree) = self.parse(code) else {
            return uses;
        };
        let mut bound = HashSet::new();
        let mut imported: HashMap<&str, &str> = HashMap::new();
        let mut calls = Vec::new();
        visit(tree.root_node(), |node| match node.kind() {
            "import_statement" => {
                let Some(source) = node.child_by_field_name("source") else {
                    return;
                };
                let spec = self.text(source).trim_matches(['"', '\'']);
                let file = spec.starts_with(['.', '/']) || spec.contains("://");
                if file {
                    uses.imports.push((spec.to_string(), location(source)));
                }
                let Some(clause) = find_named_child(node, "import_clause") else {
                    return;
                };
                visit(clause, |part| {
                    if part.kind() != "import_specifier" {
                        // A default or namespace import: its name says
                        // nothing of the name in the other file.
                        let in_specifier = part
                            .parent()
                            .is_some_and(|p| p.kind() == "import_specifier");
                        if part.kind() == "identifier" && !in_specifier {
                            bound.insert(self.text(part).to_string());
                        }
                        return;
                    }
                    let Some(name) = part.child_by_field_name("name") else {
                        return;
                    };
                    let local = part.child_by_field_name("alias").unwrap_or(name);
                    if file {
                        imported.insert(self.text(local), self.text(name));
                    } else {
                        bound.insert(self.text(local).to_string());
                    }
                });
            }
            "call_expression" => {
                if let Some(callee) = node.child_by_field_name("function") {
                    if let Some(name) = self.global_name(callee) {
                        calls.push((name, location(callee)));
                    }
                }
            }
            _ => self.declared(node, &mut bound),
        });
        uses.calls = calls
            .into_iter()
            .filter(|(name, _)| !bound.contains(*name) && !self.page_names.contains(*name))
            .map(|(name, at)| (imported.get(name).unwrap_or(&name).to_string(), at))
            .collect();
        uses
    }

    /// `save` for `save` and `window.save`; `None` for any other member.
    fn global_name(&self, callee: Node) -> Option<&'a str> {
        match callee.kind() {
            "identifier" => Some(self.text(callee)),
            "member_expression" => {
                let object = self.text(callee.child_by_field_name("object")?);
                matches!(object, "window" | "globalThis" | "self")
                    .then(|| callee.child_by_field_name("property"))
                    .flatten()
                    .map(|property| self.text(property))
            }
            _ => None,
        }
    }

    /// Adds the names `node` itself declares, if it is a declaration.
    fn declared(&self, node: Node, names: &mut HashSet<String>) {
        let pattern = match node.kind() {
            "function_declaration"
            | "generator_function_declaration"
            | "function_expression"
            | "class_declaration"
            | "variable_declarator" => node.child_by_field_name("name"),
            "formal_parameters" => Some(node),
            "arrow_function" | "catch_clause" => node.child_by_field_name("parameter"),
            _ => None,
        };
        let mut pending: Vec<Node> = pattern.into_iter().collect();
        while let Some(part) = pending.pop() {
            match part.kind() {
                "identifier" | "shorthand_property_identifier_pattern" => {
                    names.insert(self.text(part).to_string());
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
}

/// The body of `node` when it is a `<script>` holding JavaScript: no `type`,
/// an empty one, `module` or a JavaScript media type.
pub(crate) fn script_body<'t>(node: Node<'t>, text: &str) -> Option<Node<'t>> {
    if node.kind() != "script_element" {
        return None;
    }
    let tag = find_named_child(node, "start_tag")?;
    let javascript = crate::collect_attributes(tag, text)
        .iter()
        .find(|(name, _, _)| name == "type")
        .is_none_or(|(_, kind, _)| {
            let kind = kind.trim().to_ascii_lowercase();
            kind.is_empty() || kind == "module" || kind.ends_with("/javascript")
        });
    javascript
        .then(|| find_named_child(node, "raw_text"))
        .flatten()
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
