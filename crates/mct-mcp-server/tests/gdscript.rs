#![allow(clippy::unwrap_used)]

use std::path::Path;

use mct_index::{ExcludeSet, Index, QueryScope, Resolution};
use mct_mcp_server::server::{GetFileSkeletonArgs, MctServer};
use rmcp::handler::server::wrapper::Parameters;

#[path = "common/content.rs"]
mod content;

#[tokio::test]
async fn gdscript_works_through_the_production_registry_and_index() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/gdscript-app");
    let mut index = Index::open_in_memory(&root, ExcludeSet::default()).unwrap();
    let registry = mct_languages::build_registry();
    index.reindex(&registry, true).unwrap();

    let player = index.find_symbol("WorkshopPlayer").unwrap();
    assert_eq!(player.len(), 1);
    assert_eq!(player[0].language, "gdscript");

    let singleton = index.find_symbol("WorkshopState").unwrap();
    assert_eq!(singleton.len(), 1);
    assert_eq!(singleton[0].relative_path, "game/project.godot");
    let autoloads = index.dependency_graph("game/project.godot", 1, 20).unwrap();
    assert!(
        autoloads
            .edges
            .iter()
            .any(|edge| edge.to == "game/scripts/helper.gd"),
        "{autoloads:?}"
    );

    let graph = index.dependency_graph("game/player.gd", 1, 20).unwrap();
    assert!(graph.external.is_empty(), "{graph:?}");
    for path in ["game/scripts/base.gd", "game/scripts/helper.gd"] {
        assert!(graph.edges.iter().any(|edge| edge.to == path), "{graph:?}");
    }

    let callers = index.find_callers("move").unwrap();
    assert!(
        callers
            .iter()
            .any(|hit| hit.from_symbol == "play" && hit.resolution == Resolution::Resolved),
        "{callers:?}"
    );
    let constructors = index.find_callers("_init").unwrap();
    assert!(
        constructors
            .iter()
            .any(|hit| hit.from_symbol == "_init" && hit.resolution == Resolution::Resolved),
        "{constructors:?}"
    );
    assert!(
        constructors
            .iter()
            .any(|hit| hit.from_symbol == "play" && hit.resolution == Resolution::Resolved),
        "{constructors:?}"
    );
    let literals = index
        .search_literals("Workshop player movement", QueryScope::default())
        .unwrap();
    assert_eq!(literals.len(), 1);

    let status = index.status().unwrap();
    assert!(
        status.dependencies.iter().any(|manifest| {
            manifest.manifest_path == "game/project.godot"
                && manifest.language == "gdscript"
                && manifest
                    .dependencies
                    .iter()
                    .any(|dep| dep.name == "res://addons/workshop/plugin.cfg")
        }),
        "{status:?}"
    );

    let http = index.find_callers("workshop").unwrap();
    assert!(
        http.iter()
            .any(|hit| hit.from_symbol == "play" && hit.resolution == Resolution::Resolved),
        "{http:?}"
    );

    let duplicates = mct_index::find_duplicate_groups(
        &index,
        &mct_languages::build_token_sources(),
        mct_index::DuplicateOptions {
            language: Some("gdscript".into()),
            min_tokens: 2,
            min_lines: 2,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(duplicates.complete, "{:?}", duplicates.skipped);
    assert!(duplicates.candidates_analyzed >= 4);
    assert!(!duplicates.groups.is_empty());
    assert!(duplicates
        .supported_languages
        .iter()
        .any(|language| language == "gdscript"));

    let server = MctServer::new(index, registry);
    let skeleton = server
        .get_file_skeleton(Parameters(GetFileSkeletonArgs {
            path: "game/player.gd".into(),
        }))
        .await
        .unwrap();
    let text = content::content_of(&skeleton);
    assert!(text.contains("class_name WorkshopPlayer"), "{text}");
    assert!(text.contains("func play(steps: int = 2) -> void"), "{text}");
    assert!(!text.contains("self.move(steps)"), "{text}");
}

#[path = "common/tempdir.rs"]
mod tempdir;

#[test]
fn an_incremental_edit_replaces_autoload_and_plugin_rows() {
    let root = tempdir::tempdir("mct-godot-autoload-");
    let manifest = root.join("project.godot");
    std::fs::write(
        &manifest,
        include_str!("fixtures/gdscript-app/game/project.godot"),
    )
    .unwrap();

    let mut index = Index::open_in_memory(&root, ExcludeSet::default()).unwrap();
    let registry = mct_languages::build_registry();
    index.reindex(&registry, false).unwrap();
    assert_eq!(index.find_symbol("WorkshopState").unwrap().len(), 1);

    std::fs::write(
        &manifest,
        "[autoload]\nNewState=\"*res://scripts/helper.gd\"\n[editor_plugins]\nenabled=PackedStringArray()\n",
    ).unwrap();
    index.reindex_paths(&registry, &[manifest]).unwrap();
    assert!(index.find_symbol("WorkshopState").unwrap().is_empty());
    assert_eq!(index.find_symbol("NewState").unwrap().len(), 1);
    assert!(index.status().unwrap().dependencies.is_empty());

    drop(index);
    std::fs::remove_dir_all(root).unwrap();
}

fn write(root: &Path, files: &[(&str, &str)]) {
    for (path, contents) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }
}

/// Two projects with the same names in one repository, and a script that
/// belongs to neither.
const TWO_PROJECTS: &[(&str, &str)] = &[
    ("a/project.godot", "[application]\nrun/main_scene=\"uid://main1\"\n[autoload]\nMusic=\"*res://music.gd\"\n"),
    ("a/music.gd", "extends Node\nfunc play():\n\tpass\n"),
    ("a/main.tscn", "[gd_scene format=3 uid=\"uid://main1\"]\n"),
    ("a/user.gd", "extends Node\nfunc run():\n\tMusic.play()\n\tShared.help()\nfunc only_b():\n\tOther.go()\n"),
    ("b/project.godot", "[autoload]\nOther=\"*res://other.gd\"\n"),
    // An own `play` of b's `Music` must not hide a's inherited one.
    ("b/music.gd", "class_name Music\nfunc play():\n\tpass\n"),
    ("b/other.gd", "extends Node\nfunc go():\n\tpass\n"),
    ("shared.gd", "class_name Shared\nstatic func help():\n\tpass\n"),
];

fn targets(index: &Index, function: &str) -> Vec<(String, Vec<String>)> {
    index
        .find_calls(function)
        .unwrap()
        .into_iter()
        .map(|hit| {
            let paths = hit.candidates.iter().map(|c| c.relative_path.clone());
            (hit.to_name.clone(), paths.collect())
        })
        .collect()
}

#[test]
fn names_resolve_inside_their_godot_project() {
    let dir = tempdir::tempdir("mct-godot-projects-");
    write(&dir, TWO_PROJECTS);
    let mut index = Index::open_in_memory(&dir, ExcludeSet::default()).unwrap();
    let registry = mct_languages::build_registry();
    index.reindex(&registry, true).unwrap();

    let call = |name: &str, path: &str| (name.to_string(), vec![path.to_string()]);
    assert_eq!(
        targets(&index, "run"),
        [call("play", "a/music.gd"), call("help", "shared.gd")]
    );
    assert_eq!(targets(&index, "only_b"), [("go".to_string(), vec![])]);
    let graph = index.dependency_graph("a/project.godot", 1, 20).unwrap();
    assert!(
        graph.edges.iter().any(|edge| edge.to == "a/main.tscn"),
        "{graph:?}"
    );

    // Without b's marker its files belong to no project, so a sees them
    // although no file of a was read again; with it back, the names part.
    let marker = dir.join("b/project.godot");
    std::fs::remove_file(&marker).unwrap();
    index.reindex(&registry, false).unwrap();
    assert_eq!(targets(&index, "run")[0].1.len(), 1);
    assert_eq!(targets(&index, "run")[0].1[0], "b/music.gd");
    write(&dir, &TWO_PROJECTS[4..5]);
    index
        .reindex_paths(&registry, std::slice::from_ref(&marker))
        .unwrap();
    assert_eq!(targets(&index, "run")[0], call("play", "a/music.gd"));
}

/// The files `b/user.gd` imports, and every relation with its candidates.
fn uid_state(index: &Index) -> (Vec<String>, Vec<(String, Vec<String>)>) {
    let graph = index.dependency_graph("b/user.gd", 1, 20).unwrap();
    let mut edges: Vec<_> = graph.edges.into_iter().map(|edge| edge.to).collect();
    edges.sort();
    let mut calls = targets(index, "run");
    calls.sort();
    (edges, calls)
}

/// A scene is found by an alias, its uid. A marker added or removed above it
/// changes its project without reading it again: every incremental state must
/// equal a fresh index, whichever reindex saw the marker.
#[test]
fn a_uid_link_follows_a_project_marker_like_a_fresh_index() {
    let dir = tempdir::tempdir("mct-godot-uid-");
    write(
        &dir,
        &[
            ("b/project.godot", "config_version=5\n"),
            (
                "b/user.gd",
                "extends Node\nfunc run():\n\tload(\"uid://abc1\")\n\tload(\"uid://own1\")\n",
            ),
            ("b/own.tscn", "[gd_scene format=3 uid=\"uid://own1\"]\n"),
            (
                "shared/scene.tscn",
                "[gd_scene format=3 uid=\"uid://abc1\"]\n",
            ),
        ],
    );
    let registry = mct_languages::build_registry();
    let mut index = Index::open_in_memory(&dir, ExcludeSet::default()).unwrap();
    index.reindex(&registry, true).unwrap();
    let marker = dir.join("shared/project.godot");
    let linked = ["b/own.tscn".to_string(), "shared/scene.tscn".to_string()];
    assert_eq!(uid_state(&index).0, linked);

    for by_path in [false, true] {
        for present in [true, false] {
            if present {
                std::fs::write(&marker, "config_version=5\n").unwrap();
            } else {
                std::fs::remove_file(&marker).unwrap();
            }
            if by_path {
                index
                    .reindex_paths(&registry, std::slice::from_ref(&marker))
                    .unwrap();
            } else {
                index.reindex(&registry, false).unwrap();
            }
            let expected = if present { &linked[..1] } else { &linked[..] };
            let state = uid_state(&index);
            assert_eq!(state.0, expected, "by path {by_path}, marker {present}");
            let mut fresh = Index::open_in_memory(&dir, ExcludeSet::default()).unwrap();
            fresh.reindex(&registry, true).unwrap();
            assert_eq!(state, uid_state(&fresh));
        }
    }
}

#[tokio::test]
async fn the_skeleton_of_project_godot_lists_its_autoloads() {
    let dir = tempdir::tempdir("mct-godot-skeleton-");
    write(&dir, TWO_PROJECTS);
    let mut index = Index::open_in_memory(&dir, ExcludeSet::default()).unwrap();
    index
        .reindex(&mct_languages::build_registry(), true)
        .unwrap();
    let server = MctServer::new(index, mct_languages::build_registry());
    let skeleton = server
        .get_file_skeleton(Parameters(GetFileSkeletonArgs {
            path: "a/project.godot".into(),
        }))
        .await
        .unwrap();
    let text = content::content_of(&skeleton);
    assert!(text.contains("Music="), "{text}");
}

#[tokio::test]
async fn an_empty_answer_says_that_files_failed_to_parse() {
    let dir = tempdir::tempdir("mct-godot-unparsed-");
    write(&dir, &[("a.gd", "func lost():\n\tpass\nfunc bad(:\n")]);
    let mut index = Index::open_in_memory(&dir, ExcludeSet::default()).unwrap();
    let registry = mct_languages::build_registry();
    index.reindex(&registry, true).unwrap();
    let server = MctServer::new(index, mct_languages::build_registry());
    let found = server
        .find_symbol(Parameters(
            serde_json::from_value(serde_json::json!({"name": "lost"})).unwrap(),
        ))
        .await
        .unwrap();
    let listed = server
        .list_symbols(Parameters(
            serde_json::from_value(serde_json::json!({"path": "a.gd"})).unwrap(),
        ))
        .await
        .unwrap();
    for answer in [found, listed] {
        let text = content::content_of(&answer);
        assert!(text.contains("Incomplete: 1 file(s) failed"), "{text}");
    }
}
