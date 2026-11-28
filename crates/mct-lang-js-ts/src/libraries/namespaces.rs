//! Libraries reached through one global object: Lodash and Underscore
//! (`_`), GSAP (`gsap`, and the GSAP 2 `TweenMax`/`TweenLite`/
//! `TimelineMax`/`TimelineLite` objects) and Modernizr (`Modernizr`).
//!
//! `_.map(xs, f)` calls the library's `map`, never a `map` method the
//! project declares. The walker records such a call as external when the
//! object is the library's: imported from one of its packages (`import _
//! from 'lodash'`, `import * as _ from 'lodash-es'`), bound by
//! `const _ = require('underscore')`, or left unbound in the file (a
//! `<script>` tag loads it as a global).
//!
//! A name the same file adds with `_.mixin({ capitalize() {} })` stays the
//! project's: `_.capitalize()` there is not external. A mixin added in
//! another file is not seen, so a call to it is reported external.
//! `_.chain(xs).map(f)` and other calls on a wrapped value are member calls
//! on an unproven receiver, as before.
//!
//! GSAP: `gsap.to(…)`, `gsap.timeline()`, `gsap.registerPlugin(…)` are
//! external. A call on a timeline (`tl.to(…)`) is a member call on an
//! unproven receiver. An effect registered with `gsap.registerEffect({
//! name: "fade", effect })` and played with `gsap.effects.fade(…)` is not
//! linked: the call is made on `gsap.effects`, not on `gsap`.
//!
//! Modernizr: `Modernizr.addTest('webp', fn)`, `Modernizr.on(…)`,
//! `Modernizr.mq(…)` and `Modernizr.prefixed(…)` are external. A detected
//! feature (`Modernizr.webp`) is a property, not a call, and the `.webp`/
//! `.no-webp` classes it sets on `<html>` are not linked to the CSS that
//! uses them.

use tree_sitter::Node;

/// A library's global object and the module names (`mct_tree_sitter`
/// spelling: `-` as `_`) of the packages that export it.
struct Namespace {
    global: &'static str,
    packages: &'static [&'static str],
    /// Whether `global.mixin({…})` adds functions to the object.
    mixin: bool,
}

const NAMESPACES: &[Namespace] = &[
    Namespace {
        global: "_",
        packages: &["lodash", "lodash_es", "underscore"],
        mixin: true,
    },
    Namespace {
        global: "gsap",
        packages: &["gsap"],
        mixin: false,
    },
    Namespace {
        global: "TweenMax",
        packages: &["gsap"],
        mixin: false,
    },
    Namespace {
        global: "TweenLite",
        packages: &["gsap"],
        mixin: false,
    },
    Namespace {
        global: "TimelineMax",
        packages: &["gsap"],
        mixin: false,
    },
    Namespace {
        global: "TimelineLite",
        packages: &["gsap"],
        mixin: false,
    },
    Namespace {
        global: "Modernizr",
        packages: &["modernizr"],
        mixin: false,
    },
];

/// Whether an unbound `name` is a library's global object.
pub(crate) fn is_global_object(name: &str) -> bool {
    NAMESPACES.iter().any(|ns| ns.global == name)
}

/// Whether `module` is a package that exports a library's global object.
pub(crate) fn is_package(module: &str) -> bool {
    NAMESPACES.iter().any(|ns| ns.packages.contains(&module))
}

/// The names `_.mixin({ a() {}, b: f, c })` adds: the keys of its object
/// argument, when `call` is a `mixin` call on a library's global object.
pub(crate) fn mixin_names(call: Node, source: &str) -> Vec<String> {
    let Some(function) = call
        .child_by_field_name("function")
        .filter(|f| f.kind() == "member_expression")
    else {
        return Vec::new();
    };
    let (Some(object), Some(property)) = (
        function.child_by_field_name("object"),
        function.child_by_field_name("property"),
    ) else {
        return Vec::new();
    };
    let object = text(object, source);
    let mixes = NAMESPACES.iter().any(|ns| ns.global == object && ns.mixin);
    if !mixes || text(property, source) != "mixin" {
        return Vec::new();
    }
    let Some(methods) = call
        .child_by_field_name("arguments")
        .and_then(|args| args.named_child(0))
        .filter(|arg| arg.kind() == "object")
    else {
        return Vec::new();
    };
    let mut cursor = methods.walk();
    methods
        .named_children(&mut cursor)
        .filter_map(|entry| {
            let key = match entry.kind() {
                "pair" => entry.child_by_field_name("key"),
                "method_definition" => entry.child_by_field_name("name"),
                "shorthand_property_identifier" => Some(entry),
                _ => None,
            }?;
            matches!(
                key.kind(),
                "property_identifier" | "shorthand_property_identifier"
            )
            .then(|| text(key, source).to_string())
        })
        .collect()
}

fn text<'s>(node: Node, source: &'s str) -> &'s str {
    source.get(node.byte_range()).unwrap_or_default()
}

#[cfg(test)]
mod tests;
