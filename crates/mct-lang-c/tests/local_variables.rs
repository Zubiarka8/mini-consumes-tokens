//! A function's locals are `variable`s parented to it: every name its
//! declarations bind, through pointer, array and function-pointer
//! declarators, `for` initializers included, first binding only. A local
//! prototype declares a function, not a variable.
//!
//! Its parameters (not a receiver) are `variable`s of it too, listed
//! before its locals.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_lang_c::CParser;

const SOURCE: &str = r#"static int limit = 10;

int load(const char *path, int retries) {
    int count = 0, *cursor, buffer[16];
    int (*callback)(int);
    int helper(int);
    for (int i = 0; i < retries; i++) {
        int count = i;
        char line[80];
    }
    return count;
}

void run(void) {
    double result = 1.0;
}
"#;

fn row(name: &str, parent: &str) -> (String, String) {
    (name.to_string(), parent.to_string())
}

#[test]
fn a_functions_declarations_are_its_locals() {
    assert_eq!(
        mct_corpus::local_variables(&CParser, "src/loader.c", "C", SOURCE),
        [
            // Parameters of `load`.
            row("path", "load"),
            row("retries", "load"),
            row("count", "load"),
            row("cursor", "load"),
            row("buffer", "load"),
            row("callback", "load"),
            row("i", "load"),
            row("line", "load"),
            row("result", "run"),
        ]
    );
}
