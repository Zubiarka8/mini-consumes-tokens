//! Duplicate code: `tests/duplicates/` holds renamed copies of the same
//! functions, methods and library patterns, and look-alikes that differ in
//! structure; `tests/duplicates/expected.toon` lists which must form a
//! group and which must not. A function-like macro's body is one unparsed
//! `preproc_arg` token, so the two copied macros stay below the token
//! threshold; they are there to check that a macro's span matches its
//! symbol, since a mismatch is reported as a skip. See `mct_corpus::coverage::check_duplicates`.

use std::sync::Arc;

use mct_lang_c::{CParser, CTokenSource};

#[test]
fn groups_exactly_the_cloned_functions() {
    mct_corpus::coverage::check_duplicates(
        Arc::new(CParser),
        Arc::new(CTokenSource),
        env!("CARGO_MANIFEST_DIR"),
    );
}
