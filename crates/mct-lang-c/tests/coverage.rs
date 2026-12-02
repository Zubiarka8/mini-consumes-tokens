//! Indexing coverage: `tests/coverage/` holds one of each C construct and
//! `tests/coverage/expected.toon` lists what must (and must not) be indexed
//! from it. See `mct_corpus::coverage`. C has no classes, methods or
//! inheritance: a `struct`/`union` is the record type, a function pointer
//! member is a field, and a macro stands in for the language feature.

use mct_lang_c::CParser;

#[test]
fn indexes_every_listed_construct() {
    mct_corpus::coverage::check(&CParser, env!("CARGO_MANIFEST_DIR"));
}
