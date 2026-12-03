//! A func's locals are `variable`s parented to it: what its `:=` and `var`
//! declarations, declaring `range` and `select` clauses and type-switch
//! aliases bind, first binding only. A `:=` that reuses a parameter or
//! named result is not a new local; `_` binds nothing; a function
//! literal's locals are the func's.
//!
//! Its parameters (not a receiver) are `variable`s of it too, listed
//! before its locals.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_lang_go::GoParser;

const SOURCE: &str = r#"package loader

var limit = 10

func Load(path string) (count int, err error) {
	data := read(path)
	first, second := split(data)
	var total, extra int
	for i, line := range data {
	}
	for _, line = range data {
	}
	if value, ok := cache[path]; ok {
	}
	switch typed := data.(type) {
	}
	select {
	case msg := <-events:
		_ = msg
	}
	path, err := clean(path)
	square := func(n int) int {
		hidden := n * n
		return hidden
	}
	return
}

func (l *Loader) Run() {
	result := l.next()
	_ = result
}
"#;

fn row(name: &str, parent: &str) -> (String, String) {
    (name.to_string(), parent.to_string())
}

#[test]
fn a_funcs_declarations_are_its_locals() {
    assert_eq!(
        mct_corpus::local_variables(&GoParser, "loader/loader.go", "Go", SOURCE),
        [
            // Parameters of `Load`.
            row("path", "Load"),
            row("data", "Load"),
            row("first", "Load"),
            row("second", "Load"),
            row("total", "Load"),
            row("extra", "Load"),
            row("i", "Load"),
            row("line", "Load"),
            row("value", "Load"),
            row("ok", "Load"),
            row("typed", "Load"),
            row("msg", "Load"),
            row("square", "Load"),
            row("hidden", "Load"),
            row("result", "Run"),
        ]
    );
}
