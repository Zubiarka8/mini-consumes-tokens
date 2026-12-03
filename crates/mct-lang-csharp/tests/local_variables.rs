//! A method's locals are `variable`s parented to it: what its local
//! declarations (tuple deconstruction included), `foreach`, `for`, `using`,
//! `catch`, `is` patterns and `out` declarations bind, first binding only.
//! A lambda bound to a name is a `function` with its own locals; an
//! anonymous lambda's locals are the method's; a local function has its own.
//!
//! Its parameters (not a receiver) are `variable`s of it too, listed
//! before its locals.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_lang_csharp::CSharpParser;

const SOURCE: &str = r#"class Loader
{
    string Load(string path)
    {
        var data = Read(path);
        int first = 1, second = 2;
        var (x, y) = Pair();
        foreach (var line in data) { }
        for (int i = 0; i < 3; i++) { }
        using (var reader = Open()) { }
        try { } catch (Exception error) { }
        if (data is string text) { }
        Parse(out int parsed);
        Func<int, int> square = n => { var hidden = n; return n * n; };
        Run(n => { var inLambda = 1; });
        void Inner() { var nested = 1; }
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
        mct_corpus::local_variables(&CSharpParser, "src/Loader.cs", "C#", SOURCE),
        [
            // Parameters of `Load`.
            row("path", "Load"),
            row("data", "Load"),
            row("first", "Load"),
            row("second", "Load"),
            row("x", "Load"),
            row("y", "Load"),
            row("line", "Load"),
            row("i", "Load"),
            row("reader", "Load"),
            row("error", "Load"),
            row("text", "Load"),
            row("parsed", "Load"),
            row("inLambda", "Load"),
            // Parameters of `square`.
            row("n", "square"),
            row("hidden", "square"),
            row("nested", "Inner"),
        ]
    );
}
