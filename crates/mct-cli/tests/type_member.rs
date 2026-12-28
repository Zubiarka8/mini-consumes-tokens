//! `Type.member` queries, in every language whose parser stores the written
//! type: relations written on another type are not its callers, the ones
//! through an alias, a renamed import, a subtype or an unknown receiver are.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeSet;

use mct_index::{ExcludeSet, Index, QueryScope, RelationDirection};

const FILES: &[(&str, &str)] = &[
    (
        "Foo.java",
        "package p;\nclass Foo { static void make() {} }\nclass Sub extends Foo {}\nclass Other { static void make() {} }\n",
    ),
    (
        "Use.java",
        "package p;\nimport ghost.Zed;\nclass Use {\n void good() { Foo.make(); }\n void inherited() { Sub.make(); }\n \
         void unknown() { pick().make(); }\n void ghost() { Ghost.make(); }\n void typed(Zed z) { z.make(); }\n \
         void other() { Other.make(); }\n}\n",
    ),
    // A type of the same name in another language is another type.
    ("foo.dart", "void dartFoo() { Foo.make(); }\n"),
    (
        "box.dart",
        "class Box { static void of() {} }\nclass Circle { static void of() {} }\n\
         typedef Round = Circle;\ntypedef Crate = Box;\ntypedef Chain = Crate;\ntypedef A = B;\ntypedef B = A;\n",
    ),
    (
        "use.dart",
        "import 'box.dart';\nimport 'dart:math' as math;\ntypedef Near = Box;\ntypedef Far = Circle;\n\
         void good() { Box.of(); }\nvoid crate() { Crate.of(); }\nvoid chain() { Chain.of(); }\nvoid near() { Near.of(); }\n\
         void unknown(x) { x.of(); }\nvoid ghost() { Ghost.of(); }\nvoid round() { Round.of(); }\nvoid far() { Far.of(); }\n\
         void other() { Circle.of(); }\nvoid sdk() { math.of(); }\nvoid cycle() { A.of(); }\n",
    ),
    ("kit.kt", "package b\nclass Kit { fun go() {} }\nclass Kat { fun go() {} }\n"),
    (
        "use.kt",
        "package a\nimport b.Kit\nimport b.Kit as Kol\nimport b.Kat as Kel\nfun good(x: Kit) { x.go() }\n\
         fun renamed(x: Kol) { x.go() }\nfun other(x: Kel) { x.go() }\nfun ghost(x: Ghost) { x.go() }\n",
    ),
    (
        "cog.cs",
        "using Cal = Cog;\nclass Cog { public static void Spin() {} }\nclass Cam { public static void Spin() {} }\n\
         class CUse { void good() { Cog.Spin(); } void alias() { Cal.Spin(); } void other() { Cam.Spin(); } void ghost() { Ghost.Spin(); } }\n",
    ),
    (
        "pins.py",
        "class Pin:\n    @staticmethod\n    def push(): pass\nclass Pan:\n    @staticmethod\n    def push(): pass\n",
    ),
    (
        "use.py",
        "from pins import Pin, Pan\nfrom ghost import Ghost\ndef good(): Pin.push()\ndef unknown(x): x.push()\n\
         def other(): Pan.push()\ndef ghost(): Ghost.push()\n",
    ),
    ("renamed.py", "from pins import Pin as Pal\ndef renamed(): Pal.push()\n"),
    ("unrelated.py", "from ghost import Spook as Pok\ndef pok(): Pok.push()\n"),
    (
        "rod.rs",
        "struct Rod; impl Rod { fn bend() {} }\nstruct Rib; impl Rib { fn bend() {} }\ntype Ral = Rod; type Rol = Rib;\n\
         fn good() { Rod::bend(); }\nfn alias() { Ral::bend(); }\nfn other() { Rib::bend(); }\nfn other_alias() { Rol::bend(); }\nfn ghost() { Ghost::bend(); }\n",
    ),
    (
        "hat.php",
        "<?php\nclass Hat { static function wear() {} }\nclass Hut { static function wear() {} }\n\
         function good() { Hat::wear(); }\nfunction other() { Hut::wear(); }\nfunction ghost() { Ghost::wear(); }\n",
    ),
    (
        "gun.go",
        "package g\ntype Gun struct{}\nfunc (g Gun) Fire() {}\ntype Gum struct{}\nfunc (g Gum) Fire() {}\ntype Gal = Gun\n\
         func good(a Gun) { a.Fire() }\nfunc alias(a Gal) { a.Fire() }\nfunc other(a Gum) { a.Fire() }\nfunc ghost(a Ghost) { a.Fire() }\n",
    ),
];

const EXPECTED: &[(&str, &[&str])] = &[
    ("Foo.make", &["good", "inherited", "unknown"]),
    ("Other.make", &["other", "unknown"]),
    ("Box.of", &["chain", "crate", "good", "near", "unknown"]),
    ("Circle.of", &["far", "other", "round", "unknown"]),
    ("Kit.go", &["good", "renamed"]),
    ("Kat.go", &["other"]),
    ("Cog.Spin", &["alias", "good"]),
    ("Pin.push", &["good", "renamed", "unknown"]),
    ("Pan.push", &["other", "unknown"]),
    ("Rod.bend", &["alias", "good"]),
    ("Rib.bend", &["other", "other_alias"]),
    ("Hat.wear", &["good"]),
    ("Gun.Fire", &["alias", "good"]),
];

fn index() -> (tempfile::TempDir, Index) {
    let dir = tempfile::tempdir().unwrap();
    for (path, text) in FILES {
        std::fs::write(dir.path().join(path), text).unwrap();
    }
    let mut index = Index::open_in_memory(dir.path(), ExcludeSet::default()).unwrap();
    let report = index
        .reindex(&mct_languages::build_registry(), false)
        .unwrap();
    assert!(report.issues.is_empty(), "{:?}", report.issues);
    (dir, index)
}

fn from(hits: Vec<mct_index::RelationHit>) -> BTreeSet<String> {
    hits.into_iter().map(|hit| hit.from_symbol).collect()
}

#[test]
fn a_type_member_query_leaves_out_what_is_written_on_other_types() {
    let (_dir, index) = index();
    for (query, expected) in EXPECTED {
        let expected: BTreeSet<String> = expected.iter().map(ToString::to_string).collect();
        for direction in [RelationDirection::Callers, RelationDirection::References] {
            // Depth 1 is one SQL query, a deeper walk filters its first hop.
            for depth in [1, 2] {
                let scope = QueryScope::default();
                let page = index
                    .relation_page(query, direction, depth, (50, 0), scope)
                    .unwrap();
                assert_eq!(page.total, Some(page.hits.len()), "{query}");
                assert_eq!(
                    from(page.hits),
                    expected,
                    "{query} {direction:?} depth {depth}"
                );
            }
        }
    }
}

#[test]
fn pages_of_a_type_member_query_are_slices_of_the_whole() {
    let (_dir, index) = index();
    let page = |window| {
        let scope = QueryScope::default();
        index
            .relation_page("Box.of", RelationDirection::Callers, 1, window, scope)
            .unwrap()
    };
    let whole: Vec<String> = page((50, 0))
        .hits
        .into_iter()
        .map(|h| h.from_symbol)
        .collect();
    let paged: Vec<String> = (0..whole.len())
        .flat_map(|at| page((1, at)).hits)
        .map(|h| h.from_symbol)
        .collect();
    assert_eq!(paged, whole);
    assert!(page((1, 0)).has_more && !page((1, whole.len() - 1)).has_more);
}

#[test]
fn a_bare_member_query_still_lists_every_call_of_the_name() {
    let (_dir, index) = index();
    let scope = QueryScope::default();
    let page = index
        .relation_page("make", RelationDirection::Callers, 1, (50, 0), scope)
        .unwrap();
    let expected = [
        "dartFoo",
        "ghost",
        "good",
        "inherited",
        "other",
        "typed",
        "unknown",
    ];
    assert_eq!(from(page.hits), expected.map(String::from).into());
}
