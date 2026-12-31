//! Names a file binds itself mean that binding, never a namesake elsewhere,
//! and a function used by name is used, wherever its definition stands.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use mct_index::Index;
use mct_lang_lua::LuaParser;

fn with_index(name: &str, files: &[(&str, &str)], check: impl FnOnce(&Index)) {
    let root = std::env::temp_dir().join(format!("mct-lua-{name}-{}", std::process::id()));
    for (path, source) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, source).unwrap();
    }
    let index = mct_corpus::open_fixture_indexed(&root, Arc::new(LuaParser));
    check(&index);
    std::fs::remove_dir_all(root).unwrap();
}

/// `path:line kind resolution targets` of every reference to `name`.
fn uses(index: &Index, name: &str) -> Vec<String> {
    let mut hits: Vec<String> = index
        .find_references(name)
        .unwrap()
        .into_iter()
        .map(|h| {
            let targets: Vec<String> = h
                .candidates
                .iter()
                .map(|c| format!("{}:{}", c.relative_path, c.line))
                .collect();
            format!(
                "{}:{} {} {:?} {}",
                h.relative_path,
                h.line,
                h.kind,
                h.resolution,
                targets.join(",")
            )
        })
        .collect();
    hits.sort();
    hits
}

fn dead(index: &Index) -> Vec<String> {
    mct_index::find_dead_code_candidates(index, None, None)
        .unwrap()
        .into_iter()
        .map(|c| c.name)
        .collect()
}

#[test]
fn a_call_means_the_binding_in_scope_and_not_a_namesake() {
    let a = r#"local M = {}
local function run(x) return x end
function M.start() return M.go(run(1)) end
function M.go(run) return run(2) end
local type = type
function M.kind(x) return type(x) end
return M
"#;
    let b = "local M = {}\nlocal run = 1\nlocal type = 2\nfunction M.go() end\nreturn M\n";
    with_index("scope", &[("a.lua", a), ("b.lua", b)], |index| {
        assert_eq!(
            uses(index, "run"),
            [
                "a.lua:3 calls Resolved a.lua:2",
                "a.lua:4 calls Resolved a.lua:4",
            ]
        );
        assert_eq!(uses(index, "go"), ["a.lua:3 calls Resolved a.lua:4"]);
        assert_eq!(uses(index, "type"), ["a.lua:6 calls Resolved a.lua:5"]);
    });
}

#[test]
fn a_local_copied_from_a_namesake_keeps_the_other_definition() {
    let a = "local function wrap(t)\n  local save = t.save\n  return save(1)\nend\nreturn wrap\n";
    let b = "local B = {}\nfunction B.save() end\nreturn B\n";
    with_index("forward", &[("a.lua", a), ("b.lua", b)], |index| {
        let hits = uses(index, "save");
        assert!(hits.iter().any(|h| h.contains("b.lua:2")), "{hits:?}");
    });
}

#[test]
fn a_function_used_by_name_is_not_dead() {
    let source = r#"local later, unused_slot
local function start() timer(later); return later() end
later = function() return 1 end
local by_value = function() end
local left = function() end
local right = function() end
local operand = function() end
local key = function() end
local curried = function() return start end
local bulk = function() end
function on_event() end
local function never() end
register(by_value, cond and left or right, pattern / operand)
slots[key(1)] = 1
curried(1)(2)
slots[cond] = function() end
do
  local Hidden = {}
  function make() return setmetatable({}, Hidden) end
  Hidden.__index = Hidden
end
local Alone = {}
Alone.__index = Alone
register(make, on_event, (bulk))
"#;
    with_index("dead", &[("main.lua", source)], |index| {
        assert_eq!(
            uses(index, "later"),
            [
                "main.lua:2 calls Resolved main.lua:3",
                "main.lua:2 references Resolved main.lua:3",
            ]
        );
        assert_eq!(dead(index), ["never", "Alone"]);
    });
}

#[test]
fn a_member_used_as_a_value_or_through_a_string_key_is_referenced() {
    let util = r#"local M = {}
M["quoted"] = function() end
function M.cmp(a, b) return a < b end
function M.sort(list) table.sort(list, M.cmp) end
return M
"#;
    let main = r#"local util = require("app.util")
local Set = require("app.Set")
util["quoted"]()
table.sort({}, util.cmp)
Set(1)
"#;
    let set = "local Set = {}\nSet.__index = Set\nreturn Set\n";
    let files = [
        ("app/util.lua", util),
        ("app/Set.lua", set),
        ("other/Set.lua", set),
        (
            "other/util.lua",
            "local M = {}\nfunction M.cmp() end\nreturn M\n",
        ),
        ("main.lua", main),
    ];
    with_index("member", &files, |index| {
        assert_eq!(
            uses(index, "quoted"),
            ["main.lua:3 calls Resolved app/util.lua:2"]
        );
        assert_eq!(
            uses(index, "cmp"),
            [
                "app/util.lua:4 references Resolved app/util.lua:3",
                "main.lua:4 references Resolved app/util.lua:3",
            ]
        );
        let hits = uses(index, "Set");
        assert!(
            hits.contains(&"main.lua:5 calls Resolved app/Set.lua:1".to_string()),
            "{hits:?}"
        );
    });
}

#[test]
fn a_nested_local_function_means_the_one_of_its_own_function() {
    let source = r#"local M = {}
local function one()
  local function helper() end
  helper()
end
local function two()
  local helper = function() end
  helper()
  register(helper)
end
M.three = function()
  local function helper() end
  helper()
end
local T = { four = function()
  local function helper() end
  helper()
end }
return { one, two, M, T }
"#;
    with_index("nested", &[("main.lua", source)], |index| {
        assert_eq!(
            uses(index, "helper"),
            [
                "main.lua:13 calls Resolved main.lua:12",
                "main.lua:17 calls Resolved main.lua:16",
                "main.lua:4 calls Resolved main.lua:3",
                "main.lua:8 calls Resolved main.lua:7",
                "main.lua:9 references Resolved main.lua:7",
            ]
        );
    });
}

#[test]
fn an_unused_nested_function_is_dead_beside_a_used_namesake() {
    let source = r#"local function one()
  local function helper() end
  helper()
end
local function two()
  local function helper() end
end
return { one, two }
"#;
    with_index("nested-dead", &[("main.lua", source)], |index| {
        let lines: Vec<(String, u32)> = mct_index::find_dead_code_candidates(index, None, None)
            .unwrap()
            .into_iter()
            .map(|c| (c.name, c.line))
            .collect();
        assert_eq!(lines, [("helper".to_string(), 6)]);
    });
}

#[test]
fn a_callback_parameter_is_never_an_outer_namesake() {
    let source = r#"local function each(cb)
  walk(function(cb) cb(1) end)
  return cb(2)
end
local function inner(cb)
  local function nested(cb) return cb(3) end
  return nested(cb)
end
return { each, inner }
"#;
    with_index("callback", &[("main.lua", source)], |index| {
        assert_eq!(
            uses(index, "cb"),
            [
                "main.lua:2 calls Unresolved ",
                "main.lua:3 calls Resolved main.lua:1",
                "main.lua:6 calls Resolved main.lua:6",
            ]
        );
    });
}
