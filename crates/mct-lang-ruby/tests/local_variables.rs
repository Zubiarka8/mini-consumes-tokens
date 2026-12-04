//! Parameters and locals of a Ruby method are `Variable`s of it: plain,
//! operator and multiple assignment, `for` and block variables. A nested
//! `def` or named closure keeps its own; file-scope locals are not symbols.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_lang_ruby::RubyParser;

fn locals(source: &str) -> Vec<(String, String)> {
    mct_corpus::local_variables(&RubyParser, "app/shop.rb", "ruby", source)
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

#[test]
fn parameters_then_locals_of_each_method() {
    let source = "\
class Cart
  def total(items, rate = 1)
    sum = 0
    count, last = 0, nil
    sum += 1
    for item in items do
      last = item
    end
    items.each { |entry, index| seen = entry }
    sum * rate
  end
end
";
    assert_eq!(
        locals(source),
        pairs(&[
            ("items", "total"),
            ("rate", "total"),
            ("sum", "total"),
            ("count", "total"),
            ("last", "total"),
            ("item", "total"),
            ("entry", "total"),
            ("index", "total"),
            ("seen", "total"),
        ])
    );
}

#[test]
fn nested_functions_keep_their_own_variables() {
    let source = "\
def outer(a)
  b = 1
  def inner(c)
    d = c
  end
  twice = ->(e) { f = e * 2 }
  g = lambda { |h| h }
end
";
    assert_eq!(
        locals(source),
        pairs(&[
            ("a", "outer"),
            ("c", "inner"),
            ("d", "inner"),
            ("e", "twice"),
            ("f", "twice"),
            ("h", "g"),
            ("b", "outer"),
        ])
    );
}

#[test]
fn file_scope_locals_and_globals() {
    // A file-scope local is not visible in any method: not a symbol. A
    // `$global` is a file-level `Variable`.
    let parsed =
        mct_corpus::parse_source(&RubyParser, "app/shop.rb", "ruby", "x = 1\n$count = 0\n");
    let variables: Vec<_> = parsed
        .symbols
        .iter()
        .filter(|s| s.kind == mct_core::SymbolKind::Variable)
        .map(|s| (s.name.as_str(), s.parent.as_deref()))
        .collect();
    assert_eq!(variables, [("$count", None)]);
}
