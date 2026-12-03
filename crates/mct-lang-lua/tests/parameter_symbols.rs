//! A named function's parameters are `variable`s parented to it, before its
//! locals: `function f(a, b)`, `local function`, `M.f = function(x)`, a
//! table field `f = function(x)` and a method `M:f(x)`, whose implicit
//! `self` declares nothing. `...` has no name; an anonymous function has no
//! symbol, so its parameters are not indexed.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_lang_lua::LuaParser;

const SOURCE: &str = r#"local M = {}

function M.load(path, retries, ...)
  local data = path
  return data
end

local function helper(n)
  return n
end

M.save = function(item)
  return item
end

function M:run(task)
  each(function(callback) return callback end)
  return task
end

local T = {
  close = function(handle) return handle end,
}

return M
"#;

#[test]
fn a_named_functions_parameters_are_its_variables() {
    let rows = mct_corpus::local_variables(&LuaParser, "module.lua", "Lua", SOURCE);
    let row = |name: &str, parent: &str| (name.to_string(), parent.to_string());
    assert_eq!(
        rows,
        [
            row("path", "load"),
            row("retries", "load"),
            row("data", "load"),
            row("n", "helper"),
            row("item", "save"),
            row("task", "run"),
            row("handle", "close"),
        ]
    );
}
