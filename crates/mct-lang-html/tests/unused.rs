//! Unused code across HTML and JavaScript: `tests/unused/` is a page whose
//! inline event handlers call functions of its script, and
//! `tests/unused/expected.toon` lists which script functions must be
//! reported unused and which the page keeps alive. See
//! `mct_corpus::coverage::check_dead_code_with`.

use std::sync::Arc;

use mct_lang_html::HtmlParser;
use mct_lang_js_ts::JsTsParser;

#[test]
fn an_inline_handler_keeps_the_function_it_calls_alive() {
    mct_corpus::coverage::check_dead_code_with(
        vec![Arc::new(HtmlParser), Arc::new(JsTsParser)],
        env!("CARGO_MANIFEST_DIR"),
    );
}
