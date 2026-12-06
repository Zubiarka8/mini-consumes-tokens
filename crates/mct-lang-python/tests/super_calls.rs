//! `super().m()` in a method calls `m` on the class's base, never the
//! method of the class itself. With one base, the call is qualified by that
//! base: a project base links to its method (or the nearest ancestor's), an
//! imported base links to nothing in the project. With no base, the base is
//! `object`, so the call is external. Several bases keep name evidence.
//!
//! The project is written to a temporary directory, so its names never
//! become candidates in this repository's own index.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use mct_index::Resolution;
use mct_lang_python::PythonParser;

const SOURCE: &str = "\
from lib import Ext


class Base:
    def save(self):
        pass


class Child(Base):
    def save(self):
        super().save()


class Grandchild(Child):
    def close(self):
        super().save()


class Widget(Ext):
    def save(self):
        super().save()


class Plain:
    def __init__(self):
        super().__init__()
";

/// `super` bound by the file (here a parameter) may be anything.
const REBOUND: &str = "\
class Store:
    def save(self):
        pass


class Local(Store):
    def save(self, super):
        super().save()
";

/// `(resolution, candidate lines)` of every `name` hit in `file` at `line`.
fn hits(file: &str, name: &str, line: u32) -> Vec<(Resolution, Vec<u32>)> {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root =
        std::env::temp_dir().join(format!("mct-python-super-{}-{unique}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("app.py"), SOURCE).unwrap();
    std::fs::write(root.join("local.py"), REBOUND).unwrap();
    let index = mct_corpus::open_fixture_indexed(&root, Arc::new(PythonParser));
    let out = index
        .find_references(name)
        .unwrap()
        .into_iter()
        .filter(|h| h.relative_path == file && h.line == line)
        .map(|h| {
            let mut lines: Vec<u32> = h.candidates.iter().map(|c| c.line).collect();
            lines.sort_unstable();
            (h.resolution, lines)
        })
        .collect();
    std::fs::remove_dir_all(root).ok();
    out
}

#[test]
fn super_reaches_the_project_base_not_the_class_itself() {
    assert_eq!(
        hits("app.py", "save", 11),
        vec![(Resolution::Resolved, vec![5])]
    );
}

#[test]
fn super_reaches_an_inherited_method_through_the_base() {
    // `Child` overrides `save`, so `Grandchild`'s base call reaches it.
    assert_eq!(
        hits("app.py", "save", 16),
        vec![(Resolution::Resolved, vec![10])]
    );
}

#[test]
fn super_with_an_imported_base_has_no_project_candidate() {
    let found = hits("app.py", "save", 21);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].1.is_empty(), "{found:?}");
}

#[test]
fn super_with_no_base_is_external() {
    assert_eq!(
        hits("app.py", "__init__", 26),
        vec![(Resolution::External, vec![])]
    );
}

#[test]
fn a_rebound_super_proves_nothing() {
    let found = hits("local.py", "save", 8);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, Resolution::Ambiguous, "{found:?}");
}
