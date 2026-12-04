//! Unused code: `tests/unused/` is a small project with used and unused
//! functions and classes; `tests/unused/expected.toon` lists which must be
//! reported unused and which must not. Methods are never candidates (see
//! `mct_index::DEAD_CODE_KIND_ALLOWLIST`). See
//! `mct_corpus::coverage::check_dead_code`.

use std::sync::Arc;

use mct_lang_dart::DartParser;

#[test]
fn reports_exactly_the_unused_symbols() {
    mct_corpus::coverage::check_dead_code(Arc::new(DartParser), env!("CARGO_MANIFEST_DIR"));
}
