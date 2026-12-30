//! A relative specifier names one file: a same-named file of another
//! directory, in JavaScript or TypeScript, is no candidate (ERR-041).
//! `require` binds names as `import` does, and a URL names no file of the
//! repository (ERR-053).
//!
//! The projects are written to temporary directories, so their clashing
//! names never become candidates in this repository's own index.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use mct_core::LanguageRegistry;
use mct_index::{Index, Resolution};
use mct_lang_js_ts::JsTsParser;

struct Project {
    root: PathBuf,
    index: Index,
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn project(files: &[(&str, &str)]) -> Project {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let root = std::env::temp_dir().join(format!(
        "mct-lang-js-ts-paths-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    for (path, contents) in files {
        write(&root, path, contents);
    }
    let index = mct_corpus::open_fixture_indexed(&root, Arc::new(JsTsParser));
    Project { root, index }
}

fn write(root: &std::path::Path, path: &str, contents: &str) {
    let path = root.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, contents).unwrap();
}

impl Project {
    fn reindex(&mut self) {
        let mut registry = LanguageRegistry::new();
        registry.register(Arc::new(JsTsParser));
        self.index.reindex(&registry, false).unwrap();
    }

    /// How the call to `name` in `file` resolves, and the files it may reach.
    fn call(&self, file: &str, name: &str) -> (Resolution, Vec<String>) {
        let hit = self
            .index
            .find_callers(name)
            .unwrap()
            .into_iter()
            .find(|hit| hit.relative_path == file)
            .unwrap_or_else(|| panic!("no call to {name} in {file}"));
        let files = hit
            .candidates
            .iter()
            .map(|candidate| candidate.relative_path.clone())
            .collect();
        (hit.resolution, files)
    }

    fn assert_reaches(&self, file: &str, name: &str, target: &str) {
        assert_eq!(
            self.call(file, name),
            (Resolution::Resolved, vec![target.to_string()]),
            "{name} in {file}"
        );
    }

    fn imports(&self, file: &str) -> Vec<String> {
        let graph = self.index.dependency_graph(file, 1, 50).unwrap();
        graph.edges.into_iter().map(|edge| edge.to).collect()
    }
}

#[test]
fn same_named_files_of_two_projects_stay_apart() {
    let p = project(&[
        ("p1/src/app.js", "import { go } from './lib.js';\ngo();\n"),
        ("p1/src/lib.js", "export function go() {}\n"),
        ("p-2/src/app.js", "import { go } from './lib';\ngo();\n"),
        ("p-2/src/lib.js", "export function go() {}\n"),
        ("ts/src/app.ts", "import { go } from './lib.js';\ngo();\n"),
        ("ts/src/lib.ts", "export function go(): void {}\n"),
    ]);
    for (file, target) in [
        ("p1/src/app.js", "p1/src/lib.js"),
        ("p-2/src/app.js", "p-2/src/lib.js"),
        ("ts/src/app.ts", "ts/src/lib.ts"),
    ] {
        p.assert_reaches(file, "go", target);
        assert_eq!(p.imports(file), [target], "{file}");
    }
}

#[test]
fn a_directory_specifier_reaches_the_files_its_index_exports() {
    let p = project(&[
        (
            "a/main.js",
            "import { one } from './ui';\nimport { two } from './ui/index.js';\none();\ntwo();\n",
        ),
        ("a/ui/index.js", "export { one, two } from './parts.js';\n"),
        (
            "a/ui/parts.js",
            "export function one() {}\nexport function two() {}\n",
        ),
        (
            "b/ui/parts.js",
            "export function one() {}\nexport function two() {}\n",
        ),
    ]);
    p.assert_reaches("a/main.js", "one", "a/ui/parts.js");
    p.assert_reaches("a/main.js", "two", "a/ui/parts.js");
}

#[test]
fn a_required_name_reaches_its_module_only() {
    let p = project(&[
        (
            "a/main.cjs",
            "const { chk, run: go } = require('./v.cjs');\nconst v = require('./v.cjs');\n\
             const Box = require('./box.cjs');\nfunction main() {\n  chk();\n  go();\n  v.stop();\n  new Box();\n}\n",
        ),
        (
            "a/v.cjs",
            "function chk() {}\nfunction run() {}\nfunction stop() {}\nmodule.exports = { chk, run, stop };\n",
        ),
        ("a/box.cjs", "class Box {}\nmodule.exports = Box;\n"),
        (
            "b/v.cjs",
            "function chk() {}\nfunction run() {}\nfunction stop() {}\nclass Box {}\n",
        ),
    ]);
    for name in ["chk", "run", "stop"] {
        p.assert_reaches("a/main.cjs", name, "a/v.cjs");
    }
    p.assert_reaches("a/main.cjs", "Box", "a/box.cjs");
}

#[test]
fn a_required_package_never_reaches_a_repo_function() {
    let p = project(&[
        (
            "main.js",
            "const { join } = require('node:path');\nconst pad = require('left-pad');\njoin();\npad();\n",
        ),
        (
            "other.js",
            "export function join() {}\nexport function pad() {}\n",
        ),
    ]);
    for name in ["join", "pad"] {
        assert_eq!(p.call("main.js", name), (Resolution::Unresolved, vec![]));
    }
}

#[test]
fn a_required_name_bound_again_gets_no_module() {
    let p = project(&[
        (
            "main.js",
            "let f = require('./a.js');\nf = other;\nfunction g() { f(); }\n",
        ),
        ("a.js", "exports.x = 1;\n"),
        ("b.js", "export function f() {}\n"),
    ]);
    p.assert_reaches("main.js", "f", "b.js");
}

#[test]
fn a_url_import_is_external() {
    let p = project(&[
        (
            "main.js",
            "import { boot } from 'https://x.y/a.js';\nimport * as b from '//x.y/a.js';\nboot();\nb.start();\n",
        ),
        (
            "a.js",
            "export function boot() {}\nexport function start() {}\n",
        ),
    ]);
    assert_eq!(p.call("main.js", "boot"), (Resolution::External, vec![]));
    assert_eq!(p.call("main.js", "start"), (Resolution::External, vec![]));
    assert!(p.imports("main.js").is_empty());
}

#[test]
fn an_import_follows_its_file_when_only_the_target_changes() {
    let mut p = project(&[
        ("p1/app.js", "import { go } from './lib.js';\ngo();\n"),
        ("p1/lib.js", "export function go() {}\n"),
        ("p2/lib.js", "export function go() {}\n"),
    ]);
    p.assert_reaches("p1/app.js", "go", "p1/lib.js");

    std::fs::rename(p.root.join("p1/lib.js"), p.root.join("p1/lib.ts")).unwrap();
    p.reindex();
    p.assert_reaches("p1/app.js", "go", "p1/lib.ts");
    assert_eq!(p.imports("p1/app.js"), ["p1/lib.ts"]);

    std::fs::remove_file(p.root.join("p1/lib.ts")).unwrap();
    p.reindex();
    assert_eq!(p.call("p1/app.js", "go"), (Resolution::Unresolved, vec![]));
    assert!(p.imports("p1/app.js").is_empty());

    write(&p.root, "p1/lib/index.js", "export function go() {}\n");
    p.reindex();
    p.assert_reaches("p1/app.js", "go", "p1/lib/index.js");
}
