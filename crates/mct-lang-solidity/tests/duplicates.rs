//! Duplicate analysis over Solidity through the real index: the real
//! `SolidityParser` symbols and `SolidityTokenSource` tokens in the shared
//! `mct-index` engine.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use mct_core::{LanguageRegistry, TokenSourceRegistry};
use mct_index::{find_duplicate_groups, DuplicateOptions, DuplicateReport, ExcludeSet, Index};
use mct_lang_solidity::{SolidityParser, SolidityTokenSource};

struct Project {
    root: PathBuf,
    index: Index,
}

impl Project {
    fn new(files: &[(&str, &str)]) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "mct-solidity-duplicates-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let root = root.canonicalize().unwrap();
        for (path, contents) in files {
            fs::write(root.join(path), contents).unwrap();
        }
        let mut registry = LanguageRegistry::new();
        registry.register(Arc::new(SolidityParser));
        let mut index = Index::open_in_memory(&root, ExcludeSet::default()).unwrap();
        index.reindex(&registry, false).unwrap();
        Self { root, index }
    }

    fn report(&self) -> DuplicateReport {
        let mut sources = TokenSourceRegistry::new();
        sources.register(Arc::new(SolidityTokenSource));
        find_duplicate_groups(
            &self.index,
            &sources,
            DuplicateOptions {
                min_lines: 4,
                min_tokens: 20,
                ..DuplicateOptions::default()
            },
        )
        .unwrap()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn total(name: &str, factor: &str) -> String {
    format!(
        "contract C {{\n    function {name}(uint256[] memory items) public pure returns (uint256) {{\n        uint256 sum = 0;\n        for (uint256 i = 0; i < items.length; i++) {{\n            sum += items[i] * {factor};\n        }}\n        return sum;\n    }}\n}}\n"
    )
}

fn members(report: &DuplicateReport) -> Vec<Vec<(String, String)>> {
    report
        .groups
        .iter()
        .map(|group| {
            let mut members: Vec<_> = group
                .members
                .iter()
                .map(|m| (m.path.clone(), m.symbol_name.clone()))
                .collect();
            members.sort();
            members
        })
        .collect()
}

#[test]
fn solidity_is_a_supported_language() {
    let project = Project::new(&[("a.sol", &total("a", "2"))]);
    assert_eq!(project.report().supported_languages, vec!["solidity"]);
}

#[test]
fn the_same_method_body_in_two_files_is_one_group() {
    let project = Project::new(&[
        ("a.sol", &total("order_total", "2")),
        ("b.sol", &total("cart_total", "3")),
    ]);
    assert_eq!(
        members(&project.report()),
        [[
            ("a.sol".to_string(), "order_total".to_string()),
            ("b.sol".to_string(), "cart_total".to_string()),
        ]]
    );
}

#[test]
fn different_bodies_form_no_group() {
    let project = Project::new(&[
        ("a.sol", &total("order_total", "2")),
        (
            "b.sol",
            "contract G {\n    event Greeted(string name);\n    function greet(string memory name) public {\n        emit Greeted(name);\n    }\n}\n",
        ),
    ]);
    assert!(project.report().groups.is_empty());
}
