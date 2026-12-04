//! File-level `Imports` evidence: `source("R/cart.R")` names the module
//! `cart`, pinned to that path from the project root; `library(x)` names an
//! external package.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::sync::Arc;

use mct_index::Resolution;
use mct_lang_r::RParser;

#[test]
fn sourced_files_resolve_across_directories() {
    let index = mct_corpus::open_indexed(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/shop"),
        Arc::new(RParser),
        3,
        "shop fixture",
    );
    assert_eq!(
        mct_corpus::import_hits_from(&index, "main.R", "cart"),
        [(Resolution::Resolved, Some("R/cart.R".to_string()))]
    );
    assert_eq!(
        mct_corpus::import_hits_from(&index, "R/cart.R", "logger"),
        [(Resolution::Resolved, Some("R/logger.R".to_string()))]
    );
}

#[test]
fn packages_are_external() {
    let parsed = mct_corpus::parse_source(
        &RParser,
        "R/main.R",
        "r",
        "library(dplyr)\nrequireNamespace(\"jsonlite\")\nsource(\"./R/util.R\")\nsource(\"../shared.R\")\n",
    );
    let imports: Vec<_> = parsed
        .relations
        .iter()
        .map(|r| r.to_name.as_str())
        .collect();
    assert_eq!(imports, ["dplyr", "jsonlite", "util", "shared"]);
    let targets = &parsed.relation_targets;
    assert!(targets[0].external && targets[1].external);
    assert_eq!(targets[2].path.as_deref(), Some("R/util.R"));
    assert!(!targets[3].external);
    assert_eq!(targets[3].path, None);
}
