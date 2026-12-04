//! String literals are kept for exact-text search: `"…"`, `'…'` and raw
//! `r"(…)"` text. Package and file names given to `library` or `source`
//! are skipped.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_lang_r::RParser;

#[test]
fn strings_are_collected_but_loader_arguments_are_not() {
    let parsed = mct_corpus::parse_source(
        &RParser,
        "R/report.R",
        "r",
        "library(\"ggplot2\")\nsource(\"R/util.R\")\nreport <- function(x) {\n  stop(\"input must be numeric\")\n  message('report finished today')\n  pattern <- r\"(match \\d+ items here)\"\n}\n",
    );
    let texts: Vec<_> = parsed.literals.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "input must be numeric",
            "report finished today",
            "match \\d+ items here",
        ]
    );
}
