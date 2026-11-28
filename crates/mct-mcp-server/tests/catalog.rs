//! Verifies the live tool catalog the MCP server actually registers (not
//! just the TTC parser in isolation): every tool's `rmcp` description comes
//! from `tools.ttc`'s expansion, not the compiled-in fallback literal, and
//! the whole catalog's footprint stays within the token-reduction budget
//! this migration exists for (see issue #14 / CLAUDE.md's TTC section).

// Test code: an unwrap()/expect() here means a broken test precondition —
// see crates/mct-mcp-server/src/ for the production-code no-unwrap policy.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;

use mct_index::{ExcludeSet, Index};
use mct_mcp_server::server::{MctServer, ServerOptions};
use mct_mcp_server::ttc;

fn fixture_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/compute-app")
}

async fn build_server() -> MctServer {
    let registry = mct_mcp_server::registry::build_registry();
    let mut index = Index::open_in_memory(&fixture_root(), ExcludeSet::default()).unwrap();
    index.reindex(&registry, false).unwrap();
    // Tool Attention on: the only build that registers every known tool
    // (`select_tools` is removed when it is off).
    let mut options = ServerOptions::from_env();
    options.tool_attention = true;
    MctServer::with_options(index, registry, options)
}

#[tokio::test]
async fn every_known_tool_is_registered_with_its_ttc_expanded_description() {
    let server = build_server().await;
    let catalog = server.tool_catalog();

    assert_eq!(
        catalog.len(),
        ttc::KNOWN_TOOL_NAMES.len(),
        "registered tool count drifted from ttc::KNOWN_TOOL_NAMES"
    );

    let entries = ttc::parse(ttc::CATALOG_SOURCE).expect("tools.ttc must parse");
    for tool in &catalog {
        let expected = entries
            .get(tool.name.as_ref())
            .unwrap_or_else(|| panic!("no TTC entry for registered tool `{}`", tool.name))
            .expand();
        let actual = tool
            .description
            .as_deref()
            .unwrap_or_else(|| panic!("tool `{}` has no description at all", tool.name));
        assert_eq!(
            actual, expected,
            "tool `{}`'s live description is not the TTC expansion — the compiled-in \
             fallback leaked through (TTC parse/apply must have silently failed)",
            tool.name
        );
    }
}

#[tokio::test]
async fn every_registered_tool_has_a_non_empty_input_schema_object() {
    // Migrating descriptions must not have disturbed parameter schemas —
    // every tool still advertises its (possibly empty-properties, but
    // present) input schema object to the client.
    let server = build_server().await;
    for tool in server.tool_catalog() {
        assert!(
            tool.input_schema.contains_key("type"),
            "tool `{}` lost its input schema `type` field",
            tool.name
        );
    }
}

#[tokio::test]
async fn the_full_catalogs_serialized_footprint_is_well_under_the_pre_ttc_size() {
    let server = build_server().await;
    let catalog = server.tool_catalog();

    let description_bytes: usize = catalog
        .iter()
        .filter_map(|t| t.description.as_deref())
        .map(str::len)
        .sum();

    // The pre-TTC prose descriptions (measured directly from the strings
    // that were in `#[tool(description = "...")]` before this migration)
    // summed to 6428 bytes across 11 tools; the TTC-expanded catalog started
    // at 2024 bytes (~68.5% smaller) and sits at ~2678 bytes across today's
    // 14 tools after `discover_tool_categories`/`get_tool_schema` (issue
    // #15) were added, then ~2913 bytes across 15 tools once
    // `search_symbols` (issue #58) landed, then ~3097 bytes across 16 tools
    // with `hybrid_search` (issue #61), then ~3334 bytes across 17 tools
    // with `batch` (issue #20), then ~3662 bytes across 18 tools with
    // `build_context_pack` (issue #27; `hybrid_search`'s exact-phrase wording
    // had already taken the catalog to ~3470), then ~4103 bytes across 20
    // tools with `semantic_search` and `select_tools` (issue #11). The
    // `search_symbols_like` / `hybrid_search_like` rename kept the old names
    // as two short deprecated aliases and `find_references` gained its `sort`
    // note (~4662 bytes together), which moved the guard from 4300 to 4800; drop the aliases' bytes
    // again when they are removed. `diff_impact` (issue #632) took it to
    // ~4930, past the guard, which moved from 4800 to 5200 to leave room
    // for `find_path` (issue #633). `find_files` (issue #629) took it to
    // ~5270 and the guard to 5400. `find_tests` (issue #659) and
    // `type_hierarchy` (issue #662) took it to ~5510 and the guard to 5700.
    // It is a regression guard with headroom,
    // not a precise assertion — bump it
    // (with a note here) rather than loosen it silently if a future tool
    // needs the room.
    assert!(
        description_bytes < 5_700,
        "tool catalog description bytes grew to {description_bytes}, expected well under 5700 \
         (TTC's whole point is a compact catalog)"
    );
}
