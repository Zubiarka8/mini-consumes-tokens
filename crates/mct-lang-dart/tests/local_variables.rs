//! Parameters and locals of a Dart callable are `Variable`s of it:
//! `var`/`final`/typed declarations (each name of `int a, b`) and loop
//! variables. A local function or named closure keeps its own.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_lang_dart::DartParser;

fn locals(source: &str) -> Vec<(String, String)> {
    mct_corpus::local_variables(&DartParser, "lib/shop.dart", "dart", source)
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

#[test]
fn parameters_then_locals_of_each_callable() {
    let source = "\
int total(List<int> items, {int rate = 1}) {
  var sum = 0;
  final int count = 0, last = 1;
  for (var i = 0; i < items.length; i++) {}
  for (final item in items) {
    sum += item;
  }
  return sum * rate;
}
";
    assert_eq!(
        locals(source),
        pairs(&[
            ("items", "total"),
            ("rate", "total"),
            ("sum", "total"),
            ("count", "total"),
            ("last", "total"),
            ("i", "total"),
            ("item", "total"),
        ])
    );
}

#[test]
fn nested_functions_keep_their_own_variables() {
    let source = "\
void outer(int a) {
  var b = 1;
  int inner(int c) {
    var d = c;
    return d;
  }
  final twice = (int e) {
    var f = e * 2;
    return f;
  };
}
";
    assert_eq!(
        locals(source),
        pairs(&[
            ("a", "outer"),
            ("c", "inner"),
            ("d", "inner"),
            ("e", "twice"),
            ("f", "twice"),
            ("b", "outer"),
        ])
    );
}

#[test]
fn top_level_variables_are_file_level() {
    let parsed = mct_corpus::parse_source(
        &DartParser,
        "lib/shop.dart",
        "dart",
        "var counter = 0;\nconst limit = 3;\n",
    );
    let globals: Vec<_> = parsed
        .symbols
        .iter()
        .filter(|s| s.parent.is_none() && s.kind != mct_core::SymbolKind::Module)
        .map(|s| (s.name.as_str(), s.kind))
        .collect();
    assert_eq!(
        globals,
        [
            ("counter", mct_core::SymbolKind::Variable),
            ("limit", mct_core::SymbolKind::Constant),
        ]
    );
}
