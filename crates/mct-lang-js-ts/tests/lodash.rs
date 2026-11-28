//! Lodash and Underscore in the index: `_.map(…)` is the library's, never
//! a `map` method the project declares.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use mct_index::Index;
use mct_lang_js_ts::JsTsParser;

const FILES: &[(&str, &str)] = &[
    (
        "src/list.js",
        "export class List {\n  map(f) { return f; }\n}\n",
    ),
    (
        "src/report.js",
        "import _ from 'lodash';\n\
         _.mixin({ title(s) { return s; } });\n\
         export function report(rows, list) {\n  _.map(rows, String);\n  _.title('x');\n  list.map(String);\n}\n",
    ),
];

fn indexed() -> Index {
    let root = std::env::temp_dir().join(format!("mct-lodash-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (path, contents) in FILES {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, contents).unwrap();
    }
    mct_corpus::open_indexed(&root, Arc::new(JsTsParser), FILES.len(), "lodash fixture")
}

#[test]
fn a_lodash_call_is_external_and_a_method_call_keeps_its_candidate() {
    let index = indexed();
    let mut rows: Vec<String> = index
        .find_callers("map")
        .unwrap()
        .into_iter()
        .map(|hit| {
            format!(
                "{}:{} {}",
                hit.relative_path,
                hit.line,
                hit.resolution.as_str()
            )
        })
        .collect();
    rows.sort();
    assert_eq!(
        rows,
        ["src/report.js:4 external", "src/report.js:6 ambiguous"],
        "`_.map` never reaches `List.map`; `list.map` still may"
    );
    let title = index.find_callers("title").unwrap();
    assert_eq!(title.len(), 1);
    assert_ne!(title[0].resolution.as_str(), "external", "{title:?}");
}
