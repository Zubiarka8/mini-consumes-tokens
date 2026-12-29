//! Constants, variables and functions used as values, and types named in
//! signatures: each use is a reference to the package's declaration, unless
//! the enclosing function binds the name.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{LanguageParser, RelationKind, SourceFile};
use mct_lang_go::GoParser;

/// `name@line` of every reference in `source`.
fn references(source: &str) -> Vec<String> {
    let parsed = GoParser
        .parse(&SourceFile {
            relative_path: "app/run.go".to_string(),
            contents: source.to_string(),
        })
        .unwrap();
    parsed
        .relations
        .iter()
        .filter(|r| r.kind == RelationKind::References)
        .map(|r| format!("{}@{}", r.to_name, r.location.line))
        .collect()
}

#[test]
fn a_package_name_used_as_a_value_is_a_reference() {
    let source = "package app\n\nfunc run(n int) int {\n\tif n > Limit {\n\t\treturn total\n\t}\n\tregister(handler, []any{other}, map[string]any{\"k\": keyed})\n\treturn table[n]\n}\n";
    assert_eq!(
        references(source),
        [
            "Limit@4",
            "total@5",
            "handler@7",
            "other@7",
            "keyed@7",
            "table@8"
        ]
    );
}

#[test]
fn a_member_of_an_imported_package_is_a_reference() {
    let source = "package app\n\nimport (\n\t\"net/http\"\n\t\"m.test/kinds\"\n\tk \"m.test/other\"\n\t\"third.party/yaml.v3\"\n)\n\nfunc run() {\n\tuse(kinds.A, k.B, http.StatusOK, yaml.Node)\n\tkinds.Call()\n\tkinds.Generic[int](1)\n}\n";
    assert_eq!(references(source), ["A@11", "B@11", "Node@11"]);
}

#[test]
fn a_name_the_function_binds_is_not_the_packages() {
    for body in [
        "func run(x int) { use(x) }",
        "func run() (x int) { use(x); return x }",
        "func run() { x := 1; use(x) }",
        "func run() { var x, y = 1, 2; use(x, y) }",
        "func run() { const x = 1; use(x) }",
        "func run() { for x := range 3 { use(x) } }",
        "func run(a any) { switch x := a.(type) { case int: use(x) } }",
        "func run(c chan int) { select { case x := <-c: use(x) } }",
        "func run() { call(func(x int) { use(x) }) }",
        "var f = func(x int) { use(x) }",
        "var t = map[string]any{\"k\": func(x int) int { return x }}",
        "type S struct{ x int }\n\nvar s = S{x: 1}",
        "func run() { x: for { break x } }",
        "func run[T any](a T) { use(nil, true, iota, len) }",
    ] {
        let found = references(&format!("package app\n\n{body}\n"));
        assert!(
            !found.iter().any(|r| r.starts_with("x@")
                || r.starts_with("y@")
                || r.starts_with("nil")
                || r.starts_with("true")
                || r.starts_with("iota")
                || r.starts_with("len")),
            "{body}: {found:?}"
        );
    }
}

#[test]
fn a_closure_in_an_initializer_binds_its_own_names_only() {
    let source = "package app\n\nvar t = []any{func(x int) int { return x + base }, x}\n";
    assert_eq!(references(source), ["base@3", "x@3"]);
}

#[test]
fn types_in_interface_methods_and_closures_are_references() {
    let source = "package app\n\ntype Store interface {\n\tGet(k Key) (*Item, error)\n}\n\nfunc run() {\n\tuse(func(c Cart) Price { return 0 }, map[Key]Item{}, []Item{})\n}\n";
    assert_eq!(
        references(source),
        ["Key@4", "Item@4", "Cart@8", "Price@8", "Key@8", "Item@8", "Item@8"]
    );
}

#[test]
fn types_named_inside_expressions_and_type_declarations_are_references_once() {
    let source = "package app\n\ntype IDs []ID\n\nfunc run() {\n\tvar a Cart = Cart{}\n\t_ = make(map[Key]Item)\n\t_ = new(Conn)\n\t_ = []struct{ in Input }{{}}\n\t_ = []byte(a)\n\tPick[Kind](a)\n\tMix[Kind, Other](a)\n}\n";
    assert_eq!(
        references(source),
        [
            "ID@3", "Cart@6", "Cart@6", "Key@7", "Item@7", "Conn@8", "Input@9", "Kind@11",
            "Kind@12", "Other@12"
        ]
    );
}

#[test]
fn a_callee_with_type_arguments_is_recorded_as_a_call_or_a_reference() {
    let parsed = GoParser
        .parse(&SourceFile {
            relative_path: "app/run.go".to_string(),
            contents: "package app\n\nfunc run() {\n\tOne[int](1)\n\tNone[int]()\n\tTwo[int, string](1, 2)\n\tMany[int](1, 2)\n\tpkg[i](j)\n}\n".to_string(),
        })
        .unwrap();
    for name in ["One", "None", "Two", "Many", "pkg"] {
        let kinds: Vec<_> = parsed
            .relations
            .iter()
            .filter(|r| r.to_name == name)
            .map(|r| r.kind)
            .collect();
        assert_eq!(kinds.len(), 1, "{name}: {kinds:?}");
    }
}

#[test]
fn a_variable_named_like_part_of_an_import_path_is_a_reference() {
    let source = "package app\n\nimport (\n\t\"database/sql\"\n\t\"log/slog\"\n\tkinds \"m.test/store\"\n\t\"m.test/data/base2\"\n)\n\nfunc run() {\n\tlog.Info()\n\tbase.Get()\n\tdatabase.Get()\n\tuse(store.Name, data.Name, sql.ErrNoRows, slog.LevelInfo)\n}\n";
    assert_eq!(
        references(source),
        ["log@11", "base@12", "database@13", "store@14", "data@14"]
    );
}

#[test]
fn a_name_an_import_binds_is_not_a_variable() {
    let source = "package app\n\n// #include <stdio.h>\nimport \"C\"\nimport (\n\t\"image/shop/store\"\n\t\"math/rand/v2\"\n\tk \"m.test/kinds\"\n\t\"m.test/yaml/v3\"\n\t\"third.party/goyaml.v2\"\n\t\"third.party/json-patch\"\n\t\"unsafe\"\n)\n\nfunc run() {\n\tC.puts()\n\tstore.New()\n\trand.Int()\n\tk.New()\n\tyaml.New()\n\tgoyaml.New()\n\tjsonpatch.New()\n\tunsafe.Pointer()\n}\n";
    assert_eq!(references(source), [""; 0]);
}

#[test]
fn a_variable_wins_over_an_import_whose_name_only_contains_it() {
    let source = "package app\n\nimport \"third.party/goyaml.v2\"\n\ntype R struct{ N int }\n\nvar yaml = R{}\n\nfunc run() {\n\tuse(yaml.N)\n}\n";
    assert_eq!(references(source), ["R@7", "yaml@10"]);
}
