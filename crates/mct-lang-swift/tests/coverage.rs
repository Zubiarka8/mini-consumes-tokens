//! Indexing coverage: `tests/coverage/Coverage.swift` holds one of each
//! construct and `tests/coverage/expected.toon` lists what must (and must
//! not) be indexed from it. See `mct_corpus::coverage`.

use mct_lang_swift::SwiftParser;

#[test]
fn indexes_every_listed_construct() {
    mct_corpus::coverage::check(&SwiftParser, env!("CARGO_MANIFEST_DIR"));
}
