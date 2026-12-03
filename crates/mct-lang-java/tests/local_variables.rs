//! A method's locals are `variable`s parented to it: what its local
//! declarations, enhanced `for`, `catch` and try-with-resources bind, first
//! binding only. A lambda's locals are the method's; a local or anonymous
//! class's are not.
//!
//! Its parameters (not a receiver) are `variable`s of it too, listed
//! before its locals.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_lang_java::JavaParser;

const SOURCE: &str = r#"class Loader {
    private int count;

    Loader(int count) {
        int doubled = count * 2;
    }

    String load(String path, int retries) {
        String data = read(path), extra = null;
        for (String line : data.lines()) {}
        for (int i = 0; i < retries; i++) {}
        try (Reader reader = open(path)) {
            data = reader.read();
        } catch (IOException error) {
            int code = 1;
        }
        Runnable task = () -> { int hidden = 1; };
        Object anon = new Object() { int field = 1; };
        return data;
    }
}
"#;

fn row(name: &str, parent: &str) -> (String, String) {
    (name.to_string(), parent.to_string())
}

#[test]
fn a_methods_declarations_are_its_locals() {
    assert_eq!(
        mct_corpus::local_variables(&JavaParser, "src/Loader.java", "Java", SOURCE),
        [
            // Parameters of `Loader`.
            row("count", "Loader"),
            row("doubled", "Loader"),
            // Parameters of `load`.
            row("path", "load"),
            row("retries", "load"),
            row("data", "load"),
            row("extra", "load"),
            row("line", "load"),
            row("i", "load"),
            row("reader", "load"),
            row("error", "load"),
            row("code", "load"),
            row("task", "load"),
            row("hidden", "load"),
            row("anon", "load"),
        ]
    );
}
