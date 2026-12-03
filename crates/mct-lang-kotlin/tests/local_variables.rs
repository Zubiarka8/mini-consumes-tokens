//! A `fun`'s locals are `variable`s parented to it: what its `val`/`var`
//! declarations (destructuring included), `for` loops and `catch` clauses
//! bind, first binding only. `val f = { … }` is a `function` with its own
//! locals, as a local `fun` is; any other lambda's locals are the
//! function's.
//!
//! Its parameters (not a receiver) are `variable`s of it too, listed
//! before its locals.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_lang_kotlin::KotlinParser;

const SOURCE: &str = r#"val LIMIT = 10

fun load(path: String): String {
    val data = read(path)
    var (first, second) = split(data)
    for (line in data.lines()) {}
    for ((key, value) in pairs) {}
    try {
        val opened = open(path)
    } catch (error: Exception) {
        val code = 1
    }
    val square = { n: Int -> val hidden = n * n }
    pairs.forEach { pair -> val inLambda = pair }
    fun inner() {
        val nested = 1
    }
    return data
}

class Loader {
    fun run(): Int {
        val result = go()
        return result
    }
}
"#;

fn row(name: &str, parent: &str) -> (String, String) {
    (name.to_string(), parent.to_string())
}

#[test]
fn a_functions_declarations_are_its_locals() {
    assert_eq!(
        mct_corpus::local_variables(&KotlinParser, "src/Loader.kt", "Kotlin", SOURCE),
        [
            // Parameters of `load`.
            row("path", "load"),
            row("data", "load"),
            row("first", "load"),
            row("second", "load"),
            row("line", "load"),
            row("key", "load"),
            row("value", "load"),
            row("opened", "load"),
            row("error", "load"),
            row("code", "load"),
            row("inLambda", "load"),
            // Parameters of `square`.
            row("n", "square"),
            row("hidden", "square"),
            row("nested", "inner"),
            row("result", "run"),
        ]
    );
}
