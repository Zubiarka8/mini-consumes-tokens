//! Unused code: `tests/unused/` is a small project with used and unused
//! functions and types, including library patterns a framework calls by
//! convention; `tests/unused/expected.toon` lists which must be reported
//! unused and which must not. See `mct_corpus::coverage::check_dead_code`.

use std::sync::Arc;

use mct_lang_objc::ObjcParser;

#[test]
fn reports_exactly_the_unused_symbols() {
    mct_corpus::coverage::check_dead_code(Arc::new(ObjcParser), env!("CARGO_MANIFEST_DIR"));
}
