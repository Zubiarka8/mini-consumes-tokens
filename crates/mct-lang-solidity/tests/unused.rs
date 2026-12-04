//! Unused code: `tests/unused/` is a small project with used and unused
//! functions and contracts; `tests/unused/expected.toon` lists which must be
//! reported unused and which must not. Methods are never candidates (see
//! `mct_index::DEAD_CODE_KIND_ALLOWLIST`). See
//! `mct_corpus::coverage::check_dead_code`. A deployed contract (`Main`)
//! has no caller in the repository, so it is reported too.

use std::sync::Arc;

use mct_lang_solidity::SolidityParser;

#[test]
fn reports_exactly_the_unused_symbols() {
    mct_corpus::coverage::check_dead_code(Arc::new(SolidityParser), env!("CARGO_MANIFEST_DIR"));
}
