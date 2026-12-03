//! A `def`'s locals are `variable`s parented to it: the first binding of
//! each name by assignment (tuple targets included), `for` target,
//! `with … as` or walrus. A parameter assigned again, `global`/`nonlocal`
//! names, `_`, and what a nested `def`, lambda or class binds are not its
//! locals; a nested `def` has its own.
//!
//! Its parameters (not a receiver) are `variable`s of it too, listed
//! before its locals.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_lang_python::PythonParser;

const SOURCE: &str = r#"COUNT = 0

def load(path, retries=3, *args, mode: str = "r", **options):
    global COUNT
    COUNT = 1
    path = path.strip()
    data, size = read(path)
    data = data.upper()
    _ = size
    for line in data:
        pass
    with open(path) as handle:
        pass
    if (found := search(data)):
        pass
    def inner():
        hidden = 1
    square = lambda n: n * n
    class Local:
        attr = 1
    return data

class Loader:
    def run(self):
        result = self.go()
        return result
"#;

fn row(name: &str, parent: &str) -> (String, String) {
    (name.to_string(), parent.to_string())
}

#[test]
fn a_functions_bindings_are_its_locals() {
    assert_eq!(
        mct_corpus::local_variables(&PythonParser, "src/loader.py", "Python", SOURCE),
        [
            // Parameters of `load`.
            row("path", "load"),
            row("retries", "load"),
            row("args", "load"),
            row("mode", "load"),
            row("options", "load"),
            row("data", "load"),
            row("size", "load"),
            row("line", "load"),
            row("handle", "load"),
            row("found", "load"),
            row("square", "load"),
            row("hidden", "inner"),
            row("result", "run"),
        ]
    );
}
