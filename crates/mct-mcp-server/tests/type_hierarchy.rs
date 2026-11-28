//! `type_hierarchy` (issue #662): the `extends`/`implements` tree of a type,
//! up to its parents, down to its children, level by level.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "common/server.rs"]
mod server_fixture;
use server_fixture::build_server_at as build_server;

#[path = "common/all_content.rs"]
mod all_content;
use all_content::content_of;

use mct_mcp_server::server::MctServer;
use serde_json::{json, Value};

fn args(value: Value) -> serde_json::Map<String, Value> {
    let Value::Object(map) = value else {
        panic!("arguments must be an object")
    };
    map
}

async fn call(server: &MctServer, value: Value) -> String {
    let result = server
        .call_read_only_tool("type_hierarchy", Some(args(value)))
        .await
        .unwrap_or_else(|err| panic!("`type_hierarchy` failed: {}", err.message));
    content_of(&result)
}

const FILES: &[(&str, &str)] = &[
    ("src/Shape.java", "public interface Shape {}\n"),
    ("src/Named.java", "public interface Named {}\n"),
    (
        "src/Base.java",
        "public abstract class Base implements Shape {}\n",
    ),
    (
        "src/Circle.java",
        "public class Circle extends Base implements Named {}\n",
    ),
    ("src/Square.java", "public class Square extends Base {}\n"),
];

async fn fixture(name: &str) -> MctServer {
    fixture_of(name, FILES).await
}

async fn fixture_of(name: &str, files: &[(&str, &str)]) -> MctServer {
    let root = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (path, contents) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }
    build_server(&root).await
}

/// The text rows, without the header lines.
fn edges(out: &str) -> Vec<&str> {
    out.lines().filter(|line| line.starts_with("  ")).collect()
}

#[tokio::test]
async fn parents_climb_level_by_level() {
    let server = fixture("mct-hierarchy-parents").await;
    let out = call(
        &server,
        json!({ "symbol": "Circle", "direction": "parents", "format": "text" }),
    )
    .await;
    assert_eq!(
        edges(&out),
        [
            "  Circle extends Base [resolved] src/Circle.java:1 -> src/Base.java:1",
            "  Circle implements Named [resolved] src/Circle.java:1 -> src/Named.java:1",
            "    Base implements Shape [resolved] src/Base.java:1 -> src/Shape.java:1",
        ],
        "{out}"
    );
    assert!(!out.contains("children"), "{out}");
}

#[tokio::test]
async fn children_descend_through_implementations_and_subclasses() {
    let server = fixture("mct-hierarchy-children").await;
    let out = call(&server, json!({ "symbol": "Shape" })).await;
    assert!(
        out.contains("`Shape` extends or implements nothing"),
        "{out}"
    );
    assert!(out.contains("children within 3 level(s): 3"), "{out}");
    let rows: Vec<&str> = out.lines().filter(|line| line.contains(".java")).collect();
    assert_eq!(rows.len(), 3, "{out}");
    assert!(
        rows[0].contains("Base") && rows[0].starts_with("  1,"),
        "{out}"
    );
    assert!(
        rows[1].contains("Circle") && rows[1].starts_with("  2,"),
        "{out}"
    );
    assert!(
        rows[2].contains("Square") && rows[2].starts_with("  2,"),
        "{out}"
    );

    let shallow = call(
        &server,
        json!({ "symbol": "Shape", "direction": "children", "depth": 1, "format": "text" }),
    )
    .await;
    assert_eq!(
        edges(&shallow),
        ["  Base implements Shape [resolved] src/Base.java:1 -> src/Shape.java:1"],
        "{shallow}"
    );
}

#[tokio::test]
async fn the_limit_caps_edges_and_says_so() {
    let server = fixture("mct-hierarchy-limit").await;
    let out = call(
        &server,
        json!({ "symbol": "Base", "direction": "children", "limit": 1, "format": "text" }),
    )
    .await;
    assert_eq!(edges(&out).len(), 1, "{out}");
    assert!(out.contains("more exist"), "{out}");
}

#[tokio::test]
async fn an_unknown_type_or_direction_is_reported() {
    let server = fixture("mct-hierarchy-errors").await;
    let out = call(&server, json!({ "symbol": "Missing" })).await;
    assert_eq!(out, "No symbol named `Missing` is indexed.\n");

    let err = server
        .call_read_only_tool(
            "type_hierarchy",
            Some(args(json!({ "symbol": "Base", "direction": "up" }))),
        )
        .await
        .unwrap_err();
    assert!(err.message.contains("`direction`"), "{}", err.message);
}

#[tokio::test]
async fn a_cycle_visits_each_type_once() {
    let server = fixture_of(
        "mct-hierarchy-cycle",
        &[
            ("src/A.java", "class A extends B {}\n"),
            ("src/B.java", "class B extends A {}\n"),
        ],
    )
    .await;
    let out = call(
        &server,
        json!({ "symbol": "A", "direction": "parents", "depth": 6, "format": "text" }),
    )
    .await;
    assert_eq!(
        edges(&out),
        [
            "  A extends B [resolved] src/A.java:1 -> src/B.java:1",
            "    B extends A [resolved] src/B.java:1 -> src/A.java:1",
        ],
        "{out}"
    );
}
