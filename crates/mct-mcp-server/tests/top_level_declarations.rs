//! Which symbols count as top-level declarations for `get_file_skeleton` and
//! `get_project_overview`, on source shapes the shared `omni-app` fixture does
//! not cover.

// Test code: an unwrap()/expect() here means a broken test precondition.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;

use mct_index::{ExcludeSet, Index};
use mct_mcp_server::server::{GetFileSkeletonArgs, GetProjectOverviewArgs, MctServer};
use rmcp::handler::server::wrapper::Parameters;

/// A throwaway project under the OS temp dir, removed on drop.
struct Project {
    root: PathBuf,
}

impl Project {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let root =
            std::env::temp_dir().join(format!("mct-top-level-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (path, content) in files {
            let full = root.join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, content).unwrap();
        }
        Self { root }
    }

    async fn server(&self) -> MctServer {
        let registry = mct_mcp_server::registry::build_registry();
        let mut index = Index::open_in_memory(&self.root, ExcludeSet::default()).unwrap();
        index.reindex(&registry, false).unwrap();
        MctServer::new(index, registry)
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

async fn skeleton_of(server: &MctServer, path: &str) -> String {
    let result = server
        .get_file_skeleton(Parameters(GetFileSkeletonArgs {
            path: path.to_string(),
        }))
        .await
        .unwrap();
    result
        .content
        .first()
        .and_then(|block| block.as_text())
        .map(|t| t.text.clone())
        .unwrap_or_default()
}

async fn overview_of(server: &MctServer) -> String {
    let args = GetProjectOverviewArgs {
        path: None,
        language: None,
        max_symbols_per_module: Some(50),
        include_relations: None,
    };
    let result = server.get_project_overview(Parameters(args)).await.unwrap();
    result
        .content
        .first()
        .and_then(|block| block.as_text())
        .map(|t| t.text.clone())
        .unwrap_or_default()
}

#[tokio::test]
async fn go_package_sharing_a_name_with_a_type_keeps_its_top_level_declarations() {
    // `package ledger` and `type ledger` share a name. The type and the
    // package-level function `NewLedger` must stay top-level. The method `Add`
    // belongs to the type and must not be promoted.
    let project = Project::new(
        "go-package-type-collision",
        &[(
            "backend/ledger.go",
            "package ledger\n\ntype ledger struct {\n\ttotal int\n}\n\nfunc NewLedger() *ledger {\n\treturn &ledger{}\n}\n\nfunc (l *ledger) Add(n int) {\n\tl.total += n\n}\n",
        )],
    );
    let text = skeleton_of(&project.server().await, "backend/ledger.go").await;
    assert!(text.contains("type ledger struct"), "got: {text}");
    assert!(text.contains("NewLedger"), "got: {text}");
    assert!(!text.contains("Add("), "got: {text}");
}

/// Two libraries, one with its name on the next line, and contracts whose
/// comments and strings mention a library.
const LIBRARIES: &str = r#"// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

library Sums {
    enum Mode { Up, Down }
    struct Pair { uint256 left; }

    function twice(
        uint256 amount
    ) internal pure returns (uint256) {
        uint256 result = amount * 2;
        return result;
    }
}

library // the name follows
Split {
    function half(uint256 amount) internal pure returns (uint256) {
        return amount / 2;
    }
}

contract Vault { // library Vault
    string internal constant NOTE = "library Vault";
    uint256 internal stored;

    function deposit(uint256 amount) external {
        stored = Sums.twice(amount);
    }
}

/* library */ contract Plain {
    function hidden() external {}
}

interface IVault {
    function withdraw(uint256 amount) external;
}
"#;

const CONTRACT_MEMBERS: [&str; 5] = ["NOTE", "stored", "deposit", "hidden", "withdraw"];

#[tokio::test]
async fn a_solidity_library_lists_its_functions_and_a_contract_stays_collapsed() {
    // One library has the name of the file, and so of its module.
    let project = Project::new(
        "solidity-library",
        &[("Sums.sol", LIBRARIES), ("Other.sol", LIBRARIES)],
    );
    let server = project.server().await;
    for path in ["Sums.sol", "Other.sol"] {
        let text = skeleton_of(&server, path).await;
        for shown in [
            "library Sums {",
            "enum Mode {",
            "struct Pair {",
            "function twice(\n        uint256 amount\n    ) internal pure returns (uint256) {",
            "Split {",
            "function half(uint256 amount)",
            "contract Vault {",
            "contract Plain {",
            "interface IVault {",
        ] {
            assert!(text.contains(shown), "{path}: {shown} is missing: {text}");
        }
        assert!(!text.contains("result"), "{path}: {text}");
        for hidden in CONTRACT_MEMBERS {
            assert!(!text.contains(hidden), "{path}: {hidden} is shown: {text}");
        }
    }
}

#[tokio::test]
async fn the_overview_lists_the_functions_of_a_library_and_not_those_of_a_contract() {
    // `Same.sol` declares a contract with the name of the library.
    let project = Project::new(
        "solidity-overview",
        &[
            ("Other.sol", LIBRARIES),
            (
                "Same.sol",
                "contract Sums {\n    function other() external {}\n}\n",
            ),
        ],
    );
    let text = overview_of(&project.server().await).await;
    for shown in [
        "[class] Sums",
        "[method] twice",
        "[enum] Mode",
        "[struct] Pair",
        "[class] Split",
        "[method] half",
        "[class] Vault",
        "[interface] IVault",
    ] {
        assert!(text.contains(shown), "{shown} is missing: {text}");
    }
    assert!(!text.contains("other"), "got: {text}");
    for hidden in CONTRACT_MEMBERS {
        assert!(!text.contains(hidden), "{hidden} is shown: {text}");
    }
}

/// A C# `static class` and a Kotlin `object` group functions too, but their
/// outline has always been the type alone.
#[tokio::test]
async fn a_class_of_another_language_stays_collapsed() {
    let class = "class Library {\n  add(n) {\n    return n;\n  }\n}\n";
    let java = "class Library {\n  static int add(int n) {\n    return n;\n  }\n}\n";
    let csharp = "static class Library {\n  static int add(int n) {\n    return n;\n  }\n}\n";
    let kotlin = "object Library {\n  fun add(n: Int): Int {\n    return n\n  }\n}\n";
    let python = "class Library:  # library Library\n    def add(self, n):\n        return n\n";
    let files = [
        ("a/Library.js", class),
        ("b/Library.java", java),
        ("c/Library.cs", csharp),
        ("d/Library.kt", kotlin),
        ("e/Library.py", python),
    ];
    let project = Project::new("other-classes", &files);
    let server = project.server().await;
    for (path, _) in files {
        let text = skeleton_of(&server, path).await;
        assert!(text.contains("Library"), "{path}: {text}");
        assert!(!text.contains("add("), "{path}: {text}");
    }
    let text = overview_of(&server).await;
    assert!(text.contains("e/Library.py"), "got: {text}");
    assert!(!text.contains("] add"), "got: {text}");
}
