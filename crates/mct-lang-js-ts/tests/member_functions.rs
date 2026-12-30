//! A function a member names is a method: of its prototype's constructor, of
//! the class or constructor `this` is, or of the object it is written on.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{LanguageParser, ParsedFile, RelationKind, SourceFile, SymbolKind};
use mct_lang_js_ts::JsTsParser;

fn parse(contents: &str) -> ParsedFile {
    JsTsParser
        .parse(&SourceFile {
            relative_path: "src/a.js".to_string(),
            contents: contents.to_string(),
        })
        .unwrap()
}

/// Each method as `Parent.name`, or `name` without a parent.
fn methods(parsed: &ParsedFile) -> Vec<String> {
    parsed
        .symbols
        .iter()
        .filter(|s| s.kind == SymbolKind::Method)
        .map(|s| match &s.parent {
            Some(parent) => format!("{parent}.{}", s.name),
            None => s.name.clone(),
        })
        .collect()
}

/// The symbol each call to `name` is written in.
fn callers<'a>(parsed: &'a ParsedFile, name: &str) -> Vec<&'a str> {
    parsed
        .relations
        .iter()
        .filter(|r| r.kind == RelationKind::Calls && r.to_name == name)
        .map(|r| parsed.symbols[r.from as usize].name.as_str())
        .collect()
}

#[test]
fn a_function_assigned_to_a_member_is_a_method_that_owns_its_calls() {
    let parsed = parse(
        "function Shape() { this.area = function () { go(); }; }\n\
         Shape.prototype.draw = function (ctx) { go(); };\n\
         ns.Box.prototype.fill = () => go();\n\
         api.start = function () { go(); };\n\
         class Panel { constructor() { this.close = () => go(); } }\n",
    );
    assert_eq!(
        methods(&parsed),
        [
            "Shape.area",
            "Shape.draw",
            "Box.fill",
            "api.start",
            "Panel.constructor",
            "Panel.close"
        ]
    );
    assert_eq!(
        callers(&parsed, "go"),
        ["area", "draw", "fill", "start", "close"]
    );
    let parameter = parsed.symbols.iter().find(|s| s.name == "ctx").unwrap();
    assert_eq!(parameter.parent.as_deref(), Some("draw"));
}

#[test]
fn a_function_property_is_a_method_of_the_object_it_is_written_in() {
    let parsed = parse(
        "const api = { start: function () { go(); }, 'stop': () => go(), [key]: () => go() };\n\
         Shape.prototype = { draw: function () { go(); } };\n\
         define({ setup: () => go() });\n",
    );
    assert_eq!(
        methods(&parsed),
        ["api.start", "api.stop", "Shape.draw", "setup"]
    );
    assert_eq!(
        callers(&parsed, "go"),
        ["start", "stop", "a", "draw", "setup"]
    );
}

#[test]
fn a_callback_member_inside_a_function_leaves_its_calls_to_the_function() {
    let parsed = parse(
        "function view(el) {\n  el.onclick = () => save();\n  useQuery({ queryFn: () => save() });\n}\n",
    );
    assert!(methods(&parsed).is_empty());
    assert_eq!(callers(&parsed, "save"), ["view", "view"]);
}

#[test]
fn a_member_the_class_declares_is_not_declared_twice() {
    let parsed = parse("class Panel { close; constructor() { this.close = () => {}; } }\n");
    assert_eq!(methods(&parsed), ["Panel.constructor"]);
}
