//! A jQuery plugin in the index: a call on a jQuery object reaches it as a
//! candidate, and the plugin is never reported dead.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use mct_index::{find_dead_code_candidates, Index};
use mct_lang_js_ts::JsTsParser;

const FILES: &[(&str, &str)] = &[
    (
        "src/highlight.js",
        "$.fn.highlight = function (color) {\n  return this.css('color', color);\n};\n\
         $.fn.forgotten = function () {};\n",
    ),
    (
        "src/app.js",
        "$(function () {\n  $('.note').highlight('red');\n});\nfunction unusedHelper() {}\n",
    ),
];

fn indexed() -> Index {
    let root = std::env::temp_dir().join(format!("mct-jquery-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (path, contents) in FILES {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, contents).unwrap();
    }
    mct_corpus::open_indexed(&root, Arc::new(JsTsParser), FILES.len(), "jquery fixture")
}

#[test]
fn a_call_on_a_jquery_object_reaches_the_plugin() {
    let index = indexed();
    let calls = index.find_callers("highlight").unwrap();
    let call = calls
        .iter()
        .find(|hit| hit.relative_path == "src/app.js")
        .unwrap_or_else(|| panic!("{calls:?}"));
    assert_eq!(call.line, 2, "{call:?}");
    // The receiver is a jQuery object no parser proves: a candidate, not a
    // resolved target.
    assert_eq!(call.resolution.as_str(), "ambiguous", "{call:?}");
    assert_eq!(call.candidates[0].relative_path, "src/highlight.js");
    assert_eq!(call.candidates[0].parent.as_deref(), Some("jQuery.fn"));

    let dead: Vec<String> = find_dead_code_candidates(&index, None, None)
        .unwrap()
        .into_iter()
        .map(|e| format!("{}:{}", e.relative_path, e.name))
        .collect();
    assert!(
        dead.contains(&"src/app.js:unusedHelper".to_string()),
        "{dead:?}"
    );
    for plugin in ["highlight", "forgotten"] {
        assert!(
            !dead.contains(&format!("src/highlight.js:{plugin}")),
            "{dead:?}"
        );
    }
}
