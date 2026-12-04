//! String literals are kept for exact-text search: double- and
//! single-quoted strings and heredocs, cut at each `#{…}`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_lang_ruby::RubyParser;

#[test]
fn strings_and_heredocs_are_collected() {
    let parsed = mct_corpus::parse_source(
        &RubyParser,
        "app/mailer.rb",
        "ruby",
        "def notify(user)\n  puts(\"Order shipped to #{user.name} today\")\n  log('payment failed: retry later')\n  body = <<~TEXT\n    Thanks for your order\n  TEXT\nend\n",
    );
    let texts: Vec<_> = parsed.literals.iter().map(|l| l.text.as_str()).collect();
    // The interpolation cuts the first string; the collector trims each
    // piece and drops the ones too short to be a message (` today`).
    assert_eq!(
        texts,
        [
            "Order shipped to",
            "payment failed: retry later",
            "Thanks for your order",
        ]
    );
}
