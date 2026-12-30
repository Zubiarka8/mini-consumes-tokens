//! `LanguageParser` implementation for HTML, via `tree-sitter-html`.
//!
//! Nothing here is known to `mct-core`, `mct-index`, or `mct-mcp-server` —
//! this crate is the entire integration surface for HTML support.
//!
//! Only elements with an `id` attribute become `Element` symbols, named after
//! that id: an element with only a `class` has no single stable name to
//! index it under. An id'd element emits a `References` relation to its own
//! `#id` selector, and every element one per token of its `class` attribute
//! (from the nearest element with an `id`, or the file), so
//! `find_references("#header")`/`find_references(".nav")` (resolved by
//! `mct-lang-css`, in the same index) show which markup a CSS rule affects.
//! `<link rel="stylesheet" href="...">` and `<script src="...">` emit an
//! `Imports` relation to the target path. JavaScript inside the page (inline
//! `<script>` bodies and `onclick="save()"` handlers) emits a `Calls`
//! relation to each function it calls by name and does not declare, and an
//! `Imports` relation per module file it imports (see [`scripts`]); it
//! declares no symbols. `<style>` content is not read.
//!
//! A file the grammar rejects is read again with its template tags and stray
//! text characters masked (see [`templates`]). Markup that is broken without
//! them is still a syntax error.

mod literals;
mod scripts;
mod templates;

use mct_core::{
    LanguageParser, Location, ParseError, ParsedFile, RelationKind, RelationTarget, SourceFile,
    SymbolId, SymbolKind, SymbolRecord, SymbolRelation, MAX_TRAVERSAL_DEPTH,
};
use mct_tree_sitter::{find_named_child, first_error, location, module_location};
use scripts::Scripts;
use tree_sitter::{Node, Parser};

pub struct HtmlParser;

impl LanguageParser for HtmlParser {
    fn language_id(&self) -> &'static str {
        "html"
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        &["html", "htm"]
    }

    fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError> {
        let mut parser = Parser::new();
        #[allow(clippy::expect_used)]
        // SAFETY: `tree_sitter_html::LANGUAGE` is a statically linked grammar
        // compiled into this binary; `set_language` only fails on an ABI
        // mismatch between the grammar and this `tree-sitter` version, which
        // Cargo.lock pins at build time — it never depends on the content of
        // an indexed repo.
        parser
            .set_language(&tree_sitter_html::LANGUAGE.into())
            .expect("tree-sitter-html grammar is statically valid");

        let no_tree = || ParseError::Syntax {
            path: file.relative_path.clone(),
            line: 1,
            message: "tree-sitter produced no parse tree".to_string(),
        };
        let masked = templates::mask(&file.contents);
        let mut tree = parser.parse(&file.contents, None).ok_or_else(no_tree)?;
        if tree.root_node().has_error() && masked != file.contents {
            tree = parser.parse(&masked, None).ok_or_else(no_tree)?;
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
        let mut walker = Walker::new(
            &file.contents,
            &file.relative_path,
            Scripts::new(&masked, root),
        );
        let module_id =
            walker.push_symbol(module_name, SymbolKind::Module, module_location(root), None);
        walker.visit_children(root, module_id, None, 0);
        let mut parsed = walker.finish();
        parsed.literals = literals::collect(root, &file.contents);
        // An id/class reference names a CSS rule: the one cross-language
        // link spelling alone must not make, so it is stated explicitly.
        let references = parsed
            .relations
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                r.kind == RelationKind::References
                    && (r.to_name.starts_with('#') || r.to_name.starts_with('.'))
            })
            .map(|(relation, _)| RelationTarget {
                relation,
                language: Some("css".to_string()),
                ..Default::default()
            })
            .collect::<Vec<_>>();
        parsed.relation_targets.extend(references);
        Ok(parsed)
    }
}

fn module_name_for(relative_path: &str) -> String {
    mct_tree_sitter::module_name(relative_path, &[".html", ".htm"])
}

fn text<'a>(node: Node, source: &'a str) -> &'a str {
    node.utf8_text(source.as_bytes()).unwrap_or_default()
}

struct Walker<'a> {
    source: &'a str,
    scripts: Scripts<'a>,
    symbols: Vec<SymbolRecord>,
    relations: Vec<SymbolRelation>,
    /// Evidence for the `Imports` relations of linked stylesheets/scripts.
    relation_targets: Vec<RelationTarget>,
    /// This file's repository-relative path, the base of relative links.
    path: &'a str,
    next_id: SymbolId,
    join_points: Vec<mct_core::JoinPoint>,
    /// The first `<base href>` seen, the base of every relative link after it.
    base: Option<Base>,
}

/// A document's `<base href>` (issue #567).
enum Base {
    /// The directory part of a local base, as written (`../`, `/app/`).
    Local(String),
    /// A base on another host: a relative link names no repository file.
    Foreign,
}

impl Base {
    fn parse(href: &str) -> Self {
        let href = href
            .split(['?', '#'])
            .next()
            .unwrap_or_default()
            .replace('\\', "/");
        if href.starts_with("//") || href.contains(':') {
            return Base::Foreign;
        }
        Base::Local(
            href.rsplit_once('/')
                .map_or(String::new(), |(dir, _)| format!("{dir}/")),
        )
    }
}

impl<'a> Walker<'a> {
    fn new(source: &'a str, path: &'a str, scripts: Scripts<'a>) -> Self {
        Self {
            source,
            scripts,
            path,
            symbols: Vec::new(),
            relations: Vec::new(),
            relation_targets: Vec::new(),
            next_id: SymbolId::default(),
            join_points: Vec::new(),
            base: None,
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

    /// `owner` is where file-level relations (an unclosed `<link>`/`<script
    /// src>` outside any id'd element) attach; `parent_name` is the nearest
    /// enclosing id'd element's name, for nesting id'd elements under it.
    fn visit_children(
        &mut self,
        node: Node,
        owner: SymbolId,
        parent_name: Option<&str>,
        depth: u32,
    ) {
        mct_tree_sitter::for_each_named_child(node, |child| {
            self.visit(child, owner, parent_name, depth + 1);
        });
    }

    fn visit(&mut self, node: Node, owner: SymbolId, parent_name: Option<&str>, depth: u32) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            return;
        }
        match node.kind() {
            "element" => {
                let Some(tag) = find_tag(node) else {
                    self.visit_children(node, owner, parent_name, depth + 1);
                    return;
                };
                let (new_owner, new_parent) = self.handle_tag(node, tag, owner, parent_name);
                let mut cursor = node.walk();
                for child in node.named_children(&mut cursor) {
                    if child.id() == tag.id() {
                        continue;
                    }
                    self.visit(child, new_owner, new_parent.as_deref(), depth + 1);
                }
            }
            "script_element" | "style_element" => {
                if let Some(tag) = find_named_child(node, "start_tag") {
                    let (owner, _) = self.handle_tag(node, tag, owner, parent_name);
                    if let Some(script) = scripts::script(node, self.source) {
                        let uses = self.scripts.uses(script.body);
                        for (spec, at) in uses.imports {
                            self.push_asset_import(owner, &spec, at);
                        }
                        for call in uses.calls {
                            self.push_call(owner, call);
                        }
                    }
                }
            }
            _ => self.visit_children(node, owner, parent_name, depth + 1),
        }
    }

    /// Extracts `id`/`class`/`href`/`src` from a `start_tag`/`self_closing_tag`
    /// and emits the Element symbol + References/Imports relations described
    /// in the module doc. Returns the (owner, parent_name) that this tag's
    /// children (if any) should attach to. The symbol spans the whole
    /// `element`, closing tag included, so its descendants' relations lie
    /// inside it.
    fn handle_tag(
        &mut self,
        element: Node,
        tag: Node,
        owner: SymbolId,
        parent_name: Option<&str>,
    ) -> (SymbolId, Option<String>) {
        let tag_name = tag_name_of(tag, self.source);
        let attrs = collect_attributes(tag, self.source);
        // location of the specific attribute, not the whole tag: two
        // attributes on the same element (e.g. `id` and `class`) would
        // otherwise emit relations sharing one identical location.
        let attr = |key: &str| {
            attrs
                .iter()
                .find(|(n, _, _)| n == key)
                .map(|(_, v, n)| (v.as_str(), *n))
        };

        let (new_owner, new_parent) = match attr("id").filter(|(id, _)| !id.is_empty()) {
            Some((id, id_node)) => {
                // The HTML grammar can attach trailing whitespace to void elements.
                let element_text = text(element, self.source).trim_end();
                let mut span = location(element);
                span.byte_len = element_text.len() as u32;
                span.end_line =
                    Some(span.line + element_text.bytes().filter(|b| *b == b'\n').count() as u32);
                let sym_id = self.push_symbol(
                    id.to_string(),
                    SymbolKind::Element,
                    span,
                    parent_name.map(str::to_string),
                );
                self.push_relation(
                    sym_id,
                    RelationKind::References,
                    format!("#{id}"),
                    location(id_node),
                );
                (sym_id, Some(id.to_string()))
            }
            None => (owner, parent_name.map(str::to_string)),
        };

        if let Some((classes, class_node)) = attr("class") {
            for name in templates::class_names(classes) {
                self.push_relation(
                    new_owner,
                    RelationKind::References,
                    format!(".{name}"),
                    location(class_node),
                );
            }
        }

        for (name, _, node) in &attrs {
            if !is_event_handler(name) {
                continue;
            }
            if let Some(code) = attribute_value(*node) {
                let uses = self.scripts.handler_uses(code);
                for (spec, _) in uses.imports {
                    self.push_asset_import(new_owner, &spec, location(*node));
                }
                for mut call in uses.calls {
                    call.location = location(*node);
                    self.push_call(new_owner, call);
                }
            }
        }

        if tag_name.eq_ignore_ascii_case("form") {
            self.join_points
                .extend(form_use(new_owner, attr("action"), attr("method")));
        }

        if tag_name.eq_ignore_ascii_case("base") && self.base.is_none() {
            self.base = attr("href").map(|(href, _)| Base::parse(href));
        }

        if tag_name.eq_ignore_ascii_case("link")
            && attr("rel").is_some_and(|(rel, _)| links_stylesheet(rel))
        {
            if let Some((href, href_node)) = attr("href").filter(|(h, _)| !h.is_empty()) {
                self.push_asset_import(new_owner, href, location(href_node));
            }
        } else if tag_name.eq_ignore_ascii_case("script") {
            if let Some((src, src_node)) = attr("src").filter(|(s, _)| !s.is_empty()) {
                self.push_asset_import(new_owner, src, location(src_node));
            }
        }

        (new_owner, new_parent)
    }

    fn finish(self) -> ParsedFile {
        ParsedFile {
            symbols: self.symbols,
            relations: self.relations,
            relation_targets: self.relation_targets,
            join_points: self.join_points,
            ..Default::default()
        }
    }

    /// Records a call of a JavaScript function. One imported from a file is
    /// the function of that file; one imported from outside the repository is
    /// not recorded.
    fn push_call(&mut self, from: SymbolId, call: scripts::Call) {
        let mut target = RelationTarget {
            relation: self.relations.len(),
            language: Some("javascript_typescript".to_string()),
            kind: Some(SymbolKind::Function),
            ..Default::default()
        };
        if let Some(module) = call.module {
            let Asset::File { path, web_app } = self.asset(&module) else {
                return;
            };
            if asset_module(&path).is_some() {
                target.path = Some(path);
                target.web_app = web_app;
            } else {
                // `./util` may be any script extension a bundler knows.
                target.module = path.rsplit('/').next().map(str::to_string);
            }
        }
        self.relation_targets.push(target);
        self.push_relation(from, RelationKind::Calls, call.name, call.location);
    }

    /// Records a linked asset (`<link href>` / `<script src>`): the plain
    /// path relation, marked external for an absolute URL, plus — for a local
    /// `.css`/`.js` file — an `Imports` relation to that file's `Module`
    /// symbol, pinned to its exact path and language.
    /// Marks the plain relation at `relation` as provably outside the
    /// repository: another host, or a path above its root (issue #567).
    fn push_external(&mut self, relation: Option<usize>) {
        if let Some(relation) = relation {
            self.relation_targets.push(RelationTarget {
                relation,
                external: true,
                ..Default::default()
            });
        }
    }

    fn push_asset_import(&mut self, owner: SymbolId, spec: &str, loc: Location) {
        self.push_relation(owner, RelationKind::Imports, spec.to_string(), loc);
        let plain = self.relations.len().checked_sub(1);
        let (resolved, web_app) = match self.asset(spec) {
            Asset::File { path, web_app } => (path, web_app),
            Asset::External => {
                self.push_external(plain);
                return;
            }
            Asset::Unknown => return,
        };
        let Some((name, language)) = asset_module(&resolved) else {
            return;
        };
        let relation = self.relations.len();
        self.push_relation(owner, RelationKind::Imports, name, loc);
        self.relation_targets.push(RelationTarget {
            relation,
            path: Some(resolved),
            kind: Some(SymbolKind::Module),
            language: Some(language.to_string()),
            web_app,
            ..Default::default()
        });
    }

    /// Where the link `spec` of this page leads, with its `<base href>`.
    fn asset(&self, spec: &str) -> Asset {
        if spec.starts_with("//") || spec.contains("://") {
            return Asset::External;
        }
        let relative = !(spec.starts_with('/') || spec.starts_with('\\'));
        let spec = match &self.base {
            Some(Base::Foreign) if relative => return Asset::Unknown,
            Some(Base::Local(dir)) if relative => format!("{dir}{spec}"),
            _ => spec.to_string(),
        };
        let local = if spec.starts_with('/') || spec.starts_with("./") || spec.starts_with("../") {
            spec
        } else {
            format!("./{spec}")
        };
        match mct_core::resolve_url_reference_path(self.path, &local) {
            Some(path) => Asset::File {
                path,
                web_app: mct_core::url_web_root_app(self.path, &local),
            },
            None if mct_core::url_reference_leaves_repository(self.path, &local) => Asset::External,
            None => Asset::Unknown,
        }
    }
}

/// Where a link leads.
enum Asset {
    /// A path in the repository, whether or not a file is there.
    File {
        path: String,
        web_app: Option<String>,
    },
    /// Another host, or a path above the repository root.
    External,
    /// Not known to be in the repository.
    Unknown,
}

/// The module name and language id of a linked local asset file, from its
/// extension (the name the target file's `Module` symbol carries), or `None`
/// for any other file type or a query/fragment-only link.
fn asset_module(spec: &str) -> Option<(String, &'static str)> {
    let file = spec.split(['?', '#']).next()?.rsplit('/').next()?;
    let js = [".tsx", ".mts", ".cts", ".ts", ".jsx", ".mjs", ".cjs", ".js"]
        .iter()
        .find_map(|ext| file.strip_suffix(ext))
        .map(|stem| (stem, "javascript_typescript"));
    let (stem, language) = file.strip_suffix(".css").map(|stem| (stem, "css")).or(js)?;
    (!stem.is_empty()).then(|| (stem.to_string(), language))
}

/// An event handler content attribute: `on` and an event name (`onclick`,
/// `onsubmit`). Attribute names arrive lowercased.
/// A `<form action="/x" method="post">` uses that HTTP endpoint (ADR-038).
/// Without `method` a form is a `GET`; `dialog` and an unknown method give
/// nothing, and so does an `action` that is not a literal local path.
fn form_use(
    owner: SymbolId,
    action: Option<(&str, Node)>,
    method: Option<(&str, Node)>,
) -> Option<mct_core::JoinPoint> {
    let (action, action_node) = action?;
    let method = method.map_or("get", |(method, _)| method);
    if !method.eq_ignore_ascii_case("get") && !method.eq_ignore_ascii_case("post") {
        return None;
    }
    mct_core::JoinPoint::http_uses(owner, method, action, location(action_node))
}

fn is_event_handler(name: &str) -> bool {
    name.strip_prefix("on")
        .is_some_and(|event| !event.is_empty() && event.bytes().all(|b| b.is_ascii_lowercase()))
}

/// `rel` is a list of words. An `alternate stylesheet` is not applied until
/// the reader picks it.
fn links_stylesheet(rel: &str) -> bool {
    let has = |word: &str| rel.split_whitespace().any(|w| w.eq_ignore_ascii_case(word));
    has("stylesheet") && !has("alternate")
}

/// The node of an attribute's value, without its quotes.
fn attribute_value(attribute: Node) -> Option<Node> {
    let value = find_named_child(attribute, "quoted_attribute_value").unwrap_or(attribute);
    find_named_child(value, "attribute_value")
}

fn find_tag(node: Node) -> Option<Node> {
    let mut cursor = node.walk();
    let found = node
        .named_children(&mut cursor)
        .find(|child| child.kind() == "start_tag" || child.kind() == "self_closing_tag");
    found
}

fn tag_name_of(tag: Node, source: &str) -> String {
    find_named_child(tag, "tag_name")
        .map(|n| text(n, source).to_string())
        .unwrap_or_default()
}

/// `(lowercased attribute name, value, the attribute's own node)` triples for
/// a `start_tag`/`self_closing_tag`. An unquoted value (`id=foo`) and a
/// quoted one (`id="foo"`) are both handled; an empty-quoted value (`id=""`)
/// yields "". The node is returned (not just the value) so a relation built
/// from it can be located at this specific attribute, not the whole tag.
fn collect_attributes<'a>(tag: Node<'a>, source: &str) -> Vec<(String, String, Node<'a>)> {
    let mut out = Vec::new();
    let mut cursor = tag.walk();
    for attribute in tag.named_children(&mut cursor) {
        if attribute.kind() != "attribute" {
            continue;
        }
        let name = find_named_child(attribute, "attribute_name")
            .map(|name| text(name, source).to_string())
            .unwrap_or_default();
        let value = attribute_value(attribute)
            .map(|value| text(value, source).to_string())
            .unwrap_or_default();
        if !name.is_empty() {
            out.push((name.to_lowercase(), value, attribute));
        }
    }
    out
}
