//! jQuery plugins: the methods a file adds to every jQuery object.
//!
//! `$.fn.highlight = function () {}` (or `jQuery.fn.highlight`, or
//! `jQuery.prototype.highlight`) defines a plugin method named `highlight`.
//! The walker records it as a `Method` of `jQuery.fn`, so a call
//! `$('.x').highlight()` (a member call, which reaches methods only, on a
//! jQuery object no parser proves) lists it among its candidates. A method
//! is never a dead-code candidate, used or not. `$.fn.extend({ blink() {} })`
//! and `$.extend({…})` are object-literal callbacks the shared walk already
//! records.
//!
//! Not read: a plugin installed through another alias of `jQuery` than `$`
//! (`const jq = jQuery; jq.fn.x = …`), and a computed name
//! (`$.fn[name] = …`).

use tree_sitter::Node;

/// The parent a plugin method is recorded under, whichever root and holder
/// the source wrote.
pub(crate) const PLUGIN_PARENT: &str = "jQuery.fn";

/// The names jQuery is reached by.
const ROOTS: [&str; 2] = ["$", "jQuery"];

/// The objects whose properties every jQuery object inherits.
const PLUGIN_HOLDERS: [&str; 2] = ["fn", "prototype"];

/// The plugin name when `left` is `$.fn.NAME`, `jQuery.fn.NAME` or
/// `jQuery.prototype.NAME`.
pub(crate) fn plugin_name(left: Node, source: &str) -> Option<String> {
    let holder = member_parts(left, source)?;
    let (root, holder_name) = member_parts(holder.0, source)?;
    let root_name = (root.kind() == "identifier").then(|| text(root, source))?;
    (ROOTS.contains(&root_name) && PLUGIN_HOLDERS.contains(&holder_name.as_str()))
        .then_some(holder.1)
}

/// The object and property name of a plain `object.property` access.
fn member_parts<'t>(node: Node<'t>, source: &str) -> Option<(Node<'t>, String)> {
    if node.kind() != "member_expression" {
        return None;
    }
    let object = node.child_by_field_name("object")?;
    let property = node.child_by_field_name("property")?;
    (property.kind() == "property_identifier").then(|| (object, text(property, source).to_string()))
}

fn text<'s>(node: Node, source: &'s str) -> &'s str {
    source.get(node.byte_range()).unwrap_or_default()
}

#[cfg(test)]
mod tests;
