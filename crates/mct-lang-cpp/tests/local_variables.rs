//! A function's locals are `variable`s parented to it: what its
//! declarations (structured bindings and RAII objects included), range-`for`
//! loops, `catch` clauses and `if` initializers bind, first binding only. A
//! lambda bound to a name is a `function` with its own locals; an anonymous
//! lambda's locals are the function's.
//!
//! Its parameters (not a receiver) are `variable`s of it too, listed
//! before its locals.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_lang_cpp::CppParser;

const SOURCE: &str = r#"int limit = 10;

int load(const std::string& path) {
    auto [first, second] = split(path);
    for (const auto& item : items) {}
    try {
        open(path);
    } catch (const std::exception& error) {}
    std::lock_guard<std::mutex> lock(mutex_);
    int& ref = first;
    if (auto it = find(path); it) {}
    auto square = [](int n) { int hidden = n; return n * n; };
    run([&](int y) { int inLambda = y; });
    return first;
}

class Loader {
public:
    int run() {
        int result = go();
        return result;
    }
};
"#;

fn row(name: &str, parent: &str) -> (String, String) {
    (name.to_string(), parent.to_string())
}

#[test]
fn a_functions_declarations_are_its_locals() {
    assert_eq!(
        mct_corpus::local_variables(&CppParser, "src/loader.cpp", "C++", SOURCE),
        [
            // Parameters of `load`.
            row("path", "load"),
            row("first", "load"),
            row("second", "load"),
            row("item", "load"),
            row("error", "load"),
            row("lock", "load"),
            row("ref", "load"),
            row("it", "load"),
            row("inLambda", "load"),
            // Parameters of `square`.
            row("n", "square"),
            row("hidden", "square"),
            row("result", "run"),
        ]
    );
}
