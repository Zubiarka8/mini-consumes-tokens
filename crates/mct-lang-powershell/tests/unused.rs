//! Unused code: `tests/unused/` is a small project with used and unused
//! functions and types, including patterns the language calls without a
//! plain call by name; `tests/unused/expected.toon` lists which must be
//! reported unused and which must not. See
//! `mct_corpus::coverage::check_dead_code`.

use std::sync::Arc;

use mct_lang_powershell::PowerShellParser;

#[test]
fn reports_exactly_the_unused_symbols() {
    mct_corpus::coverage::check_dead_code(Arc::new(PowerShellParser), env!("CARGO_MANIFEST_DIR"));
}
