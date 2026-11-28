#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{ParsedFile, RelationKind, SymbolKind};

use crate::JsTsParser;

fn parse(src: &str) -> ParsedFile {
    mct_corpus::parse_source(&JsTsParser, "src/plugins.js", "JS/TS", src)
}

/// `(name, line)` of each plugin method.
fn plugins(parsed: &ParsedFile) -> Vec<(String, u32)> {
    parsed
        .symbols
        .iter()
        .filter(|s| s.kind == SymbolKind::Method)
        .map(|s| {
            assert_eq!(s.parent.as_deref(), Some(super::PLUGIN_PARENT));
            (s.name.clone(), s.location.line)
        })
        .collect()
}

#[test]
fn a_plugin_assigned_to_fn_or_prototype_is_a_jquery_method() {
    let parsed = parse(
        "$.fn.highlight = function (color) {\n  return this.css('color', color);\n};\n\
         jQuery.fn.fade = () => {};\n\
         jQuery.prototype.blink = function () { helper(); };\n",
    );
    assert_eq!(
        plugins(&parsed),
        [
            ("highlight".to_string(), 1),
            ("fade".to_string(), 4),
            ("blink".to_string(), 5)
        ]
    );
    // The body is walked from the plugin, not from the file.
    let blink = parsed.symbols.iter().find(|s| s.name == "blink").unwrap();
    assert!(parsed
        .relations
        .iter()
        .any(|r| r.kind == RelationKind::Calls && r.to_name == "helper" && r.from == blink.id));
}

#[test]
fn other_member_assignments_define_nothing() {
    for src in [
        // Not jQuery.
        "app.fn.highlight = function () {};\n",
        // Not a plugin holder.
        "$.utils.highlight = function () {};\n",
        // A static utility on `$` itself, not a plugin method.
        "$.highlight = function () {};\n",
        // A computed name.
        "$.fn[name] = function () {};\n",
        // Not a function.
        "$.fn.version = '1.0';\n",
    ] {
        assert!(plugins(&parse(src)).is_empty(), "{src}");
    }
}
