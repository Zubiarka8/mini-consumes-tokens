//! An Objective-C method declared in a header and defined in a `.m` file is
//! one method: a call resolves to its definition, and a walk goes on from it.
//! A `static` function or variable of a `.m` is not that definition: other
//! files cannot name it.

// Test code: a failed unwrap()/expect() here means a broken test
// precondition, not production code parsing untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;

use mct_index::{ExcludeSet, Index, Resolution};

fn with_index(name: &str, files: &[(&str, &str)], check: impl FnOnce(&Index)) {
    with_index_mut(name, files, |index, _| check(index));
}

fn with_index_mut(name: &str, files: &[(&str, &str)], check: impl FnOnce(&mut Index, &Path)) {
    let root = std::env::temp_dir().join(format!("mct-objc-{name}-{}", std::process::id()));
    for (path, source) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, source).unwrap();
    }
    let mut index = Index::open_in_memory(&root, ExcludeSet::default()).unwrap();
    let report = index
        .reindex(&mct_languages::build_registry(), false)
        .unwrap();
    assert!(report.issues.is_empty(), "{:?}", report.issues);
    check(&mut index, &root);
    std::fs::remove_dir_all(root).unwrap();
}

const HEADER: &str = "@interface Shop : NSObject\n- (void)open;\n- (void)light;\n@end\n";
const SOURCE: &str = "#import \"Shop.h\"\n@implementation Shop\n- (void)open { [self light]; }\n- (void)light { spark(); }\n@end\n";
const CALLER: &str = "#import \"Shop.h\"\nvoid start(Shop *s) { [s open]; }\n";

#[test]
fn a_call_resolves_to_the_definition_and_the_walk_goes_on() {
    let files = [("Shop.h", HEADER), ("Shop.m", SOURCE), ("main.m", CALLER)];
    with_index("walk", &files, |index| {
        let calls = index.find_calls_bfs("start", 3, 50, 0).unwrap();
        let names: Vec<&str> = calls.iter().map(|h| h.to_name.as_str()).collect();
        assert_eq!(names, ["open", "light", "spark"]);
        assert_eq!(calls[0].resolution, Resolution::Resolved);
        assert_eq!(calls[0].candidate_count, 1);
        assert_eq!(calls[0].candidates[0].relative_path, "Shop.m");

        // The callers are the same asked from the header or the source.
        for site in index.find_symbol("light").unwrap() {
            let callers = index.find_callers_of_symbols(&[site.id], 2, 50).unwrap();
            let from: Vec<&str> = callers.iter().map(|h| h.from_symbol.as_str()).collect();
            assert_eq!(from, ["open", "start"], "{}", site.relative_path);
        }
        // Both sites stay candidates.
        let stored = index.relation_candidates(calls[0].relation_id).unwrap();
        assert_eq!(stored.len(), 2);
    });
}

#[test]
fn two_classes_with_the_method_stay_ambiguous() {
    let files = [
        ("Shop.h", HEADER),
        ("Shop.m", SOURCE),
        ("Door.m", "@implementation Door\n- (void)open {}\n@end\n"),
        ("main.m", CALLER),
    ];
    with_index("two", &files, |index| {
        let calls = index.find_calls("start").unwrap();
        assert_eq!(calls[0].resolution, Resolution::Ambiguous);
        assert_eq!(calls[0].candidate_count, 3);
    });
    // A header of one class and the source of another are no pair.
    let files = [
        (
            "Gate.h",
            "@interface Gate : NSObject\n- (void)open;\n@end\n",
        ),
        ("Door.m", "@implementation Door\n- (void)open {}\n@end\n"),
        ("main.m", CALLER),
    ];
    let files = files.map(|(p, s)| (p, s.replace("#import \"Shop.h\"\n", "")));
    let files: Vec<(&str, &str)> = files.iter().map(|(p, s)| (*p, s.as_str())).collect();
    with_index("unrelated", &files, |index| {
        let calls = index.find_calls("start").unwrap();
        assert_eq!(calls[0].resolution, Resolution::Ambiguous);
    });
}

/// The one call of `from`: its resolution and the places it may go to.
fn target(index: &Index, from: &str) -> (Resolution, Vec<String>) {
    let calls = index.find_calls(from).unwrap();
    assert_eq!(calls.len(), 1, "{from}");
    let places = calls[0].candidates.iter();
    let places = places.map(|c| format!("{}:{}", c.relative_path, c.line));
    (calls[0].resolution, places.collect())
}

fn resolved(place: &str) -> (Resolution, Vec<String>) {
    (Resolution::Resolved, vec![place.to_string()])
}

const API: &str = "@interface Example\n@end\nint helper(void);\n";
const USE: &str = "#import \"api.h\"\nint caller(void) { return helper(); }\n";
const STATIC: &str =
    "static int helper(void) { return 7; }\nint local_use(void) { return helper(); }\n";
const EXTERNAL: &str = "int helper(void) { return 42; }\n";

#[test]
fn a_static_function_is_no_target_for_another_file() {
    let files = [
        ("api.h", API),
        ("caller.m", USE),
        ("worker.m", STATIC),
        ("actual.c", EXTERNAL),
    ];
    with_index("static", &files, |index| {
        assert_eq!(target(index, "caller"), resolved("api.h:3"));
        assert_eq!(target(index, "local_use"), resolved("worker.m:1"));
        // Asked from the static function, only its own file calls it.
        for site in index.find_symbol("helper").unwrap() {
            let callers = index.find_callers_of_symbols(&[site.id], 1, 50).unwrap();
            let from: Vec<&str> = callers.iter().map(|h| h.from_symbol.as_str()).collect();
            if site.relative_path == "worker.m" {
                assert_eq!(from, ["local_use"]);
            }
        }
    });
    // A header without Objective-C is C++'s: nothing Objective-C is left.
    let plain = [
        ("api.h", "int helper(void);\n"),
        files[1],
        files[2],
        files[3],
    ];
    with_index("static-c-header", &plain, |index| {
        assert_eq!(target(index, "caller"), (Resolution::Unresolved, vec![]));
        assert_eq!(target(index, "local_use"), resolved("worker.m:1"));
    });
}

#[test]
fn linkage_follows_the_first_declaration_and_covers_variables() {
    let files = [
        ("api.h", "@class A;\nint helper(void);\nextern int limit;\n"),
        (
            "caller.m",
            "#import \"api.h\"\nint caller(void) { return helper(); }\nint *reader(void) { return &limit; }\n",
        ),
        // The definition leaves `static` out: the prototype already said it.
        (
            "worker.m",
            "static int helper(void);\nstatic int limit = 3;\nint helper(void) { return limit; }\n",
        ),
    ];
    with_index("linkage", &files, |index| {
        assert_eq!(target(index, "caller"), resolved("api.h:2"));
        let uses = index.find_references("limit").unwrap();
        let reader = uses.iter().find(|h| h.from_symbol == "reader").unwrap();
        assert_eq!(reader.resolution, Resolution::Resolved);
        assert_eq!(reader.candidates[0].relative_path, "api.h");
    });
}

#[test]
fn a_static_inline_function_of_a_header_is_visible_to_its_importers() {
    let files = [
        (
            "api.h",
            "@class A;\nstatic inline int helper(void) { return 1; }\n",
        ),
        ("caller.m", USE),
    ];
    with_index("inline", &files, |index| {
        assert_eq!(target(index, "caller"), resolved("api.h:2"));
    });
}

#[test]
fn an_external_c_definition_keeps_the_objective_c_pair_ambiguous() {
    let pair = [("api.h", API), ("caller.m", USE), ("impl.m", EXTERNAL)];
    with_index("pair", &pair, |index| {
        assert_eq!(target(index, "caller"), resolved("impl.m:1"));
    });
    let both = [pair[0], pair[1], pair[2], ("actual.c", EXTERNAL)];
    with_index("pair-c", &both, |index| {
        let (resolution, places) = target(index, "caller");
        assert_eq!(resolution, Resolution::Ambiguous);
        assert_eq!(places, ["api.h:3", "impl.m:1"]);
    });
    // A static C function is another file's business, and a call written in
    // C never goes to Objective-C.
    let private = [
        pair[0],
        pair[1],
        pair[2],
        (
            "actual.c",
            "static int helper(void) { return 1; }\nint c_use(void) { return helper(); }\n",
        ),
    ];
    with_index("pair-static-c", &private, |index| {
        assert_eq!(target(index, "caller"), resolved("impl.m:1"));
        assert_eq!(target(index, "c_use"), resolved("actual.c:1"));
    });
}

#[test]
fn an_incremental_reindex_follows_a_change_of_linkage() {
    let files = [("api.h", API), ("caller.m", USE), ("worker.m", STATIC)];
    with_index_mut("incremental", &files, |index, root| {
        let registry = mct_languages::build_registry();
        let write = |index: &mut Index, path: &str, source: Option<&str>| {
            match source {
                Some(source) => std::fs::write(root.join(path), source).unwrap(),
                None => std::fs::remove_file(root.join(path)).unwrap(),
            }
            index.reindex(&registry, false).unwrap();
            assert_eq!(
                index.relation_candidate_differences().unwrap(),
                [],
                "{path}"
            );
        };
        assert_eq!(target(index, "caller"), resolved("api.h:3"));
        // Only worker.m changes; the call in caller.m must follow it.
        write(index, "worker.m", Some(&STATIC.replace("static ", "")));
        assert_eq!(target(index, "caller"), resolved("worker.m:1"));
        write(index, "actual.c", Some(EXTERNAL));
        assert_eq!(target(index, "caller").0, Resolution::Ambiguous);
        write(index, "worker.m", Some(STATIC));
        assert_eq!(target(index, "caller"), resolved("api.h:3"));
        write(index, "actual.c", None);
        write(index, "worker.m", None);
        assert_eq!(target(index, "caller"), resolved("api.h:3"));
    });
}

const RUN: &str = "#import \"Thing.h\"\nvoid caller(Thing *t) { [t run]; }\n";
const INSTANCE_H: &str = "@interface Thing\n- (void)run;\n@end\n";
const INSTANCE_M: &str = "@implementation Thing\n- (void)run {}\n@end\n";
const CLASS_M: &str = "@implementation Thing\n+ (void)run {}\n@end\n";

#[test]
fn a_class_method_does_not_define_an_instance_method() {
    let class_h = INSTANCE_H.replace("- ", "+ ");
    let class_call = RUN.replace("[t run]", "[Thing run]");
    let both = ["Thing.h:2".to_string(), "Thing.m:2".to_string()];
    for (name, header, source, call, one) in [
        ("instance", INSTANCE_H, INSTANCE_M, RUN, true),
        ("class", &class_h, CLASS_M, &class_call, true),
        ("instance-class", INSTANCE_H, CLASS_M, RUN, false),
        ("class-instance", &class_h, INSTANCE_M, &class_call, false),
    ] {
        let files = [("Thing.h", header), ("Thing.m", source), ("main.m", call)];
        with_index(name, &files, |index| {
            let expected = if one {
                resolved("Thing.m:2")
            } else {
                (Resolution::Ambiguous, both.to_vec())
            };
            assert_eq!(target(index, "caller"), expected, "{name}");
        });
    }
}

#[test]
fn a_file_keeps_an_instance_declaration_beside_a_class_method() {
    let one = [INSTANCE_H, CLASS_M, "void caller(Thing *t) { [t run]; }\n"].concat();
    with_index("one-file", &[("One.m", &one)], |index| {
        let (resolution, places) = target(index, "caller");
        assert_eq!(resolution, Resolution::Ambiguous);
        assert_eq!(places, ["One.m:2", "One.m:5"]);
    });
    let matching = one.replace("+ ", "- ");
    with_index("one-file-match", &[("One.m", &matching)], |index| {
        assert_eq!(target(index, "caller"), resolved("One.m:5"));
    });
}

#[test]
fn other_languages_with_the_name_leave_the_method_pair_alone() {
    let files = [
        ("Thing.h", INSTANCE_H),
        ("Thing.m", INSTANCE_M),
        ("main.m", RUN),
        ("run.c", "void run(void) {}\n"),
        ("thing.cpp", "class Thing { static void run() {} };\n"),
    ];
    with_index("languages", &files, |index| {
        assert_eq!(target(index, "caller"), resolved("Thing.m:2"));
    });
}

#[test]
fn an_incremental_reindex_follows_a_change_of_dispatch() {
    let files = [
        ("Thing.h", INSTANCE_H),
        ("Thing.m", CLASS_M),
        ("main.m", RUN),
    ];
    with_index_mut("dispatch", &files, |index, root| {
        let registry = mct_languages::build_registry();
        let write = |index: &mut Index, path: &str, source: &str| {
            std::fs::write(root.join(path), source).unwrap();
            assert_eq!(index.reindex(&registry, false).unwrap().files_parsed, 1);
            assert_eq!(
                index.relation_candidate_differences().unwrap(),
                [],
                "{path}"
            );
        };
        assert_eq!(target(index, "caller").0, Resolution::Ambiguous);
        write(index, "Thing.m", INSTANCE_M);
        assert_eq!(target(index, "caller"), resolved("Thing.m:2"));
        write(index, "Thing.h", &INSTANCE_H.replace("- ", "+ "));
        assert_eq!(target(index, "caller").0, Resolution::Ambiguous);
        write(index, "Thing.h", INSTANCE_H);
        assert_eq!(target(index, "caller"), resolved("Thing.m:2"));
    });
}

const SHARED: &str = "#import \"dep.h\"\nint shared();\n";
const CPP_USE: &str = "#include \"api.h\"\nint use() { return shared(); }\n";

#[test]
fn a_cpp_header_with_import_stays_visible_to_cpp() {
    let objc_use = "#import \"api.h\"\nint objc_use(void) { return shared(); }\n";
    let c_use = "#include \"api.h\"\nint c_use(void) { return shared(); }\n";
    let files = [
        ("api.h", SHARED),
        ("dep.h", ""),
        ("a.cpp", CPP_USE),
        ("b.c", c_use),
        ("c.m", objc_use),
    ];
    with_index("cpp-import", &files, |index| {
        assert_eq!(target(index, "use"), resolved("api.h:2"));
        // Neither C nor Objective-C is offered a symbol of a C++ header.
        assert_eq!(target(index, "c_use").0, Resolution::Unresolved);
        assert_eq!(target(index, "objc_use").0, Resolution::Unresolved);
    });
    // The framework makes the header Objective-C, so its calls reach it.
    let framework = SHARED.replace("\"dep.h\"", "<Foundation/Foundation.h>");
    let files = [("api.h", framework.as_str()), ("c.m", objc_use)];
    with_index("objc-import", &files, |index| {
        assert_eq!(target(index, "objc_use"), resolved("api.h:2"));
    });
}

#[test]
fn an_incremental_reindex_follows_a_header_to_another_language() {
    let files = [("api.h", SHARED), ("dep.h", ""), ("a.cpp", CPP_USE)];
    with_index_mut("language", &files, |index, root| {
        let registry = mct_languages::build_registry();
        let write = |index: &mut Index, source: &str, language: &str| {
            std::fs::write(root.join("api.h"), source).unwrap();
            assert_eq!(index.reindex(&registry, false).unwrap().files_parsed, 1);
            assert_eq!(index.relation_candidate_differences().unwrap(), []);
            let shared = index.find_symbol("shared").unwrap();
            assert_eq!(shared.len(), 1, "no row of the other language is left");
            assert_eq!(shared[0].language, language);
        };
        assert_eq!(target(index, "use"), resolved("api.h:2"));
        write(index, &format!("{SHARED}@class Foo;\n"), "objc");
        assert_eq!(target(index, "use").0, Resolution::Unresolved);
        write(index, SHARED, "cpp");
        assert_eq!(target(index, "use"), resolved("api.h:2"));
    });
}

#[test]
fn a_cpp_header_that_can_leave_objective_c_out_stays_visible_to_cpp() {
    const FOUNDATION: &str = "#import <Foundation/Foundation.h>";
    let guard = "#ifndef NO_F\n#define NO_F";
    for (name, header, line) in [
        (
            "nested",
            format!(
                "#ifndef A_H\n#define A_H\n{guard}\n{FOUNDATION}\n#endif\nint shared();\n#endif\n"
            ),
            7,
        ),
        (
            "top",
            format!("{guard}\n{FOUNDATION}\n#endif\nint shared();\n"),
            5,
        ),
        (
            "else",
            format!("{guard}\n{FOUNDATION}\n#else\nint shared();\n#endif\n"),
            5,
        ),
        (
            "macro",
            "#define D \\\n@class Foo;\nint shared();\n".to_string(),
            3,
        ),
    ] {
        let files = [
            ("api.h", header.as_str()),
            ("a.cpp", &format!("#define NO_F\n{CPP_USE}")),
        ];
        with_index(&format!("guard-{name}"), &files, |index| {
            let place = format!("api.h:{line}");
            assert_eq!(target(index, "use"), resolved(&place), "{name}");
        });
    }
    // A real include guard leaves an Objective-C header Objective-C.
    let header = format!("#ifndef A_H\n#define A_H\n{FOUNDATION}\nint shared(void);\n#endif\n");
    let objc_use = "#import \"api.h\"\nint use(void) { return shared(); }\n";
    with_index(
        "guard-real",
        &[("api.h", &header), ("c.m", objc_use)],
        |index| {
            assert_eq!(target(index, "use"), resolved("api.h:4"));
        },
    );
}

#[test]
fn an_incremental_reindex_follows_a_feature_guard() {
    let open =
        "#ifndef A_H\n#define A_H\n#import <Foundation/Foundation.h>\nint shared();\n#endif\n";
    let guarded = open.replace("#import", "#ifndef NO_F\n#define NO_F\n#import");
    let guarded = guarded.replace("int shared", "#endif\nint shared");
    let files = [("api.h", open), ("a.cpp", CPP_USE)];
    with_index_mut("guard-incremental", &files, |index, root| {
        let registry = mct_languages::build_registry();
        assert_eq!(target(index, "use").0, Resolution::Unresolved);
        std::fs::write(root.join("api.h"), guarded).unwrap();
        assert_eq!(index.reindex(&registry, false).unwrap().files_parsed, 1);
        assert_eq!(index.relation_candidate_differences().unwrap(), []);
        assert_eq!(target(index, "use"), resolved("api.h:7"));
    });
}

/// The files that refer to `name`, with what each reference resolves to.
fn references(index: &Index, name: &str) -> Vec<(String, Resolution)> {
    let hits = index.find_references(name).unwrap();
    let mut files: Vec<_> = hits
        .into_iter()
        .map(|hit| (hit.relative_path, hit.resolution))
        .collect();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}

/// An annotation word is an ordinary name in C, C++ and Objective-C: only its
/// use as an annotation is no reference, also after an incremental reindex.
#[test]
fn a_variable_named_like_an_annotation_keeps_its_references() {
    for word in ["noescape", "nonnull", "null_unspecified"] {
        let named = format!("int {word};\nint *use(void) {{ return &{word}; }}\n");
        let cpp = format!("struct {word} {{}};\n{word} *make() {{ return new {word}(); }}\n");
        let annotation = match word {
            "noescape" => {
                "- (void)run:(__attribute__((noescape)) void (^)(void))b {}\n".to_string()
            }
            _ => format!("- ({word} NSString *)run {{ return @\"\"; }}\n"),
        };
        let annotated = format!("@implementation W\n{annotation}@end\n");
        let used = format!("extern int {word};\nint *far(void) {{ return &{word}; }}\n{annotated}");
        let files = [
            ("a.m", named.as_str()),
            ("b.m", annotated.as_str()),
            ("c.c", named.as_str()),
            ("d.cpp", cpp.as_str()),
        ];
        with_index_mut(&format!("word-{word}"), &files, |index, root| {
            let registry = mct_languages::build_registry();
            let before = references(index, word);
            let mut paths: Vec<&str> = before.iter().map(|(path, _)| path.as_str()).collect();
            paths.dedup();
            assert_eq!(paths, ["a.m", "c.c", "d.cpp"], "{word}");
            assert!(before.iter().all(|(_, r)| *r == Resolution::Resolved));

            std::fs::write(root.join("b.m"), used).unwrap();
            assert_eq!(index.reindex(&registry, false).unwrap().files_parsed, 1);
            assert_eq!(index.relation_candidate_differences().unwrap(), []);
            let in_b = references(index, word);
            assert_eq!(in_b.iter().filter(|(path, _)| path == "b.m").count(), 1);

            std::fs::write(root.join("b.m"), &annotated).unwrap();
            assert_eq!(index.reindex(&registry, false).unwrap().files_parsed, 1);
            assert_eq!(index.relation_candidate_differences().unwrap(), []);
            assert_eq!(references(index, word), before);
        });
    }
}
