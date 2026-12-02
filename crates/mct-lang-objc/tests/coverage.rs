//! Indexing coverage: `tests/coverage/` holds one of each Objective-C
//! construct (C functions and globals, protocols, classes with superclasses,
//! properties, ivars, class and instance methods, categories) and
//! `tests/coverage/expected.toon` lists what must (and must not) be indexed
//! from it. See `mct_corpus::coverage`.

use mct_lang_objc::ObjcParser;

#[test]
fn indexes_every_listed_construct() {
    mct_corpus::coverage::check(&ObjcParser, env!("CARGO_MANIFEST_DIR"));
}
