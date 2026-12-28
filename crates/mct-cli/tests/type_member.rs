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

fn index(files: &[(&str, &str)]) -> (tempfile::TempDir, Index) {
    let dir = tempfile::tempdir().unwrap();
    for (path, text) in files {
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

fn assert_reached(index: &Index, expected: &[(&str, &[&str])]) {
    for (query, expected) in expected {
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
fn a_type_member_query_leaves_out_what_is_written_on_other_types() {
    let (_dir, index) = index(FILES);
    assert_reached(&index, EXPECTED);
}

/// Java and Kotlin call each other's types. No candidate links them, so the
/// packages, imports and supertypes of the files decide.
const JVM: &[(&str, &str)] = &[
    (
        "Foo.java",
        "package x.p;\npublic class Foo {\n public static void make() {}\n public void run() {}\n public void walk() {}\n static class In { static void deep() {} }\n}\n",
    ),
    (
        "Oth.java",
        "package x.p;\npublic class Oth {\n public static void make() {}\n public void run() {}\n}\n",
    ),
    (
        "use.kt",
        "package k\nimport x.p.Foo\nimport x.p.Foo.In\nimport x.p.Foo as Fob\nimport x.p.Oth\nimport ghost.Zed\n\
         fun named() { Foo.make() }\nfun instance(x: Foo) { x.run() }\nfun renamed() { Fob.make() }\nfun nested() { In.deep() }\n\
         fun other() { Oth.make() }\nfun ghost() { Zed.make() }\n",
    ),
    (
        "wild.kt",
        "package w\nimport x.p.*\nimport q.Foo as Quo\nfun wild() { Foo.make() }\nfun quo() { Quo.make() }\n",
    ),
    ("same.kt", "package x.p\nfun samePackage() { Foo.make() }\n"),
    // Other types named Foo.
    ("elsewhere.kt", "package e\nimport q.Foo\nfun elsewhere() { Foo.make() }\n"),
    ("own.kt", "package o\nclass Foo\nfun own() { Foo.make() }\n"),
    ("neighbour.kt", "package o\nfun neighbour() { Foo.make() }\n"),
    (
        "sub.kt",
        "package s\nimport x.p.Foo\nopen class Sub : Foo() {\n    fun bare() { walk() }\n}\n\
         class Over : Foo() {\n    fun run() {}\n}\n\
         fun viaSub(x: Sub) { x.run() }\nfun viaOver(x: Over) { x.run() }\nclass Apart {\n    fun apart() { walk() }\n}\n",
    ),
    (
        "Kob.kt",
        "package k\nobject Kob {\n    @JvmStatic\n    fun go() {}\n}\nobject Kot {\n    @JvmStatic\n    fun go() {}\n}\n",
    ),
    (
        "J.java",
        "package j;\nimport k.Kob;\nimport k.Kot;\nimport s.Sub;\nclass J {\n void javaNamed() { Kob.go(); }\n void javaFull() { k.Kob.go(); }\n \
         void javaOther() { Kot.go(); }\n void javaGhost() { Ghost.go(); }\n void javaSub(Sub x) { x.run(); }\n}\n",
    ),
    (
        "JElsewhere.java",
        "package j2;\nimport q.Kob;\nclass JElsewhere { void javaElsewhere() { Kob.go(); } }\n",
    ),
];

#[test]
fn java_and_kotlin_reach_the_types_of_each_other() {
    let (_dir, index) = index(JVM);
    assert_reached(
        &index,
        &[
            ("Foo.make", &["named", "renamed", "samePackage", "wild"]),
            ("Foo.run", &["instance", "javaSub", "viaSub"]),
            ("Foo.walk", &["bare"]),
            ("In.deep", &["nested"]),
            ("Oth.make", &["other"]),
            ("Oth.run", &[]),
            ("Kob.go", &["javaFull", "javaNamed"]),
            ("Kot.go", &["javaOther"]),
        ],
    );
}

/// How a file sees a type of another package: a member import, a wildcard, the
/// outer type or, in Java, the name written in full. Nothing else does.
const VISIBLE: &[(&str, &str)] = &[
    (
        "Foo.java",
        "package x.p;\npublic class Foo {\n public static void make() {}\n public void run() {}\n public static class In { public static void deep() {} }\n}\n",
    ),
    ("Kob.kt", "package k\nobject Kob {\n    @JvmStatic\n    fun go() {}\n}\n"),
    (
        "member.kt",
        "package m\nimport x.p.Foo.make\nimport x.p.Foo.In.deep\nfun memberImport() { make() }\nfun nestedMember() { deep() }\nfun receiver(x: Any) { pick(x).make() }\n",
    ),
    ("Con.java", "package x.p;\npublic class Con {\n public Con() {}\n}\n"),
    (
        "con.kt",
        "package c\nimport x.p.Con\nfun constructs() { Con() }\nfun checks(x: Any) = x is Con\n",
    ),
    ("othermember.kt", "package m2\nimport q.Foo.make\nfun otherMember() { make() }\n"),
    ("nomember.kt", "package m3\nimport x.p.Foo\nfun noMemberImport() { make() }\n"),
    ("none.kt", "package e\nfun noImport() { Foo.make() }\nfun noImportNested() { In.deep() }\n"),
    ("otherwild.kt", "package e2\nimport q.*\nfun otherWildcard() { Foo.make() }\nclass Far : Foo()\nfun viaFar(x: Far) { x.run() }\n"),
    ("wild.kt", "package w\nimport x.p.*\nfun wildcard() { Foo.make() }\n"),
    ("full.kt", "package f\nclass Full : x.p.Foo()\nfun viaFull(x: Full) { x.run() }\n"),
    (
        "Outer.java",
        "package j;\nimport x.p.Foo;\nclass Outer { void outer() { Foo.In.deep(); } }\n",
    ),
    (
        "Stat.java",
        "package j2;\nimport static k.Kob.go;\nclass Stat { void staticImport() { go(); } }\n",
    ),
    (
        "OtherStat.java",
        "package j3;\nimport static q.Kob.go;\nclass OtherStat { void otherStatic() { go(); } }\n",
    ),
    ("InFull.java", "package j4;\nclass InFull { void inFull() { k.Kob.go(); } }\n"),
    (
        "JWild.java",
        "package j5;\nimport q.*;\nclass JWild { void javaOtherWildcard() { Kob.go(); } }\n",
    ),
];

#[test]
fn a_jvm_type_of_another_package_needs_to_be_visible() {
    let (_dir, index) = index(VISIBLE);
    assert_reached(
        &index,
        &[
            ("Foo.make", &["memberImport", "wildcard"]),
            ("Foo.run", &["viaFull"]),
            ("In.deep", &["nestedMember", "outer"]),
            ("Kob.go", &["inFull", "staticImport"]),
            ("Con.Con", &["constructs"]),
        ],
    );
}

/// The work grows with the files, not with files times declarations: this
/// took over five seconds when every call looked its file up again.
#[test]
fn many_calls_of_a_jvm_homonym_are_told_apart_quickly() {
    let mut files = vec![(
        "Foo.java".to_string(),
        "package x.p;\npublic class Foo { public static void make() {} }\n".to_string(),
    )];
    for i in 0..50 {
        files.push((format!("d{i}.kt"), format!("package d{i}\nclass Foo\n")));
    }
    let calls = " Foo.make();".repeat(20);
    for i in 0..400 {
        let import = if i % 2 == 0 { "import x.p.Foo\n" } else { "" };
        files.push((
            format!("u{i}.kt"),
            format!("package d{}\n{import}fun u{i}() {{{calls} }}\n", i % 50),
        ));
    }
    let files: Vec<(&str, &str)> = files.iter().map(|(p, t)| (&**p, &**t)).collect();
    let (_dir, index) = index(&files);
    let page = |name| {
        let start = std::time::Instant::now();
        let scope = QueryScope::default();
        let page = index
            .relation_page(name, RelationDirection::References, 1, (50, 0), scope)
            .unwrap();
        (page.total, start.elapsed())
    };
    let (all, _) = page("make");
    assert_eq!(all, Some(400 * 20));
    let (total, elapsed) = page("Foo.make");
    assert_eq!(total, Some(200 * 20));
    // Far above the time it takes, far below the quadratic one.
    assert!(elapsed.as_secs_f64() < 2.0, "{elapsed:?}");
}

/// What the stored name alone does not tell apart: a type and one nested in
/// it, two types of a file that nest the same name, and `java.lang`.
const NESTED: &[(&str, &str)] = &[
    (
        "Foo.java",
        "package x.p;\npublic class Foo {\n public static void make() {}\n public static class In { public static void make() {} }\n}\n",
    ),
    ("inner.kt", "package a\nimport x.p.Foo.In.make\nfun innerImport() { make() }\n"),
    ("outer.kt", "package b\nimport x.p.Foo.make\nfun outerImport() { make() }\n"),
    ("type.kt", "package c\nimport x.p.Foo.In\nfun innerType() { In.make() }\n"),
    ("alias.kt", "package d\nimport x.p.Foo.In as Inn\nimport x.p.Foo as Fob\nfun innerAlias() { Inn.make() }\nfun outerAlias() { Fob.make() }\n"),
    // Spelled so that the length of the import tells nothing.
    ("quoted.kt", "package q\nimport x.`p`.Foo.make\nfun quoted() { make() }\n"),
    (
        "Obj.kt",
        "package x.k\nobject Obj {\n    @JvmStatic\n    fun go() {}\n    object In {\n        @JvmStatic\n        fun go() {}\n    }\n}\n\
         object Math {\n    @JvmStatic\n    fun abs() {}\n}\nopen class Thread {\n    fun halt() {}\n}\n",
    ),
    ("JIn.java", "package j;\nimport static x.k.Obj.In.go;\nclass JIn { void javaInner() { go(); } }\n"),
    ("JOut.java", "package j;\nimport static x.k.Obj.go;\nclass JOut { void javaOuter() { go(); } }\n"),
    ("Lang.java", "package j;\nclass Lang { void lang() { Math.abs(); } }\nclass Job extends Thread { void job() { this.halt(); } }\n"),
    ("NotLang.java", "package j2;\nimport x.k.Math;\nclass NotLang { void imported() { Math.abs(); } }\n"),
    ("Same.java", "package x.k;\nclass SamePackage { void samePackage() { Math.abs(); } }\n"),
    (
        "Two.java",
        "package t;\nclass A {\n static class Builder { static void of() {} }\n}\nclass B {\n static class Builder { static void of() {} }\n}\n\
         class C {\n static class Builder {}\n}\n",
    ),
    ("a.kt", "package ka\nimport t.A.Builder\nfun viaA() { Builder.of() }\n"),
    ("b.kt", "package kb\nimport t.B.Builder\nfun viaB() { Builder.of() }\n"),
    ("c.kt", "package kc\nimport t.C.Builder\nfun viaC() { Builder.of() }\n"),
];

#[test]
fn a_jvm_type_is_told_from_the_ones_that_share_its_name() {
    let (_dir, index) = index(NESTED);
    assert_reached(
        &index,
        &[
            ("Foo.make", &["outerAlias", "outerImport", "quoted"]),
            ("Obj.go", &["javaOuter"]),
            ("Math.abs", &["imported", "samePackage"]),
            ("Thread.halt", &[]),
            ("Builder.of", &["viaA", "viaB"]),
        ],
    );
    // An import written with backticks may be of either type.
    let inner: &[&str] = &["innerAlias", "innerImport", "innerType", "quoted"];
    assert_reached(&index, &[("In.make", inner), ("In.go", &["javaInner"])]);
}

/// Subtypes were walked one by one, each reading every call again: this took
/// about twelve seconds. Half of them share one name.
#[test]
fn many_jvm_subtypes_are_walked_quickly() {
    let count = 2000;
    let mut files = vec![(
        "Base.java".to_string(),
        "package x.p;\npublic class Base { public void run() {} }\n".to_string(),
    )];
    for i in 0..count {
        let name = if i % 2 == 0 {
            "Sub".to_string()
        } else {
            format!("Sub{i}")
        };
        files.push((
            format!("s{i}.kt"),
            format!(
                "package k{i}\nimport x.p.Base\nclass {name} : Base() {{\n    fun go() {{ run() }}\n}}\n\
                 fun via(x: {name}) {{ x.run() }}\n"
            ),
        ));
    }
    let files: Vec<(&str, &str)> = files.iter().map(|(p, t)| (&**p, &**t)).collect();
    let (_dir, index) = index(&files);
    let start = std::time::Instant::now();
    let scope = QueryScope::default();
    let page = index
        .relation_page("Base.run", RelationDirection::References, 1, (50, 0), scope)
        .unwrap();
    let elapsed = start.elapsed();
    println!("walked in {elapsed:?}");
    assert_eq!(page.total, Some(2 * count));
    // Far above the time it takes, far below the quadratic one.
    assert!(elapsed.as_secs_f64() < 2.5, "{elapsed:?}");
}

/// Siblings nested in one type, whose imports are equally long in Java.
#[test]
fn nested_jvm_siblings_are_told_apart() {
    let (_dir, index) = index(&[
        ("Base.java", "package x.p;\npublic class Base { public void run() {} }\n"),
        ("Other.java", "package x.p;\npublic class Other { public void run() {} }\n"),
        (
            "Shapes.kt",
            "package s\nimport x.p.Base\nimport x.p.Other\nclass Shapes {\n    class Aaa : Base()\n    class Bbb : Other()\n    class Ccc : Base() {\n        fun inside() { run() }\n    }\n    \
             class Ddd : Base() {\n        fun run() {}\n    }\n    class Deep {\n        class Eee : Base()\n    }\n}\n",
        ),
        ("JA.java", "package j;\nimport s.Shapes.Aaa;\nclass JA { void javaA(Aaa x) { x.run(); } }\n"),
        ("JB.java", "package j;\nimport s.Shapes.Bbb;\nclass JB { void javaB(Bbb x) { x.run(); } }\n"),
        ("JO.java", "package j;\nimport s.Shapes;\nclass JO { void javaOuter(Shapes.Ccc x) { x.run(); } }\n"),
        ("JE.java", "package j;\nimport s.Shapes.Deep.Eee;\nclass JE { void javaDeep(Eee x) { x.run(); } }\n"),
        ("JQ.java", "package j;\nimport q.Shapes.Aaa;\nclass JQ { void javaElsewhere(Aaa x) { x.run(); } }\n"),
        ("JD.java", "package j;\nimport s.Shapes.Ddd;\nclass JD { void javaOverride(Ddd x) { x.run(); } }\n"),
    ]);
    assert_reached(
        &index,
        &[
            ("Base.run", &["javaA", "javaDeep", "javaOuter"]),
            ("Other.run", &["javaB"]),
        ],
    );
}

/// Subtypes nested in one type and imported one by one: every one of them read
/// all those imports again, which took minutes.
#[test]
fn many_nested_jvm_subtypes_are_walked_quickly() {
    let count = 1000;
    let mut shapes = "package s\nimport x.p.Base\nobject Shapes {\n".to_string();
    let mut files = vec![(
        "Base.java".to_string(),
        "package x.p;\npublic class Base { public void run() {} }\n".to_string(),
    )];
    for i in 0..count {
        // Half of them declare the member, so what is written on them is not
        // of the base type.
        let own = if i % 2 == 0 {
            ""
        } else {
            "        fun run() {}\n"
        };
        shapes += &format!("    class S{i} : Base() {{\n{own}    }}\n");
        let (import, name) = if i % 4 < 2 {
            ("", format!("S{i}"))
        } else {
            (" as T", "T".to_string())
        };
        files.push((
            format!("u{i}.kt"),
            format!(
                "package u{i}\nimport s.Shapes.S{i}{import}\nfun use{i}(x: {name}) {{ x.run() }}\n"
            ),
        ));
    }
    files.push(("Shapes.kt".to_string(), shapes + "}\n"));
    // Top-level ones in one file, which nobody imports.
    let flat: String = (0..3000)
        .map(|i| format!("class F{i} : Base()\n"))
        .collect();
    files.push((
        "Flat.kt".to_string(),
        format!("package f\nimport x.p.Base\n{flat}"),
    ));
    let files: Vec<(&str, &str)> = files.iter().map(|(p, t)| (&**p, &**t)).collect();
    let (_dir, index) = index(&files);
    let start = std::time::Instant::now();
    let scope = QueryScope::default();
    let page = index
        .relation_page("Base.run", RelationDirection::Callers, 1, (2000, 0), scope)
        .unwrap();
    let elapsed = start.elapsed();
    println!("walked nested in {elapsed:?}");
    let names = from(page.hits);
    for i in (0..count).filter(|i| i % 4 < 2) {
        assert_eq!(names.contains(&format!("use{i}")), i % 2 == 0, "use{i}");
    }
    for i in (0..count).filter(|i| i % 4 == 2) {
        assert!(names.contains(&format!("use{i}")), "use{i}");
    }
    // Far above the time it takes, far below the one it took.
    assert!(elapsed.as_secs_f64() < 5.0, "{elapsed:?}");
}

#[test]
fn a_prefixed_generic_dart_type_is_the_type_it_names() {
    let (_dir, index) = index(&[
        (
            "box.dart",
            "class Box<T> { Box.of(); }\nclass Can<T> { Can.of(); }\n",
        ),
        (
            "use.dart",
            "import 'box.dart' as bx;\nvoid generic() { bx.Box<int>.of(); }\nvoid plain() { bx.Box.of(); }\n\
             void constant() { const bx.Box<int>.of(); }\nvoid other() { bx.Can<int>.of(); }\nvoid ghost() { bx.Ghost<int>.of(); }\n",
        ),
    ]);
    assert_reached(
        &index,
        &[
            ("Box.of", &["constant", "generic", "plain"]),
            ("Can.of", &["other"]),
        ],
    );
}

#[test]
fn pages_of_a_type_member_query_are_slices_of_the_whole() {
    let (_dir, index) = index(FILES);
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
    let (_dir, index) = index(FILES);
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
