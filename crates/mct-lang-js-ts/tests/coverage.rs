//! Indexing coverage: `tests/coverage/core.ts` holds one of each
//! TypeScript construct, and the other files the library patterns (an
//! Express server with `fetch`/`axios` calls, a React component, jQuery, a
//! Vue single-file component, an Angular component);
//! `tests/coverage/expected.toon` lists what must (and must not) be indexed
//! from them. See `mct_corpus::coverage`.

use mct_lang_js_ts::JsTsParser;

#[test]
fn indexes_every_listed_construct() {
    mct_corpus::coverage::check(&JsTsParser, env!("CARGO_MANIFEST_DIR"));
}
