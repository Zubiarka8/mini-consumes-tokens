//! Duplicate code: `tests/duplicates/` holds renamed copies of the same
//! functions, methods and library patterns, and look-alikes that differ in
//! structure; `tests/duplicates/expected.toon` lists which must form a
//! group and which must not. See `mct_corpus::coverage::check_duplicates`.

use std::sync::Arc;

use mct_lang_swift::{SwiftParser, SwiftTokenSource};

#[test]
fn groups_exactly_the_cloned_functions() {
    mct_corpus::coverage::check_duplicates(
        Arc::new(SwiftParser),
        Arc::new(SwiftTokenSource),
        env!("CARGO_MANIFEST_DIR"),
    );
}
