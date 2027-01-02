//! Which symbols count as top-level declarations for `get_file_skeleton` and
//! `get_project_overview`, on source shapes the shared `omni-app` fixture does
//! not cover.

// Test code: an unwrap()/expect() here means a broken test precondition.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;

use mct_index::{ExcludeSet, Index};
use mct_mcp_server::server::{GetFileSkeletonArgs, MctServer};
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

#[tokio::test]
async fn a_solidity_library_lists_its_functions_and_a_contract_stays_collapsed() {
    let project = Project::new(
        "solidity-library",
        &[(
            "contracts/Sums.sol",
            "pragma solidity ^0.8.20;\n\nlibrary Sums {\n    enum Mode { Up, Down }\n    struct Pair { uint256 left; }\n\n    function twice(\n        uint256 amount\n    ) internal pure returns (uint256) {\n        uint256 result = amount * 2;\n        return result;\n    }\n}\n\nlibrary Other{\n    function half(uint256 amount) internal pure returns (uint256) {\n        return amount / 2;\n    }\n}\n\n/// Not a library Vault.\ncontract Vault { // uses the library Sums\n    uint256 private stored;\n\n    function deposit(uint256 amount) external {\n        stored = Sums.twice(amount);\n    }\n}\n\ninterface IVault {\n    function withdraw(uint256 amount) external;\n}\n",
        )],
    );
    let text = skeleton_of(&project.server().await, "contracts/Sums.sol").await;
    for shown in [
        "library Sums {",
        "enum Mode {",
        "struct Pair {",
        "function twice(\n        uint256 amount\n    ) internal pure returns (uint256) {",
        "library Other{",
        "function half(uint256 amount)",
        "contract Vault {",
        "interface IVault {",
    ] {
        assert!(text.contains(shown), "{shown} is missing: {text}");
    }
    for hidden in ["result", "stored", "deposit", "withdraw"] {
        assert!(!text.contains(hidden), "{hidden} is shown: {text}");
    }
}

#[tokio::test]
async fn a_class_of_another_language_stays_collapsed() {
    let class = "class Library {\n  add(n) {\n    return n;\n  }\n}\n";
    let java = "class Library {\n  int add(int n) {\n    return n;\n  }\n}\n";
    let project = Project::new(
        "other-classes",
        &[
            ("Library.js", class),
            ("Library.java", java),
            ("Library.cs", java),
        ],
    );
    let server = project.server().await;
    for path in ["Library.js", "Library.java", "Library.cs"] {
        let text = skeleton_of(&server, path).await;
        assert!(text.contains("class Library"), "{path}: {text}");
        assert!(!text.contains("add("), "{path}: {text}");
    }
}
