//! Angular components: the files a `@Component` decorator loads.
//!
//! `@Component({ templateUrl: './hero.component.html', styleUrl:
//! './hero.component.css', styleUrls: ['./a.css'] })`, with `Component`
//! imported from `@angular/core`, names the component's template and
//! stylesheets by a URL relative to the component's own file. Each one is an
//! `Imports` from the decorated class to that file's module, pinned to the
//! resolved path and to the file's language: an `.html`/`.htm` template
//! links to the HTML module, a `.css` sheet to the CSS one. Sass, Less and
//! other files have no parser here, so they get no relation.
//!
//! Not read: an inline `template`/`styles`, the `selector` (no HTML tag is
//! linked to its component), a URL built at run time, and a decorator
//! re-exported from another module than `@angular/core`.

use tree_sitter::Node;

/// The `@Component` properties that name a file, and whether each holds a
/// list (`styleUrls`) rather than one URL.
const RESOURCE_KEYS: &[(&str, bool)] = &[
    ("templateUrl", false),
    ("styleUrl", false),
    ("styleUrls", true),
];

/// The package `Component` must be imported from.
pub(crate) const PACKAGE: &str = "@angular/core";

/// Each literal URL of a `@Component(…)` call's metadata, with the string
/// node it is written in.
pub(crate) fn resource_urls<'t>(call: Node<'t>, source: &str) -> Vec<(String, Node<'t>)> {
    let Some(metadata) = call
        .child_by_field_name("arguments")
        .and_then(|args| args.named_child(0))
        .filter(|arg| arg.kind() == "object")
    else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut cursor = metadata.walk();
    for pair in metadata
        .named_children(&mut cursor)
        .filter(|c| c.kind() == "pair")
    {
        let (Some(key), Some(value)) = (
            pair.child_by_field_name("key"),
            pair.child_by_field_name("value"),
        ) else {
            continue;
        };
        let key = string_text(key, source).unwrap_or_else(|| text(key, source));
        let Some(&(_, list)) = RESOURCE_KEYS.iter().find(|(name, _)| *name == key) else {
            continue;
        };
        let strings: Vec<Node> = if list && value.kind() == "array" {
            let mut items = value.walk();
            value.named_children(&mut items).collect()
        } else if list {
            Vec::new()
        } else {
            vec![value]
        };
        found.extend(
            strings
                .into_iter()
                .filter_map(|node| Some((string_text(node, source)?.to_string(), node))),
        );
    }
    found
}

/// The module name and language of a component resource at `path`, or
/// `None` for a file type no parser here reads.
pub(crate) fn linked_module(path: &str) -> Option<(String, &'static str)> {
    let extension = path.rsplit_once('.').map(|(_, ext)| ext)?;
    match extension {
        "html" | "htm" => Some((
            mct_tree_sitter::module_name(path, &[".html", ".htm"]),
            "html",
        )),
        "css" => Some((mct_tree_sitter::module_name(path, &[".css"]), "css")),
        _ => None,
    }
}

fn text<'s>(node: Node, source: &'s str) -> &'s str {
    source.get(node.byte_range()).unwrap_or_default()
}

/// The text of a plain string literal (`'./a.html'`); `None` for a template
/// literal or any computed value.
fn string_text<'s>(node: Node, source: &'s str) -> Option<&'s str> {
    if node.kind() != "string" {
        return None;
    }
    let mut cursor = node.walk();
    let fragment = node
        .named_children(&mut cursor)
        .find(|c| c.kind() == "string_fragment");
    fragment.map(|f| text(f, source))
}

#[cfg(test)]
mod tests;
