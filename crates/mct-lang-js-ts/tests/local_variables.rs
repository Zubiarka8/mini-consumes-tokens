//! A function's locals are `variable`s parented to it: what its `let`,
//! `const` and `var` declarations and `for (const … of …)` loops bind,
//! destructuring included, first binding only. A declarator bound to an
//! arrow function is a `function` instead, a nested function has its own
//! locals, and an anonymous callback's locals are the enclosing
//! function's, as its calls are.
//!
//! Its parameters (not a receiver) are `variable`s of it too, listed
//! before its locals.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_lang_js_ts::JsTsParser;

const SOURCE: &str = r#"const LIMIT = 10;

export function load(path: string, retries = 3) {
  const data = read(path);
  let { size, meta: info, ...rest } = data;
  var [first, , last = 0] = data.items;
  for (const item of data.items) {}
  for (let i = 0; i < 3; i++) {}
  const helper = () => {
    const hidden = 1;
  };
  data.items.forEach((entry) => {
    const doubled = entry * 2;
  });
  let data2;
  return data;
}

class Loader {
  run() {
    const result = this.go();
    return result;
  }
}
"#;

fn row(name: &str, parent: &str) -> (String, String) {
    (name.to_string(), parent.to_string())
}

#[test]
fn a_functions_declarations_are_its_locals() {
    assert_eq!(
        mct_corpus::local_variables(&JsTsParser, "src/loader.ts", "TypeScript", SOURCE),
        [
            // Parameters of `load`.
            row("path", "load"),
            row("retries", "load"),
            row("data", "load"),
            row("size", "load"),
            row("info", "load"),
            row("rest", "load"),
            row("first", "load"),
            row("last", "load"),
            row("item", "load"),
            row("i", "load"),
            row("data2", "load"),
            row("hidden", "helper"),
            row("doubled", "load"),
            row("result", "run"),
        ]
    );
}
