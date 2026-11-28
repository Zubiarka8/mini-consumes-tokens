//! `find_tests` (issue #659): the tests that reach a symbol, or every test
//! under a path, each with the reason it is a test.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "common/server.rs"]
mod server_fixture;
use server_fixture::build_server_at as build_server;

#[path = "common/all_content.rs"]
mod all_content;
use all_content::content_of;

use mct_mcp_server::server::MctServer;
use serde_json::{json, Value};

async fn call(server: &MctServer, tool: &str, args: Value) -> String {
    let Value::Object(map) = args else {
        panic!("arguments must be an object")
    };
    let result = server
        .call_read_only_tool(tool, Some(map))
        .await
        .unwrap_or_else(|err| panic!("`{tool}` failed: {}", err.message));
    content_of(&result)
}

fn write_fixture(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (path, contents) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }
    root
}

const TEXT_RS: &str = "pub fn render(x: u32) -> u32 {\n    x\n}\n\n\
pub fn attest_render() -> u32 {\n    render(3)\n}\n\n\
fn helper() -> u32 {\n    render(5)\n}\n\n\
#[cfg(test)]\nmod tests {\n    use super::*;\n\n\
    #[test]\n    fn renders_one() {\n        let out = render(1);\n        assert_eq!(out, 1);\n    }\n\n\
    #[tokio::test]\n    async fn renders_async() {\n        render(2);\n    }\n\n\
    #[test]\n    fn via_helper() {\n        helper();\n    }\n}\n";

async fn fixture(name: &str) -> MctServer {
    let root = write_fixture(
        name,
        &[
            ("src/text.rs", TEXT_RS),
            (
                "tests/render.rs",
                "fn check_render() {\n    render(4);\n}\n",
            ),
        ],
    );
    build_server(&root).await
}

/// The row of test `name` in a TOON table.
fn row<'a>(out: &'a str, name: &str) -> &'a str {
    out.lines()
        .find(|line| line.contains(&format!(",{name},")))
        .unwrap_or_else(|| panic!("no `{name}` row in:\n{out}"))
}

#[tokio::test]
async fn the_tests_of_a_symbol_say_why_and_how_far() {
    let server = fixture("mct-find-tests-symbol").await;

    let toon = call(&server, "find_tests", json!({ "symbol": "render" })).await;
    assert!(
        toon.starts_with("Tests reaching `render` within 2 hop(s): 4\n"),
        "{toon}"
    );
    assert!(
        toon.contains("tests[4]{path,line,column,language,test,reason,affected,depth}:"),
        "{toon}"
    );
    assert!(
        row(&toon, "renders_one").ends_with(",#[test],likely,1"),
        "{toon}"
    );
    assert!(
        row(&toon, "renders_async").ends_with(",#[tokio::test],likely,1"),
        "{toon}"
    );
    assert!(row(&toon, "check_render").contains(",path,"), "{toon}");
    // Through `helper`, which is no test.
    assert!(
        row(&toon, "via_helper").ends_with(",#[test],likely,2"),
        "{toon}"
    );
    assert!(!toon.contains("attest_render"), "{toon}");
    assert!(!toon.contains(",helper,"), "{toon}");

    let direct = call(
        &server,
        "find_tests",
        json!({ "symbol": "render", "depth": 1, "format": "text" }),
    )
    .await;
    assert!(
        direct.starts_with("Tests reaching `render` within 1 hop(s): 3\n"),
        "{direct}"
    );
    assert!(
        direct.contains("[rust] renders_one (#[test])\n"),
        "{direct}"
    );
    assert!(
        direct.contains("[rust] check_render (test path)\n"),
        "{direct}"
    );
    assert!(!direct.contains("via_helper"), "{direct}");

    let none = call(
        &server,
        "find_tests",
        json!({ "symbol": "attest_render", "format": "text" }),
    )
    .await;
    assert!(
        none.starts_with("No test reaches `attest_render` within 2 hop(s)."),
        "{none}"
    );
}

#[tokio::test]
async fn without_a_symbol_every_test_under_a_path_is_listed() {
    let server = fixture("mct-find-tests-list").await;

    let file = call(&server, "find_tests", json!({ "path": "src/text.rs" })).await;
    assert!(file.starts_with("Tests under `src/text.rs`: 3\n"), "{file}");
    assert!(
        file.contains("tests[3]{path,line,language,test,kind,reason}:"),
        "{file}"
    );
    // Declared tests, in source order; never an ordinary function.
    let order: Vec<_> = ["renders_one", "renders_async", "via_helper"]
        .iter()
        .map(|name| file.find(&format!(",{name},")).unwrap())
        .collect();
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{file}");
    for name in ["render", "attest_render", "helper"] {
        assert!(!file.contains(&format!(",{name},")), "{name}:\n{file}");
    }

    let project = call(
        &server,
        "find_tests",
        json!({ "format": "text", "limit": 10 }),
    )
    .await;
    assert!(
        project.starts_with("Tests in the project: 4\n"),
        "{project}"
    );
    // Declared tests come before the ones only a path convention names.
    let declared = project.find("via_helper (#[test])").unwrap();
    let by_path = project.find("check_render (test path)").unwrap();
    assert!(declared < by_path, "{project}");
    // A file's module is no test, even under tests/.
    assert!(!project.contains("] render "), "{project}");

    let page = call(
        &server,
        "find_tests",
        json!({ "format": "text", "limit": 1, "offset": 1 }),
    )
    .await;
    assert!(
        page.contains("(showing 1 starting at offset 1, 2 more available"),
        "{page}"
    );
}

/// `call` runs every tool through the `batch` dispatcher, so the other
/// tests already prove `find_tests` runs in a batch.
#[tokio::test]
async fn find_tests_is_listed_in_its_category() {
    let server = fixture("mct-find-tests-category").await;

    let categories = call(&server, "discover_tool_categories", json!({})).await;
    let relations = categories
        .split("\nmaintenance:")
        .next()
        .and_then(|head| head.split("relations:\n").nth(1))
        .unwrap_or_else(|| panic!("no relations section in:\n{categories}"));
    assert!(
        relations.contains("  find_tests — tests covering a symbol"),
        "{categories}"
    );
}
