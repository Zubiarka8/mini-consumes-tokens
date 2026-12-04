//! File-level `Imports` evidence: `require_relative` names the module of the
//! file next to the requiring one; `require 'a/b'` a `b.rb` under `a`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::sync::Arc;

use mct_index::Resolution;
use mct_lang_ruby::RubyParser;

#[test]
fn require_relative_resolves_across_directories() {
    let index = mct_corpus::open_indexed(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/shop"),
        Arc::new(RubyParser),
        3,
        "shop fixture",
    );
    assert_eq!(
        mct_corpus::import_hits_from(&index, "main.rb", "cart"),
        [(Resolution::Resolved, Some("lib/cart.rb".to_string()))]
    );
    assert_eq!(
        mct_corpus::import_hits_from(&index, "lib/cart.rb", "logger"),
        [(Resolution::Resolved, Some("lib/logger.rb".to_string()))]
    );
}

#[test]
fn require_of_a_gem_resolves_to_no_file() {
    let parsed = mct_corpus::parse_source(
        &RubyParser,
        "app/main.rb",
        "ruby",
        "require 'json'\nrequire 'active_support/core_ext'\n",
    );
    let imports: Vec<_> = parsed
        .relations
        .iter()
        .map(|r| r.to_name.as_str())
        .collect();
    assert_eq!(imports, ["json", "core_ext"]);
    // `active_support/core_ext` only matches a `core_ext.rb` under a
    // directory named `active_support`.
    assert_eq!(
        parsed.relation_targets[1].module.as_deref(),
        Some("active_support")
    );
}
