//! String literals are kept for exact-text search: every quote style, cut
//! at each `$name` or `${…}` interpolation.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_lang_dart::DartParser;

#[test]
fn strings_are_collected_and_cut_at_interpolations() {
    let parsed = mct_corpus::parse_source(
        &DartParser,
        "lib/mailer.dart",
        "dart",
        "void notify(User user) {\n  print(\"Order shipped to ${user.name} today\");\n  log('payment failed: retry later');\n  const body = '''Thanks for your order''';\n  final path = r'C:\\\\temp\\\\out';\n}\n",
    );
    let texts: Vec<_> = parsed.literals.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "Order shipped to",
            "payment failed: retry later",
            "Thanks for your order",
        ]
    );
}
