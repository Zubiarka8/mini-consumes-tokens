//! A shell function's locals are `variable`s parented to it: the names its
//! `local`, `declare` and `typeset` commands declare, first binding only.
//! `declare -g`, `export`, `readonly`, a plain assignment and a `for`
//! variable set globals, so they are not locals.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_lang_bash::BashParser;

const SOURCE: &str = r#"LIMIT=10

load() {
  local path="$1" count
  declare -r mode=ro
  typeset -a items=(a b)
  local path=again
  declare -g shared=1
  export exported=1
  plain=1
  for item in "${items[@]}"; do :; done
}

run() {
  local result
}
"#;

fn row(name: &str, parent: &str) -> (String, String) {
    (name.to_string(), parent.to_string())
}

#[test]
fn a_functions_local_declarations_are_its_locals() {
    assert_eq!(
        mct_corpus::local_variables(&BashParser, "scripts/setup.sh", "Bash", SOURCE),
        [
            row("path", "load"),
            row("count", "load"),
            row("mode", "load"),
            row("items", "load"),
            row("result", "run"),
        ]
    );
}
