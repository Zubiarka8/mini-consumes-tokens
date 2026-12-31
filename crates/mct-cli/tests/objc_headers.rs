//! An Objective-C method declared in a header and defined in a `.m` file is
//! one method: a call resolves to its definition, and a walk goes on from it.

// Test code: a failed unwrap()/expect() here means a broken test
// precondition, not production code parsing untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_index::{ExcludeSet, Index, Resolution};

fn with_index(name: &str, files: &[(&str, &str)], check: impl FnOnce(&Index)) {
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
    check(&index);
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
