//! Which type a Java name means, and what counts as a use of a type, through
//! the real parse -> SQLite -> query pipeline: an import, a qualified name or
//! the file's own package tells same-named types apart, and a type reached
//! only as a qualifier, in a pattern, a bound or an annotation is not dead.
//!
//! The project is written to a temporary directory, so its clashing names
//! never become candidates in this repository's own index. Every file
//! compiles with `javac --release 21`.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::sync::Arc;

use mct_index::{Index, RelationHit, Resolution};
use mct_lang_java::JavaParser;

const FILES: &[(&str, &str)] = &[
    (
        "a/p/Item.java",
        "package a.p;
public class Item extends a.b.Base {
    public Item() { }
    public void hit() { }
    public static void make() { }
}
",
    ),
    (
        "a/q/Item.java",
        "package a.q;
public class Item {
    public void hit() { }
    public static void make() { }
}
",
    ),
    (
        "a/b/Base.java",
        "package a.b;
public class Base {
    public void inherited() { }
    public static class Item { public void hit() { } }
}
",
    ),
    (
        "a/c/Explicit.java",
        "package a.c;
import a.p.Item;
class Explicit {
    void explicit(Item i) { i.hit(); Item.make(); new Item(); i.inherited(); }
}
",
    ),
    (
        "a/c/Named.java",
        "package a.c;
class Named {
    void named(a.q.Item i) { a.q.Item.make(); new a.q.Item(); }
}
",
    ),
    (
        "a/c/Mixed.java",
        "package a.c;
import a.p.Item;
class Mixed {
    void mixed(a.q.Item i) { i.hit(); }
}
",
    ),
    (
        "a/p/Same.java",
        "package a.p;
class Same {
    void same(Item i) { i.hit(); }
}
",
    ),
    (
        "a/p/Inherits.java",
        "package a.p;
class Inherits extends a.b.Base {
    void inherits(Item i) { i.hit(); }
}
",
    ),
    (
        "a/c/Wild.java",
        "package a.c;
import a.p.*;
class Wild {
    void wild(Item i) { i.hit(); }
}
",
    ),
    (
        "a/u/Uses.java",
        "package a.u;
import static a.v.ByStatic.helper;
import java.util.function.Supplier;

class ByMethod { static int m() { return 1; } }
class ByConstant { static final int LIMIT = 1; }
class ByStaticRef { static void z() { } }
class ByNew { }
class ByAnnotation { }
class ByBound { }
class ByTypeArg { }
class BySuperArg { }
class ByNewArg { }
class ByComponent { }
record ByPattern(int v) { }
class Holder { record ByNested(int v) { } enum Color { RED } }
interface Tagged { Class<?> value(); }
@interface Tag { Class<?> value(); }
class OnlySelf { static void a() { OnlySelf.b(); } static void b() { } }
class Unused { }

record Pair(ByComponent left, int right) { }

@Tag(ByAnnotation.class)
public class Uses<T extends ByBound> extends java.util.ArrayList<BySuperArg> {
    static final int URL = 3;
    int run(Object o) {
        Runnable r = ByStaticRef::z;
        Supplier<Object> s = ByNew::new;
        Object l = java.util.List.<ByTypeArg>of();
        Object n = new java.util.ArrayList<ByNewArg>();
        if (o instanceof ByPattern(int v)) { return v; }
        if (o instanceof Holder.ByNested(int v)) { return v; }
        String c = Holder.Color.RED.name();
        return ByMethod.m() + ByConstant.LIMIT + helper() + Integer.valueOf(URL).hashCode();
    }
    public static void main(String[] args) { new Uses<ByBound>().run(new Pair(null, 1)); }
}
",
    ),
    (
        "a/v/ByStatic.java",
        "package a.v;
public class ByStatic { public static int helper() { return 1; } }
",
    ),
];

struct Project {
    root: PathBuf,
    index: Index,
}

impl Project {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("mct-java-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (path, contents) in FILES {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, contents).unwrap();
        }
        let index = mct_corpus::open_fixture_indexed(&root, Arc::new(JavaParser));
        Self { root, index }
    }

    /// The files `from`'s relations to `to` may reach, and how they resolve.
    fn reached(&self, from: &str, to: &str) -> Vec<(String, Resolution)> {
        let hits: Vec<RelationHit> = self.index.find_references(to).unwrap();
        hits.into_iter()
            .filter(|h| h.from_symbol == from)
            .map(|h| {
                let mut files: Vec<String> = h
                    .candidates
                    .iter()
                    .map(|t| t.relative_path.clone())
                    .collect();
                files.sort();
                files.dedup();
                (files.join(" "), h.resolution)
            })
            .collect()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn an_import_or_a_package_tells_same_named_types_apart() {
    let project = Project::new("same-named");
    let one = |file: &str| vec![(file.to_string(), Resolution::Resolved)];

    assert_eq!(project.reached("explicit", "hit"), one("a/p/Item.java"));
    assert_eq!(project.reached("explicit", "make"), one("a/p/Item.java"));
    // Declared by a supertype in another package, never by the other `Item`.
    assert_eq!(
        project.reached("explicit", "inherited"),
        one("a/b/Base.java")
    );
    for (file, _) in project.reached("explicit", "Item") {
        assert_eq!(file, "a/p/Item.java");
    }
    assert_eq!(project.reached("named", "make"), one("a/q/Item.java"));
    for (file, _) in project.reached("named", "Item") {
        assert_eq!(file, "a/q/Item.java");
    }
    assert_eq!(project.reached("same", "hit"), one("a/p/Item.java"));
}

#[test]
fn an_unproven_package_keeps_every_candidate() {
    let project = Project::new("unproven");
    // `Inherits` sees `Base.Item`, not its own package's `Item`; a wildcard
    // import and a qualified variable type leave the package open too.
    for from in ["inherits", "wild", "mixed"] {
        let hits = project.reached(from, "hit");
        assert_eq!(
            hits,
            vec![(
                "a/b/Base.java a/p/Item.java a/q/Item.java".to_string(),
                Resolution::Ambiguous
            )],
            "{from}"
        );
    }
}

#[test]
fn a_type_used_only_by_name_is_not_dead() {
    let project = Project::new("dead");
    let mut dead: Vec<String> =
        mct_index::find_dead_code_candidates(&project.index, Some("a/u"), None)
            .unwrap()
            .into_iter()
            .map(|c| c.name)
            .collect();
    dead.sort();
    assert_eq!(dead, ["OnlySelf", "Tagged", "Unused"]);
    assert!(
        !mct_index::find_dead_code_candidates(&project.index, Some("a/v"), None)
            .unwrap()
            .iter()
            .any(|c| c.name == "ByStatic")
    );
}
