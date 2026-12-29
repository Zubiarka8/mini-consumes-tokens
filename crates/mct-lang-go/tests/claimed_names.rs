//! A name that several imports of a file may bind: `v2` beside `b/v2` and
//! `c/v2`. Go binds it to the one whose `package` clause has that name,
//! wherever in the repository that package is.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;

use mct_core::LanguageRegistry;
use mct_index::{ExcludeSet, Index};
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
    index.reindex(&registry(), false).unwrap();
    (dir, index)
}

/// `line target-files` of each use of `name` in `file`.
fn uses(index: &Index, file: &str, name: &str) -> Vec<String> {
    let mut out: Vec<String> = index
        .find_references(name)
        .unwrap()
        .into_iter()
        .filter(|h| h.relative_path == file)
        .map(|h| {
            let files: Vec<_> = h
                .candidates
                .iter()
                .map(|c| c.relative_path.as_str())
                .collect();
            format!("{} {}", h.line, files.join(","))
        })
        .collect();
    out.sort();
    out
}

/// A package with one of everything a caller can name.
fn package(name: &str) -> String {
    format!("package {name}\n\nfunc New() {{}}\n\nconst Max = 1\n\ntype T struct{{}}\n\nfunc (T) Hit() {{}}\n")
}

/// Uses `name` on lines 8 to 11, through `imports`.
fn caller(imports: [&str; 2], name: &str) -> String {
    format!(
        "package app\n\nimport (\n\t\"{}\"\n\t\"{}\"\n)\n\nfunc Use(t {name}.T) {{\n\t{name}.New()\n\tt.Hit()\n\t_ = {name}.Max\n}}\n",
        imports[0], imports[1]
    )
}

fn assert_all(index: &Index, file: &str, target: &str) {
    for (name, line) in [("T", 8), ("New", 9), ("Hit", 10), ("Max", 11)] {
        assert_eq!(
            uses(index, file, name),
            [format!("{line} {target}")],
            "{file} {name}"
        );
    }
}

/// The index, after one more run, answers as a fresh one does.
fn assert_as_fresh(root: &Path, index: &Index, files: &[&str]) {
    assert!(index.relation_candidate_differences().unwrap().is_empty());
    let mut fresh = Index::open_in_memory(root, ExcludeSet::default()).unwrap();
    fresh.reindex(&registry(), false).unwrap();
    for file in files {
        for name in ["T", "New", "Hit", "Max"] {
            assert_eq!(
                uses(index, file, name),
                uses(&fresh, file, name),
                "{file} {name}"
            );
        }
    }
}

#[test]
fn a_package_of_a_sibling_module_is_found_in_either_order() {
    let first = caller(["sib.test/b/v2", "sib.test/c/v2"], "v2");
    let second = caller(["sib.test/c/v2", "sib.test/b/v2"], "v2");
    // The other import is in the caller's own module.
    let beside_own = caller(["sib.test/store", "m.test/a/store/v2"], "store");
    let own = caller(["sib.test/c/v2", "m.test/a/store/v2"], "v2");
    let (_dir, index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        ("store/v2/s.go", &package("v2")),
        ("sib/go.mod", "module sib.test\n"),
        ("sib/b/v2/b.go", &package("v2")),
        ("sib/c/v2/c.go", &package("c")),
        ("sib/store/s.go", &package("store")),
        ("first/app.go", &first),
        ("second/app.go", &second),
        ("besideown/app.go", &beside_own),
        ("own/app.go", &own),
    ]);
    assert_all(&index, "first/app.go", "sib/b/v2/b.go");
    assert_all(&index, "second/app.go", "sib/b/v2/b.go");
    assert_all(&index, "besideown/app.go", "sib/store/s.go");
    for (name, line) in [("T", 8), ("New", 9), ("Max", 11)] {
        assert_eq!(
            uses(&index, "own/app.go", name),
            [format!("{line} store/v2/s.go")],
            "{name}"
        );
    }
}

#[test]
fn a_name_none_of_the_imported_packages_has_reaches_nothing() {
    // Both imports are in the repository and neither is called `v2`, so
    // the name is a variable of another file.
    let inside = caller(["m.test/a/b/v2", "m.test/a/c/v2"], "v2");
    let sibling = caller(["sib.test/c/v2", "m.test/a/c/v2"], "v2");
    let foreign = caller(["third.party/b/v2", "sib.test/c/v2"], "v2");
    let (_dir, index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        ("b/v2/b.go", &package("b")),
        ("c/v2/c.go", &package("c")),
        ("sib/go.mod", "module sib.test\n"),
        ("sib/c/v2/c.go", &package("c")),
        ("decoy/v2/d.go", &package("v2")),
        ("inside/app.go", &inside),
        ("sibling/app.go", &sibling),
        ("foreign/app.go", &foreign),
    ]);
    for file in ["inside/app.go", "sibling/app.go", "foreign/app.go"] {
        assert_all(&index, file, "");
    }
}

#[test]
fn two_imported_packages_of_one_name_stay_ambiguous() {
    let source = caller(["m.test/a/b/v2", "sib.test/c/v2"], "v2");
    let (_dir, index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        ("b/v2/b.go", &package("v2")),
        ("sib/go.mod", "module sib.test\n"),
        ("sib/c/v2/c.go", &package("v2")),
        ("app/app.go", &source),
    ]);
    assert_all(&index, "app/app.go", "b/v2/b.go,sib/c/v2/c.go");
}

#[test]
fn the_import_meant_follows_changes_in_files_the_caller_does_not_hold() {
    let source = caller(["sib.test/c/v2", "sib.test/b/v2"], "v2");
    let files = ["app/app.go"];
    let (dir, mut index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        ("app/app.go", &source),
        ("decoy/v2/d.go", &package("v2")),
    ]);
    let root = dir.path().to_path_buf();
    assert_all(&index, "app/app.go", "");

    // The sibling module comes.
    write(
        &root,
        &[
            ("sib/go.mod", "module sib.test\n"),
            ("sib/b/v2/b.go", &package("v2")),
            ("sib/c/v2/c.go", &package("c")),
        ],
    );
    index.reindex(&registry(), false).unwrap();
    assert_all(&index, "app/app.go", "sib/b/v2/b.go");
    assert_as_fresh(&root, &index, &files);

    // The packages swap names, reported as single files.
    write(
        &root,
        &[
            ("sib/b/v2/b.go", &package("b")),
            ("sib/c/v2/c.go", &package("v2")),
        ],
    );
    let changed = ["sib/b/v2/b.go".into(), "sib/c/v2/c.go".into()];
    index.reindex_paths(&registry(), &changed).unwrap();
    assert_all(&index, "app/app.go", "sib/c/v2/c.go");
    assert_as_fresh(&root, &index, &files);

    // The module is renamed, and the import names it no more.
    write(&root, &[("sib/go.mod", "module other.test\n")]);
    index
        .reindex_paths(&registry(), &["sib/go.mod".into()])
        .unwrap();
    assert_all(&index, "app/app.go", "");
    assert_as_fresh(&root, &index, &files);

    // It comes back, and then the package goes.
    write(&root, &[("sib/go.mod", "module sib.test\n")]);
    index.reindex(&registry(), false).unwrap();
    assert_all(&index, "app/app.go", "sib/c/v2/c.go");
    std::fs::remove_file(root.join("sib/c/v2/c.go")).unwrap();
    index
        .reindex_paths(&registry(), &["sib/c/v2/c.go".into()])
        .unwrap();
    assert_all(&index, "app/app.go", "");
    assert_as_fresh(&root, &index, &files);
}

#[test]
fn a_change_in_the_calling_file_alone_is_settled() {
    let (dir, mut index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        ("sib/go.mod", "module sib.test\n"),
        ("sib/b/v2/b.go", &package("v2")),
        ("sib/c/v2/c.go", &package("c")),
        ("decoy/v2/d.go", &package("v2")),
        ("app/app.go", "package app\n"),
    ]);
    let root = dir.path().to_path_buf();
    let app = ["app/app.go"];
    let first = caller(["sib.test/c/v2", "sib.test/b/v2"], "v2");
    let second = caller(["sib.test/b/v2", "sib.test/c/v2"], "v2");

    // The first edit brings the ambiguous imports, the second swaps them.
    write(&root, &[("app/app.go", &first)]);
    index
        .reindex_paths(&registry(), &app.map(Into::into))
        .unwrap();
    assert_all(&index, "app/app.go", "sib/b/v2/b.go");
    assert_as_fresh(&root, &index, &app);
    write(&root, &[("app/app.go", &second)]);
    index.reindex(&registry(), false).unwrap();
    assert_all(&index, "app/app.go", "sib/b/v2/b.go");
    assert_as_fresh(&root, &index, &app);

    // Those edits left the imports known: a package's change reaches them.
    write(&root, &[("sib/b/v2/b.go", &package("b"))]);
    index
        .reindex_paths(&registry(), &["sib/b/v2/b.go".into()])
        .unwrap();
    assert_all(&index, "app/app.go", "");
    assert_as_fresh(&root, &index, &app);
}

#[test]
fn a_package_renamed_one_file_at_a_time_reaches_uses_of_the_other_files_names() {
    // Only `new.go` changes, so no name of `types.go` does: the caller's
    // `t.Hit()` is computed again because its import changed, or not at all.
    let source = caller(["sib.test/c/v2", "sib.test/b/v2"], "v2");
    let (dir, mut index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        ("sib/go.mod", "module sib.test\n"),
        ("sib/b/v2/new.go", "package b\n\nfunc New() {}\n"),
        (
            "sib/b/v2/types.go",
            "package b\n\ntype T struct{}\n\nfunc (T) Hit() {}\n",
        ),
        ("app/app.go", &source),
    ]);
    let root = dir.path().to_path_buf();
    let hit = |index: &Index| uses(index, "app/app.go", "Hit");
    assert_eq!(hit(&index), ["10 "]);

    let rename = |file: &str, from: &str, to: &str| {
        let path = root.join(file);
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(path, text.replace(from, to)).unwrap();
    };
    rename("sib/b/v2/new.go", "package b", "package v2");
    index
        .reindex_paths(&registry(), &["sib/b/v2/new.go".into()])
        .unwrap();
    assert_eq!(hit(&index), ["10 sib/b/v2/types.go"]);
    assert_as_fresh(&root, &index, &["app/app.go"]);

    rename("sib/b/v2/new.go", "package v2", "package b");
    index.reindex(&registry(), false).unwrap();
    assert_eq!(hit(&index), ["10 "]);
    assert_as_fresh(&root, &index, &["app/app.go"]);
}

#[test]
fn an_ignored_file_does_not_give_its_directory_a_second_name() {
    // `c/v2` is `package c`; its generator says `package v2`.
    let generator = format!("//go:build ignore\n\n{}", package("v2"));
    let first = caller(["sib.test/b/v2", "sib.test/c/v2"], "v2");
    let second = caller(["sib.test/c/v2", "sib.test/b/v2"], "v2");
    let (dir, mut index) = indexed(&[
        ("go.mod", "module m.test/a\n"),
        ("sib/go.mod", "module sib.test\n"),
        ("sib/b/v2/b.go", &package("v2")),
        ("sib/b/v2/b_test.go", "package v2_test\n"),
        ("sib/c/v2/c.go", &package("c")),
        ("sib/c/v2/gen.go", &generator),
        ("decoy/v2/d.go", &package("v2")),
        ("first/app.go", &first),
        ("second/app.go", &second),
    ]);
    let files = ["first/app.go", "second/app.go"];
    for file in files {
        assert_all(&index, file, "sib/b/v2/b.go");
    }
    // Both directories hold two names: nothing tells which one is meant.
    write(dir.path(), &[("sib/b/v2/gen.go", "package main2\n")]);
    index.reindex(&registry(), false).unwrap();
    for file in files {
        let new = uses(&index, file, "New");
        assert_eq!(new, ["9 decoy/v2/d.go,sib/b/v2/b.go,sib/c/v2/gen.go"]);
    }
    assert_as_fresh(dir.path(), &index, &files);
}
