//! A func's locals are `variable`s parented to it: what its `let`/`var`
//! declarations (tuple patterns included), `for` loops, `if let`/`guard
//! let` bindings and `catch let` clauses bind, first binding only. A
//! closure's locals are the func's; a local type's members are not.
//!
//! Its parameters (not a receiver) are `variable`s of it too, listed
//! before its locals.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_lang_swift::SwiftParser;

const SOURCE: &str = r#"let limit = 10

func load(path: String) -> Int {
    let data = read(path)
    var (first, second) = split(data)
    for line in data {}
    for (key, value) in pairs {}
    if let cached = cache[path] {}
    guard let size = data.count else { return 0 }
    do {
        try open(path)
    } catch let error {
    }
    let square = { (n: Int) -> Int in
        let hidden = n * n
        return hidden
    }
    struct Local {
        var member = 1
    }
    return size
}

class Loader {
    init() {
        let start = 0
    }

    func run() -> Int {
        let result = next()
        return result
    }
}
"#;

fn row(name: &str, parent: &str) -> (String, String) {
    (name.to_string(), parent.to_string())
}

#[test]
fn a_funcs_declarations_are_its_locals() {
    assert_eq!(
        mct_corpus::local_variables(&SwiftParser, "Sources/Loader.swift", "Swift", SOURCE),
        [
            // Parameters of `load`.
            row("path", "load"),
            row("data", "load"),
            row("first", "load"),
            row("second", "load"),
            row("line", "load"),
            row("key", "load"),
            row("value", "load"),
            row("cached", "load"),
            row("size", "load"),
            row("error", "load"),
            row("square", "load"),
            row("hidden", "load"),
            row("start", "init"),
            row("result", "run"),
        ]
    );
}
