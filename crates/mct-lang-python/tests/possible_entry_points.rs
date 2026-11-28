//! A cffi `@ffi.def_extern()` callback through the real parse -> SQLite ->
//! query pipeline: C code calls it, nothing in Python names it, so it stays
//! a `find_dead_code` candidate and carries a possible entry point note
//! (ADR-027). An ordinary unreferenced function gets no note.
//!
//! The project is written to a temporary directory, so its names never
//! become candidates in this repository's own index.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use mct_lang_python::PythonParser;

const NATIVE: &str = r#"from _native_cffi import ffi


@ffi.def_extern()
def on_progress(percent):
    print(percent)


def unused():
    pass
"#;

#[test]
fn a_def_extern_callback_stays_a_candidate_with_a_cffi_note() {
    let root = std::env::temp_dir().join(format!(
        "mct-lang-python-entry-points-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(root.join("app")).unwrap();
    std::fs::write(root.join("app/native.py"), NATIVE).unwrap();
    let index = mct_corpus::open_fixture_indexed(&root, Arc::new(PythonParser));
    let scan = mct_index::scan_dead_code(&index, None, None).unwrap();
    let mut seen: Vec<(String, Vec<(String, String)>)> = scan
        .candidates
        .iter()
        .map(|&id| {
            let notes = scan
                .possible_entry_points(id)
                .iter()
                .map(|n| (n.framework.clone(), n.rule.clone()))
                .collect();
            (scan.symbols[id].name.clone(), notes)
        })
        .collect();
    seen.sort();
    // A possibility never hides the candidate, and only the callback has
    // a note; it needs no manifest.
    assert_eq!(
        seen,
        vec![
            (
                "on_progress".to_string(),
                vec![("cffi".to_string(), "def-extern-callback".to_string())]
            ),
            ("unused".to_string(), vec![]),
        ]
    );
    let _ = std::fs::remove_dir_all(root);
}
