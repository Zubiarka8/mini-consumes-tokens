//! What an imported name is not: a generator beside the package, a package
//! whose directory only contains the path, or a local symbol that shares a
//! name with something of another module.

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
    assert!(index.relation_candidate_differences().unwrap().is_empty());
    (dir, index)
}

/// `line target-files` of each call to `name` in `file`; no file when it
/// reaches nothing, `?` before the files of an ambiguous one.
fn calls(index: &Index, file: &str, name: &str) -> Vec<String> {
    let mut out: Vec<String> = index
        .find_references(name)
        .unwrap()
        .into_iter()
        .filter(|h| h.relative_path == file && h.kind == "calls")
        .map(|h| {
            let files: Vec<_> = h
                .candidates
                .iter()
                .map(|c| c.relative_path.as_str())
                .collect();
            let doubt = if h.resolution == Resolution::Ambiguous {
                "?"
            } else {
                ""
            };
            format!("{} {doubt}{}", h.line, files.join(","))
        })
        .collect();
    out.sort();
    out
}

fn graph(index: &Index, module: &str) -> Vec<String> {
    let graph = index.dependency_graph(module, 5, 100).unwrap();
    assert!(!graph.truncated);
    graph
        .edges
        .iter()
        .map(|e| format!("{} {} -> {}", e.depth, e.from, e.to))
        .collect()
}

const FOO: &[(&str, &str)] = &[
    ("go.mod", "module m.test/a\n"),
    (
        "main.go",
        "package main\n\nimport \"m.test/a/foo\"\n\nfunc main() { foo.Run() }\n",
    ),
    (
        "foo/foo.go",
        "package foo\n\nimport \"m.test/a/leaf\"\n\nfunc Run() { leaf.F() }\n",
    ),
    (
        "leaf/leaf.go",
        "package leaf\n\nimport \"m.test/a/deep\"\n\nfunc F() { deep.G() }\n",
    ),
    ("deep/deep.go", "package deep\n\nfunc G() {}\n"),
    (
        "spec/spec.go",
        "package spec\n\nimport \"m.test/a/foo\"\n\nfunc S() { foo.Run() }\n",
    ),
];

const GENERATOR: (&str, &str) = (
    "foo/gen.go",
    "//go:build ignore\n\npackage main\n\nimport \"m.test/a/spec\"\n\nfunc Run() { spec.S() }\n\nfunc main() { Run() }\n",
);

const FOO_GRAPH: [&str; 3] = [
    "1 main.go -> foo/foo.go",
    "2 foo/foo.go -> leaf/leaf.go",
    "3 leaf/leaf.go -> deep/deep.go",
];

#[test]
fn a_generator_is_not_part_of_the_package_beside_it() {
    let files: Vec<_> = FOO.iter().copied().chain([GENERATOR]).collect();
    let (_dir, index) = indexed(&files);
    assert_eq!(graph(&index, "main.go"), FOO_GRAPH);
    assert_eq!(calls(&index, "main.go", "Run"), ["5 foo/foo.go"]);
    assert_eq!(calls(&index, "spec/spec.go", "Run"), ["5 foo/foo.go"]);
    // The generator still sees its own names and its own imports.
    assert_eq!(calls(&index, "foo/gen.go", "Run"), ["9 foo/gen.go"]);
    assert_eq!(calls(&index, "foo/gen.go", "S"), ["7 spec/spec.go"]);
}

#[test]
fn a_generator_stays_out_of_a_package_of_several_files() {
    let files: Vec<_> = FOO
        .iter()
        .copied()
        .chain([
            GENERATOR,
            ("foo/more.go", "package foo\n\nfunc More() { Run() }\n"),
        ])
        .collect();
    let (_dir, index) = indexed(&files);
    assert_eq!(
        graph(&index, "main.go"),
        [
            "1 main.go -> foo",
            "2 foo -> leaf/leaf.go",
            "3 leaf/leaf.go -> deep/deep.go"
        ]
    );
    assert_eq!(calls(&index, "foo/more.go", "Run"), ["3 foo/foo.go"]);
}

#[test]
fn a_generator_that_comes_changes_and_leaves_equals_a_fresh_index() {
    let (dir, mut index) = indexed(FOO);
    // As the watcher reports it: the temporary directory may be a symlink.
    let generator = dir.path().canonicalize().unwrap().join(GENERATOR.0);
    let as_package = GENERATOR
        .1
        .replace("package main", "package foo")
        .replace("Run", "gen");
    for contents in [
        Some(GENERATOR.1),
        Some(&as_package),
        Some(GENERATOR.1),
        None,
    ] {
        match contents {
            Some(contents) => std::fs::write(&generator, contents).unwrap(),
            None => std::fs::remove_file(&generator).unwrap(),
        }
        let report = index
            .reindex_paths(&registry(), std::slice::from_ref(&generator))
            .unwrap();
        assert_eq!(report.files_parsed, usize::from(contents.is_some()));
        assert!(index.relation_candidate_differences().unwrap().is_empty());
        let mut fresh = Index::open_in_memory(dir.path(), ExcludeSet::default()).unwrap();
        fresh.reindex(&registry(), false).unwrap();
        assert_eq!(graph(&index, "main.go"), graph(&fresh, "main.go"));
        assert_eq!(
            graph(&index, "main.go") == FOO_GRAPH,
            contents != Some(as_package.as_str())
        );
        assert_eq!(calls(&index, "main.go", "Run"), ["5 foo/foo.go"]);
        // Settled: a full run finds no file whose identity is out of date.
        index.reindex(&registry(), false).unwrap();
        assert_eq!(index.reindex(&registry(), false).unwrap().files_parsed, 0);
    }
}

#[test]
fn a_command_is_imported_only_by_its_own_external_test() {
    let (_dir, index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        (
            "cmd/x/x.go",
            "package main\n\nfunc Run() {}\n\nfunc main() {}\n",
        ),
        (
            "cmd/x/x_test.go",
            "package main_test\n\nimport cmd \"m.test/a/cmd/x\"\n\nfunc use() { cmd.Run() }\n",
        ),
    ]);
    assert_eq!(calls(&index, "cmd/x/x_test.go", "Run"), ["5 cmd/x/x.go"]);
}

#[test]
fn a_directory_that_contains_the_import_path_is_not_the_package() {
    let (_dir, index) = indexed(&[
        ("go.mod", "module app\n"),
        (
            "main.go",
            "package main\n\nimport (\n\t\"app/store\"\n\t\"dep.test/bar\"\n)\n\nfunc main() {\n\tstore.New()\n\tbar.Do()\n}\n",
        ),
        ("store/store.go", "package store\n\nfunc New() {}\n"),
        ("examples/app/store/s.go", "package store\n\nfunc New() {}\n"),
        ("testdata/src/dep.test/bar/bar.go", "package bar\n\nfunc Do() {}\n"),
    ]);
    assert_eq!(calls(&index, "main.go", "New"), ["9 store/store.go"]);
    assert_eq!(calls(&index, "main.go", "Do"), ["10 "]);
    assert_eq!(graph(&index, "main.go"), ["1 main.go -> store/store.go"]);
}

#[test]
fn a_package_named_unlike_its_directory_is_still_the_imported_one() {
    let (_dir, index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        (
            "run/run.go",
            "package run\n\nimport (\n\t\"m.test/a/go-tool\"\n\t\"third.party/json-patch\"\n\t\"third.party/yaml.v3\"\n)\n\nfunc Run() {\n\tyaml.Unmarshal()\n\tjsonpatch.Apply()\n\ttool.Start()\n}\n",
        ),
        ("go-tool/tool.go", "package tool\n\nfunc Start() {}\n"),
        (
            "local/local.go",
            "package local\n\nfunc Unmarshal() {}\n\nfunc Apply() {}\n\nfunc Start() {}\n",
        ),
    ]);
    assert_eq!(calls(&index, "run/run.go", "Unmarshal"), ["10 "]);
    assert_eq!(calls(&index, "run/run.go", "Apply"), ["11 "]);
    assert_eq!(calls(&index, "run/run.go", "Start"), ["12 go-tool/tool.go"]);
}

#[test]
fn a_function_that_reuses_an_import_name_does_not_hide_the_import_elsewhere() {
    let (_dir, index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        (
            "app/app.go",
            r#"package app

import (
	"time"

	"m.test/a/item"
	"third.party/assert"
)

func Check() {
	assert := assert.New()
	assert.Equal()
	time.Unix()
}

func Other(items []item.Item) {
	time := 1
	_ = time
	for _, item := range items {
		item := item.Copy()
		_ = item
	}
}
"#,
        ),
        (
            "item/item.go",
            "package item\n\ntype Item struct{}\n\nfunc (Item) Copy() Item { return Item{} }\n",
        ),
        (
            "local/local.go",
            "package local\n\nfunc New() {}\n\nfunc Unix() {}\n",
        ),
    ]);
    assert_eq!(calls(&index, "app/app.go", "New"), ["11 "]);
    assert_eq!(calls(&index, "app/app.go", "Unix"), ["13 "]);
    // The loop variable is a value: its method is found as before.
    assert_eq!(calls(&index, "app/app.go", "Copy"), ["20 item/item.go"]);
}

#[test]
fn a_method_of_an_imported_type_is_not_one_of_a_local_type_with_its_name() {
    let (_dir, index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        (
            "app/app.go",
            r#"package app

import (
	"time"

	"m.test/a/clock"
	"m.test/nested/watch"
	ext "third.party/clock"
)

type App struct {
	far  ext.Clock
	near clock.Clock
	next *watch.Watch
	at   time.Time
}

func (a *App) Run(local clock.Clock) {
	a.far.Now()
	a.near.Now()
	a.next.Tick()
	a.at.Round()
	local.Base()
}
"#,
        ),
        (
            "clock/clock.go",
            "package clock\n\nimport \"m.test/a/base\"\n\ntype Clock struct{ base.Embedded }\n\nfunc (Clock) Now() {}\n",
        ),
        (
            "base/base.go",
            "package base\n\ntype Embedded struct{}\n\nfunc (Embedded) Base() {}\n",
        ),
        ("nested/go.mod", "module m.test/nested\n"),
        (
            "nested/watch/watch.go",
            "package watch\n\ntype Watch struct{}\n\nfunc (*Watch) Tick() {}\n",
        ),
        (
            "other/other.go",
            "package other\n\ntype Watch struct{}\n\nfunc (Watch) Tick() {}\n\ntype Time struct{}\n\nfunc (Time) Round() {}\n",
        ),
    ]);
    assert_eq!(
        calls(&index, "app/app.go", "Now"),
        ["19 ", "20 clock/clock.go"]
    );
    assert_eq!(
        calls(&index, "app/app.go", "Tick"),
        ["21 nested/watch/watch.go"]
    );
    assert_eq!(calls(&index, "app/app.go", "Round"), ["22 "]);
    assert_eq!(calls(&index, "app/app.go", "Base"), ["23 base/base.go"]);
}

/// `store` is the last element of one import and the usual name of another,
/// which really is `gostore`.
const TWO_STORES: &str =
    "import (\n\t\"m.test/a/store\"\n\t\"third.party/go-store\"\n)\n\nfunc Use() {\n\tstore.New()\n}\n\nvar Made store.Made\n";

#[test]
fn the_usual_name_of_an_import_never_overrides_an_exact_one() {
    let caller = format!("package app\n\n{TWO_STORES}");
    let same_name = format!("package store\n\n{TWO_STORES}\nfunc New() {{}}\n\ntype Made int\n");
    let (_dir, index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        ("app/app.go", &caller),
        ("dup/store/dup.go", &same_name),
        (
            "store/store.go",
            "package store\n\nfunc New() {}\n\ntype Made int\n",
        ),
        ("old/store/store.go", "package store\n\nfunc New() {}\n"),
    ]);
    for file in ["app/app.go", "dup/store/dup.go"] {
        assert_eq!(calls(&index, file, "New"), ["9 store/store.go"], "{file}");
        let made: Vec<_> = index
            .find_references("Made")
            .unwrap()
            .into_iter()
            .filter(|h| h.relative_path == file && h.line == 12)
            .flat_map(|h| h.candidates)
            .map(|c| c.relative_path)
            .collect();
        assert_eq!(made, ["store/store.go"], "{file}");
    }
}

#[test]
fn a_name_two_imports_may_bind_is_the_one_that_has_it_not_the_files_own_package() {
    for (first, second) in [
        // Both end in the name: one package must be called something else.
        ("m.test/a/one/store", "m.test/a/two/store"),
        // Both have it as their usual name.
        ("m.test/a/one/go-store", "m.test/a/two/store.v2"),
    ] {
        let caller = format!(
            "package store\n\nimport (\n\t\"{first}\"\n\t\"{second}\"\n)\n\nfunc New() {{}}\n\nfunc Use() {{\n\tstore.New()\n}}\n"
        );
        let path = |import: &str| format!("{}/s.go", import.trim_start_matches("m.test/a/"));
        let (one, two) = (path(first), path(second));
        let (_dir, index) = indexed(&[
            ("go.mod", "module m.test/a\n"),
            ("caller/store/c.go", &caller),
            (&one, "package store\n\nfunc New() {}\n"),
            (&two, "package other\n\nfunc New() {}\n"),
        ]);
        assert_eq!(
            calls(&index, "caller/store/c.go", "New"),
            [format!("11 {one}")]
        );
    }
}

#[test]
fn a_variable_with_the_usual_name_of_an_import_is_the_variable() {
    let (_dir, index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        (
            "app/app.go",
            "package app\n\nimport \"third.party/go-store\"\n\ntype Repo struct{}\n\nfunc (Repo) Load() {}\n\nvar store = Repo{}\n\nfunc Use() {\n\tstore.Load()\n\tgostore.New()\n}\n",
        ),
        ("other/other.go", "package other\n\ntype Other struct{}\n\nfunc (Other) Load() {}\n"),
    ]);
    assert_eq!(calls(&index, "app/app.go", "Load"), ["12 app/app.go"]);
}

#[test]
fn a_grouped_variable_is_seen_like_a_single_one() {
    let (_dir, index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        (
            "app/app.go",
            "package app\n\nimport (\n\t\"sync\"\n\n\t\"third.party/go-store\"\n)\n\ntype Repo struct{}\n\nfunc (Repo) Load() {}\n\nvar (\n\tother = 1\n\tstore = Repo{}\n\tmu    sync.Mutex\n)\n\nfunc Use() {\n\tstore.Load()\n\tmu.Lock()\n\tgostore.New(other)\n}\n",
        ),
        (
            "local/local.go",
            "package local\n\ntype Other struct{}\n\nfunc (Other) Load() {}\n\nfunc (Other) Lock() {}\n",
        ),
    ]);
    assert_eq!(calls(&index, "app/app.go", "Load"), ["20 app/app.go"]);
    assert_eq!(calls(&index, "app/app.go", "Lock"), ["21 "]);
}

/// `go-store` in this module: `package gostore`, with a function named like
/// the methods below.
const GOSTORE: (&str, &str) = (
    "go-store/s.go",
    "package gostore\n\nfunc Load() {}\n\nfunc New() {}\n",
);

#[test]
fn an_import_is_not_a_name_its_package_does_not_have() {
    // `store` is a variable of another file, and the imported package has a
    // `Load` of its own.
    let (_dir, mut index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        GOSTORE,
        (
            "app/app.go",
            "package app\n\nimport \"m.test/a/go-store\"\n\nfunc Use() {\n\tstore.Load()\n\tgostore.New()\n}\n",
        ),
        (
            "app/vars.go",
            "package app\n\ntype Repo struct{}\n\nfunc (Repo) Load() {}\n\nvar store = Repo{}\n",
        ),
        // A directory whose name is an identifier proves no more.
        ("cache/c.go", "package caching\n\nfunc Load() {}\n"),
        (
            "web/web.go",
            "package web\n\nimport \"m.test/a/cache\"\n\nfunc Use() {\n\tcache.Load()\n\tcaching.Load()\n}\n",
        ),
        ("web/vars.go", "package web\n\nimport \"sync\"\n\nvar cache sync.Map\n"),
        ("z/z.go", "package z\n\nfunc New() {}\n"),
    ]);
    assert_eq!(calls(&index, "app/app.go", "Load"), ["6 "]);
    assert_eq!(calls(&index, "app/app.go", "New"), ["7 go-store/s.go"]);
    assert_eq!(calls(&index, "web/web.go", "Load")[0], "6 ");

    // The package takes the usual name: now `store` is the import.
    write(
        index.root(),
        &[("go-store/s.go", "package store\n\nfunc Load() {}\n")],
    );
    index.reindex(&registry(), false).unwrap();
    assert!(index.relation_candidate_differences().unwrap().is_empty());
    assert_eq!(calls(&index, "app/app.go", "Load"), ["6 go-store/s.go"]);
}

#[test]
fn a_type_or_constant_of_the_file_is_not_an_import() {
    let (_dir, index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        GOSTORE,
        (
            "typ/typ.go",
            "package typ\n\nimport \"m.test/a/go-store\"\n\ntype store struct{}\n\nfunc (store) Load() {}\n\nfunc Use() {\n\tstore.Load(store{})\n\tgostore.New()\n}\n",
        ),
        (
            "con/con.go",
            "package con\n\nimport \"m.test/a/go-store\"\n\ntype kind int\n\nfunc (kind) Dump() {}\n\nconst (\n\tother = 1\n\tstore = kind(2)\n)\n\nfunc Use() {\n\tstore.Dump()\n\tgostore.New()\n}\n",
        ),
        // Another type's method of the same name.
        ("z/z.go", "package z\n\ntype Z struct{}\n\nfunc (Z) Load() {}\n"),
    ]);
    assert_eq!(calls(&index, "typ/typ.go", "Load"), ["10 typ/typ.go"]);
    assert_eq!(calls(&index, "con/con.go", "Dump"), ["15 con/con.go"]);
}

#[test]
fn a_local_of_a_function_value_does_not_hide_an_import() {
    let (_dir, index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        ("store/s.go", "package store\n\nfunc New() int { return 1 }\n"),
        (
            "app/app.go",
            "package app\n\nimport \"m.test/a/store\"\n\nvar run = func() int {\n\tstore := 1\n\treturn store\n}\n\nfunc Use() { store.New() }\n",
        ),
        ("z/z.go", "package z\n\nfunc New() {}\n"),
    ]);
    assert_eq!(calls(&index, "app/app.go", "New"), ["10 store/s.go"]);
}

#[test]
fn a_name_inside_an_import_path_may_be_the_package() {
    let user = |import: &str| {
        format!("package app\n\nimport \"{import}\"\n\nfunc Use() {{\n\tyaml.New()\n}}\n")
    };
    let own = user("m.test/a/goyaml.v2");
    let foreign = user("third.party/goyaml.v2");
    let shadowed = format!("{own}\ntype R struct{{}}\n\nfunc (R) New() {{}}\n\nvar yaml = R{{}}\n");
    let (_dir, index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        ("goyaml.v2/y.go", "package yaml\n\nfunc New() {}\n"),
        ("own/app.go", &own),
        ("foreign/app.go", &foreign),
        ("shadowed/app.go", &shadowed),
    ]);
    assert_eq!(calls(&index, "own/app.go", "New"), ["6 goyaml.v2/y.go"]);
    assert_eq!(calls(&index, "foreign/app.go", "New"), ["6 "]);
    assert_eq!(
        calls(&index, "shadowed/app.go", "New"),
        ["6 shadowed/app.go"]
    );
}

#[test]
fn a_generic_call_with_type_arguments_goes_to_its_package() {
    let caller = |import: &str| {
        format!(
            "package app\n\nimport (\n\t\"slices\"\n\n\t\"{import}\"\n)\n\nfunc Use() {{\n\tlo.Map[int](1)\n\tlo.Map[int, string](1)\n\tlo.Map[int](1, 2)\n\tslices.Map[int](nil)\n}}\n\nfunc Rebind() {{\n\tlo := lo.Map[int](1)\n\t_ = lo\n}}\n"
        )
    };
    let own = caller("m.test/a/lo");
    let foreign = caller("third.party/lo");
    let (_dir, index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        ("lo/lo.go", "package lo\n\nfunc Map[T any](t T) T { return t }\n"),
        ("local/l.go", "package local\n\nfunc Map[T any](t T) T { return t }\n"),
        ("own/app.go", &own),
        ("foreign/app.go", &foreign),
        // A bare one is this package's, and a value's is no import's.
        (
            "bare/app.go",
            "package bare\n\nimport \"m.test/a/lo\"\n\ntype Tab struct{}\n\nfunc Map[T any](t T) T { return t }\n\nfunc Use() { Map[int](1) }\n\nfunc Tables(lo Tab) { lo.Map[i](1) }\n\nvar i int\n\nvar _ = lo.Map[int]\n",
        ),
    ]);
    let line = |n: u32, target: &str| format!("{n} {target}");
    let expected = |target: &str| {
        vec![
            line(10, target),
            line(11, target),
            line(13, ""),
            line(17, target),
        ]
    };
    assert_eq!(calls(&index, "own/app.go", "Map"), expected("lo/lo.go"));
    assert_eq!(calls(&index, "foreign/app.go", "Map"), expected(""));
    assert_eq!(
        calls(&index, "bare/app.go", "Map"),
        ["11 ", "9 bare/app.go"]
    );
    // `f[int](1, 2)` may index a table of functions: a use, not a call.
    let used: Vec<_> = index
        .find_references("Map")
        .unwrap()
        .into_iter()
        .filter(|h| h.kind == "references")
        .map(|h| {
            let files: Vec<_> = h
                .candidates
                .iter()
                .map(|c| c.relative_path.clone())
                .collect();
            format!("{}:{} {}", h.relative_path, h.line, files.join(","))
        })
        .collect();
    assert_eq!(
        used,
        [
            "bare/app.go:15 lo/lo.go",
            "foreign/app.go:12 ",
            "own/app.go:12 lo/lo.go"
        ]
    );
}

#[test]
fn a_package_may_be_named_by_its_version_directory() {
    let caller = |import: &str, name: &str| {
        format!(
            "package app\n\nimport \"{import}\"\n\nfunc Use(s {name}.S) {{\n\t{name}.New()\n\ts.Run()\n\t_ = {name}.Max\n}}\n"
        )
    };
    let version =
        "package v2\n\nfunc New() {}\n\ntype S struct{}\n\nfunc (S) Run() {}\n\nconst Max = 1\n";
    let named = version.replace("package v2", "package lib");
    let own = caller("m.test/a/api/v2", "v2");
    let suffix = caller("m.test/a/lib/v2", "lib");
    let foreign = caller("third.party/api/v2", "v2");
    // The package is `lib`, so `v2` here is a variable of another file.
    let other = caller("m.test/a/lib/v2", "v2");
    let (_dir, index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        ("api/v2/a.go", version),
        ("lib/v2/l.go", &named),
        ("own/app.go", &own),
        ("suffix/app.go", &suffix),
        ("foreign/app.go", &foreign),
        ("other/app.go", &other),
    ]);
    let targets = |file: &str, name: &str| -> Vec<String> {
        index
            .find_references(name)
            .unwrap()
            .into_iter()
            .filter(|h| h.relative_path == file)
            .map(|h| {
                let files: Vec<_> = h
                    .candidates
                    .iter()
                    .map(|c| c.relative_path.clone())
                    .collect();
                format!("{} {}", h.line, files.join(","))
            })
            .collect()
    };
    for (file, target) in [
        ("own/app.go", "api/v2/a.go"),
        ("suffix/app.go", "lib/v2/l.go"),
        ("foreign/app.go", ""),
        ("other/app.go", ""),
    ] {
        assert_eq!(targets(file, "New"), [format!("6 {target}")], "{file}");
        assert_eq!(targets(file, "Max"), [format!("8 {target}")], "{file}");
        assert_eq!(targets(file, "S"), [format!("5 {target}")], "{file}");
    }
    // Within the module only the type's name is evidence.
    assert_eq!(
        calls(&index, "own/app.go", "Run"),
        ["7 ?api/v2/a.go,lib/v2/l.go"]
    );
    assert_eq!(calls(&index, "foreign/app.go", "Run"), ["7 "]);
}

#[test]
fn a_name_several_imports_may_bind_never_leaves_them() {
    let caller = |imports: [&str; 2], name: &str| {
        format!(
            "package app\n\nimport (\n\t\"{}\"\n\t\"{}\"\n)\n\nfunc Use() {{\n\t{name}.New()\n}}\n",
            imports[0], imports[1]
        )
    };
    let foreign = caller(["third.party/a/v2", "third.party/b/v2"], "v2");
    let mixed = caller(["third.party/a/v2", "m.test/a/api/v2"], "v2");
    let partly = caller(["third.party/goyaml.v2", "third.party/myyaml.v3"], "yaml");
    let partly_own = caller(["third.party/goyaml.v2", "m.test/a/myyaml.v3"], "yaml");
    let (_dir, index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        ("api/v2/a.go", "package v2\n\nfunc New() {}\n"),
        ("other/v2/o.go", "package v2\n\nfunc New() {}\n"),
        ("myyaml.v3/y.go", "package yaml\n\nfunc New() {}\n"),
        ("foreign/app.go", &foreign),
        ("mixed/app.go", &mixed),
        ("partly/app.go", &partly),
        ("partlyown/app.go", &partly_own),
    ]);
    assert_eq!(calls(&index, "foreign/app.go", "New"), ["9 "]);
    assert_eq!(calls(&index, "mixed/app.go", "New"), ["9 api/v2/a.go"]);
    assert_eq!(calls(&index, "partly/app.go", "New"), ["9 "]);
    assert_eq!(
        calls(&index, "partlyown/app.go", "New"),
        ["9 myyaml.v3/y.go"]
    );
}

#[test]
fn an_alias_wins_over_the_directory_of_another_import() {
    let (_dir, index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        ("api/v2/a.go", "package v2\n\nfunc New() {}\n"),
        ("base/b.go", "package base\n\nfunc New() {}\n"),
        (
            "app/app.go",
            "package app\n\nimport (\n\t\"m.test/a/api/v2\"\n\tapi \"m.test/a/base\"\n)\n\nfunc Use() {\n\tapi.New()\n\tv2.New()\n}\n",
        ),
    ]);
    assert_eq!(
        calls(&index, "app/app.go", "New"),
        ["10 api/v2/a.go", "9 base/b.go"]
    );
}

#[test]
fn a_local_hides_a_type_of_the_file() {
    let (_dir, index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        (
            "app/app.go",
            "package app\n\ntype item struct{}\n\nfunc (item) Run() {}\n\nfunc mk() Other { return Other{} }\n\nfunc Use() {\n\titem := mk()\n\titem.Run()\n}\n\nfunc Expr() { item.Run(item{}) }\n\nfunc Switch(x any) {\n\tswitch item := x.(type) {\n\tcase Other:\n\t\titem.Run()\n\t}\n}\n",
        ),
        ("app/other.go", "package app\n\ntype Other struct{}\n\nfunc (Other) Run() {}\n"),
    ]);
    assert_eq!(
        calls(&index, "app/app.go", "Run"),
        [
            "11 ?app/app.go,app/other.go",
            "14 app/app.go",
            "19 ?app/app.go,app/other.go"
        ]
    );
}
