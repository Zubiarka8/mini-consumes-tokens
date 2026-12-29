//! Packages by import path: with a `go.mod`, an import and a `pkg.F()` call
//! reach the package of that path only, never another one that shares its
//! last element.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;

use mct_core::LanguageRegistry;
use mct_index::{ExcludeSet, Index, Resolution};
use mct_lang_go::GoParser;

fn write(root: &Path, files: &[(&str, &str)]) {
    for (path, contents) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }
}

fn registry() -> LanguageRegistry {
    let mut registry = LanguageRegistry::new();
    registry.register(std::sync::Arc::new(GoParser));
    registry
}

fn indexed(files: &[(&str, &str)]) -> (tempfile::TempDir, Index) {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), files);
    let mut index = Index::open_in_memory(dir.path(), ExcludeSet::default()).unwrap();
    let report = index.reindex(&registry(), false).unwrap();
    assert!(report.issues.is_empty(), "{:?}", report.issues);
    (dir, index)
}

/// `line resolution target-files` of each call or reference to `name` made
/// in `file`.
fn uses(index: &Index, file: &str, name: &str) -> Vec<String> {
    let mut out: Vec<String> = index
        .find_references(name)
        .unwrap()
        .into_iter()
        .filter(|h| h.relative_path == file && h.kind != "imports")
        .map(|h| {
            let files: Vec<_> = h
                .candidates
                .iter()
                .map(|c| c.relative_path.as_str())
                .collect();
            let resolution = match h.resolution {
                Resolution::Resolved => "resolved",
                Resolution::Ambiguous => "ambiguous",
                _ => "none",
            };
            format!("{} {resolution} {}", h.line, files.join(","))
        })
        .collect();
    out.sort();
    out
}

fn graph(index: &Index, module: &str, depth: u32) -> (Vec<String>, Vec<String>) {
    let graph = index.dependency_graph(module, depth, 100).unwrap();
    let edges = graph
        .edges
        .iter()
        .map(|e| format!("{} -> {}", e.from, e.to))
        .collect();
    (edges, graph.external)
}

const MAIN: &str = r#"package app

import (
	"time"

	"example.com/shop/internal/yaml"
	"example.com/shop/store"
	storev2 "example.com/shop/store/v2"
	ext "third.party/yaml"
)

func Run() {
	store.New()
	storev2.New()
	yaml.Load()
	ext.Decode()
	time.Now()
}
"#;

const SHOP: &[(&str, &str)] = &[
    (
        "go.mod",
        "// the shop\nmodule example.com/shop // main\n\ngo 1.26\n",
    ),
    ("app/run.go", MAIN),
    ("store/store.go", "package store\n\nfunc New() {}\n"),
    ("store/more.go", "package store\n\nfunc More() { New() }\n"),
    ("store/v2/store.go", "package store\n\nfunc New() {}\n"),
    ("internal/yaml/yaml.go", "package yaml\n\nfunc Load() {}\n"),
    (
        "internal/yaml/decode.go",
        "package yaml\n\nfunc Decode() {}\n",
    ),
    ("clock/time.go", "package clock\n\nfunc Now() {}\n"),
];

#[test]
fn a_call_reaches_the_package_its_import_path_names() {
    let (_dir, index) = indexed(SHOP);
    assert_eq!(
        uses(&index, "app/run.go", "New"),
        [
            "13 resolved store/store.go",
            "14 resolved store/v2/store.go"
        ]
    );
    assert_eq!(
        uses(&index, "app/run.go", "Load"),
        ["15 resolved internal/yaml/yaml.go"]
    );
}

#[test]
fn a_call_into_a_third_party_or_standard_package_reaches_nothing_local() {
    let (_dir, index) = indexed(SHOP);
    assert_eq!(uses(&index, "app/run.go", "Decode"), ["16 none "]);
    assert_eq!(uses(&index, "app/run.go", "Now"), ["17 none "]);
}

#[test]
fn a_bare_call_stays_in_its_own_package() {
    let (_dir, index) = indexed(SHOP);
    assert_eq!(
        uses(&index, "store/more.go", "New"),
        ["3 resolved store/store.go"]
    );
}

#[test]
fn the_graph_has_every_package_import_and_no_other_edge() {
    let (_dir, index) = indexed(SHOP);
    let (edges, external) = graph(&index, "app", 1);
    assert_eq!(
        edges,
        [
            "app -> internal/yaml",
            "app -> store",
            "app -> store/v2/store.go"
        ]
    );
    assert!(external.contains(&"time".to_string()), "{external:?}");
    assert!(
        external.contains(&"third.party/yaml".to_string()),
        "{external:?}"
    );
}

#[test]
fn the_walk_goes_on_from_a_package_and_not_from_the_packages_below_it() {
    let (_dir, index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        (
            "cmd/main.go",
            "package main\n\nimport \"m.test/a/mid\"\n\nfunc main() { mid.F() }\n",
        ),
        (
            "mid/a.go",
            "package mid\n\nimport \"m.test/a/leaf\"\n\nfunc F() { leaf.G() }\n",
        ),
        ("mid/b.go", "package mid\n\nfunc H() {}\n"),
        (
            "mid/sub/s.go",
            "package sub\n\nimport \"m.test/a/other\"\n\nvar _ = other.X\n",
        ),
        ("leaf/leaf.go", "package leaf\n\nfunc G() {}\n"),
        ("other/other.go", "package other\n\nvar X = 1\n"),
    ]);
    let (edges, _) = graph(&index, "cmd/main.go", 5);
    assert_eq!(edges, ["cmd/main.go -> mid", "mid -> leaf/leaf.go"]);
}

#[test]
fn an_external_test_package_is_not_the_package_it_tests() {
    let (_dir, index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        ("app/app.go", "package app\n\nfunc Build() {}\n"),
        ("app/in_test.go", "package app\n\nfunc helper() { Build() }\n"),
        (
            "app/ext_test.go",
            "package app_test\n\nimport \"m.test/a/app\"\n\nfunc Build() {}\n\nfunc use() {\n\tBuild()\n\tapp.Build()\n}\n",
        ),
    ]);
    assert_eq!(
        uses(&index, "app/ext_test.go", "Build"),
        ["8 resolved app/ext_test.go", "9 resolved app/app.go"]
    );
    assert_eq!(
        uses(&index, "app/in_test.go", "Build"),
        ["3 resolved app/app.go"]
    );
}

#[test]
fn a_nested_module_goes_by_its_own_path() {
    let (_dir, index) = indexed(&[
        ("go.mod", "module \"m.test/a\"\n"),
        (
            "main.go",
            "package main\n\nimport (\n\t\"m.test/tools/gen\"\n)\n\nfunc main() {}\n",
        ),
        ("tools/go.mod", "module m.test/tools\n"),
        ("tools/gen/gen.go", "package gen\n"),
        ("other/gen/gen.go", "package gen\n"),
    ]);
    assert_eq!(
        graph(&index, "main.go", 1).0,
        ["main.go -> tools/gen/gen.go",]
    );
}

#[test]
fn without_a_go_mod_the_last_element_is_still_the_evidence() {
    let (_dir, index) = indexed(&[
        (
            "app/run.go",
            "package app\n\nimport \"example.com/shop/store\"\n\nfunc Run() { store.New() }\n",
        ),
        ("store/store.go", "package store\n\nfunc New() {}\n"),
    ]);
    assert_eq!(
        uses(&index, "app/run.go", "New"),
        ["5 resolved store/store.go"]
    );
    assert_eq!(
        graph(&index, "app/run.go", 1).0,
        ["app/run.go -> store/store.go"]
    );
}

#[test]
fn a_go_mod_that_appears_changes_or_leaves_updates_unchanged_files() {
    let (dir, mut index) = indexed(SHOP);
    let resolved = [
        "13 resolved store/store.go",
        "14 resolved store/v2/store.go",
    ];
    let manifest = dir.path().join("go.mod");

    std::fs::write(&manifest, "module example.com/renamed\n").unwrap();
    index
        .reindex_paths(&registry(), std::slice::from_ref(&manifest))
        .unwrap();
    assert_eq!(uses(&index, "app/run.go", "New"), ["13 none ", "14 none "]);

    std::fs::write(&manifest, "module example.com/shop\n").unwrap();
    index.reindex(&registry(), false).unwrap();
    assert_eq!(uses(&index, "app/run.go", "New"), resolved);
    assert!(index.relation_candidate_differences().unwrap().is_empty());

    // Settled: nothing is parsed again.
    assert_eq!(index.reindex(&registry(), false).unwrap().files_parsed, 0);

    std::fs::remove_file(&manifest).unwrap();
    index.reindex_paths(&registry(), &[manifest]).unwrap();
    assert_ne!(uses(&index, "app/run.go", "New"), resolved);
    assert!(index.relation_candidate_differences().unwrap().is_empty());
}

#[test]
fn a_package_is_found_by_path_whatever_its_name() {
    let (_dir, index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        (
            "run/run.go",
            "package run\n\nimport (\n\t\"m.test/a/api/v1\"\n\t\"m.test/a/api/v2\"\n\t\"m.test/a/go-tool\"\n)\n\nvar _ = v1.X\n",
        ),
        ("api/api.go", "package api\n"),
        ("api/v1/x.go", "package v1\n\nvar X = 1\n"),
        ("api/v2/x.go", "package v2\n\nvar X = 2\n"),
        ("go-tool/tool.go", "package tool\n"),
    ]);
    let (edges, external) = graph(&index, "run", 1);
    assert_eq!(
        edges,
        [
            "run -> api/v1/x.go",
            "run -> api/v2/x.go",
            "run -> go-tool/tool.go"
        ]
    );
    assert!(external.is_empty(), "{external:?}");
    assert_eq!(uses(&index, "run/run.go", "X"), ["9 resolved api/v1/x.go"]);
}

#[test]
fn init_and_names_used_only_as_values_are_not_dead_code() {
    let (_dir, index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        ("run/run.go", "package run\n\nimport \"m.test/a/lib\"\n\nfunc init() { println(lib.Hook) }\n\nfunc unused() {}\n"),
        ("lib/lib.go", "package lib\n\ntype Key int\n\nfunc Hook(m map[Key]int) {}\n"),
    ]);
    let dead: Vec<_> = mct_index::find_dead_code_candidates(&index, None, None)
        .unwrap()
        .into_iter()
        .map(|s| s.name)
        .collect();
    assert_eq!(dead, ["unused"]);
}

/// Go files that name the same import path share one evaluation of the
/// candidates, which must not leak what only one of the files sees.
#[test]
fn files_that_import_the_same_path_agree_with_the_view() {
    const RUN: &str = "\n\nimport \"m.test/a/store\"\n\nfunc Run() { store.New() }\n";
    let main = format!("package main{RUN}");
    let shadowing = format!("package main{RUN}\nfunc other() {{ New := 1; _ = New }}\n");
    let (dir, mut index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        ("one/a.go", &main),
        ("two/a.go", &main),
        ("three/a.go", &shadowing),
        ("store/store.go", "package store\n\nfunc New() {}\n"),
        ("old/store/store.go", "package store\n\nfunc New() {}\n"),
    ]);
    let check = |index: &Index, expected: &[&str]| {
        for file in ["one/a.go", "two/a.go", "three/a.go"] {
            let calls: Vec<_> = uses(index, file, "New")
                .into_iter()
                .filter(|u| u.starts_with("5 "))
                .collect();
            assert_eq!(calls, expected, "{file}");
        }
        assert!(index.relation_candidate_differences().unwrap().is_empty());
    };
    check(&index, &["5 resolved store/store.go"]);

    write(dir.path(), &[("store/store.go", "package store\n")]);
    index.reindex(&registry(), false).unwrap();
    check(&index, &["5 none "]);
}
