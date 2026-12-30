//! Server templates (Jinja, Django, Handlebars) and loose but valid text in
//! an HTML file: a construct the grammar has no rule for must not drop the
//! file, positions stay those of the source, and markup that is really
//! broken is still a syntax error.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{LanguageParser, ParsedFile, RelationKind, SourceFile, SymbolKind};
use mct_lang_html::HtmlParser;

fn try_parse(source: &str) -> Result<ParsedFile, mct_core::ParseError> {
    HtmlParser.parse(&SourceFile {
        relative_path: "page.html".to_string(),
        contents: source.to_string(),
    })
}

fn parse(source: &str) -> ParsedFile {
    try_parse(source).unwrap_or_else(|e| panic!("{source}: {e}"))
}

fn ids(parsed: &ParsedFile) -> Vec<(&str, u32, u32)> {
    parsed
        .symbols
        .iter()
        .filter(|s| s.kind == SymbolKind::Element)
        .map(|s| (s.name.as_str(), s.location.line, s.location.column))
        .collect()
}

fn references(parsed: &ParsedFile) -> Vec<&str> {
    parsed
        .relations
        .iter()
        .filter(|r| r.kind == RelationKind::References)
        .map(|r| r.to_name.as_str())
        .collect()
}

#[test]
fn a_template_tag_does_not_drop_the_file() {
    for source in [
        "{% if stock > 0 %}<p id=\"a\">x</p>{% endif %}\n",
        "{% if stock < 2 %}<p id=\"a\">x</p>{% endif %}\n",
        "<option id=\"a\" {% if x == 'y' %}selected{% endif %}>x</option>\n",
        "<p id=\"a\" title=\"{{ t(\"k\") }}\">x</p>\n",
        "{# `errors` maps field -> message #}<p id=\"a\">x</p>\n",
        "{% if a\n > b %}<p id=\"a\">x</p>{% endif %}\n",
        "<p {% if a > b %}id=\"a\"{% endif %}>x</p>\n",
        "<!-- don't <b --><p id=\"a\" {% if x == 1 %}hidden{% endif %}>é</p>\n",
        "<% if (a > b) { %><p id=\"a\">x</p><% } %>\n",
        "<script>if (a < b) {}</script><p id=\"a\" {% if x == 1 %}hidden{% endif %}>a > b</p>\n",
    ] {
        let parsed = parse(source);
        assert_eq!(
            ids(&parsed).iter().map(|i| i.0).collect::<Vec<_>>(),
            ["a"],
            "{source}"
        );
    }
}

#[test]
fn text_a_browser_accepts_does_not_drop_the_file() {
    for source in [
        "<p id=\"a\">a > b</p>\n",
        "<p id=\"a\">a & b < c</p>\n",
        "<a id=\"a\" href=/x?z=1>x</a>\n",
        "<?xml version=\"1.0\"?><p id=\"a\">x</p>\n",
    ] {
        assert_eq!(ids(&parse(source)).len(), 1, "{source}");
    }
}

#[test]
fn positions_and_values_are_those_of_the_source() {
    let parsed = parse(
        "{% if año > 0 %}\n<p id=\"a\" title=\"Hola {{ user }} amigo\">uno > dos tres</p>\n{% endif %}<b id=\"b\">x</b>\n<link rel=\"stylesheet\" href=\"{% static 'a/b.css' %}\">\n",
    );
    assert_eq!(ids(&parsed), [("a", 2, 1), ("b", 3, 12)]);
    let texts: Vec<_> = parsed.literals.iter().map(|l| l.text.as_str()).collect();
    assert!(texts.iter().any(|t| t.contains("dos tres")), "{texts:?}");
    assert!(texts.contains(&"Hola {{ user }} amigo"), "{texts:?}");
    assert!(parsed
        .relations
        .iter()
        .any(|r| r.to_name == "{% static 'a/b.css' %}"));
}

#[test]
fn broken_markup_is_still_a_syntax_error() {
    for source in [
        "{% if a > b %}<p id=\"unterminated>x</p>\n",
        "<div id=\"a\" <span>a > b</div>\n",
    ] {
        assert!(try_parse(source).is_err(), "{source}");
    }
}

/// `{% %}` only separates classes; a token glued to a value, or cut by a
/// branch at its hyphen, is not a class name anyone wrote.
#[test]
fn class_names_leave_template_tags_out() {
    let of = |class: &str| {
        references(&parse(&format!("<p class=\"{class}\">x</p>\n")))
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        of("card {% if x %}on{% else %}off{% endif %}"),
        [".card", ".on", ".off"]
    );
    assert_eq!(
        of("field{% if e.get('k') %} is-invalid{% endif %}"),
        [".field", ".is-invalid"]
    );
    assert_eq!(of("btn-{{ kind }} {{ extra }} wide"), [".wide"]);
    assert_eq!(of("btn{% if x %}-lg{% endif %}"), [".btn"]);
}

/// Without an `id` the class belongs to the nearest element that has one,
/// or to the file.
#[test]
fn a_class_without_an_id_is_referenced_by_its_owner() {
    let parsed = parse("<p class=\"lead\">x</p><div id=\"box\"><b class=\"hot big\">x</b></div>\n");
    let owned: Vec<(&str, &str)> = parsed
        .relations
        .iter()
        .map(|r| {
            let from = parsed.symbols.iter().find(|s| s.id == r.from).unwrap();
            (from.name.as_str(), r.to_name.as_str())
        })
        .collect();
    assert_eq!(
        owned,
        [
            ("page", ".lead"),
            ("box", "#box"),
            ("box", ".hot"),
            ("box", ".big")
        ]
    );
}

#[test]
fn a_stylesheet_is_linked_when_rel_has_more_words() {
    let imports = |rel: &str| {
        parse(&format!("<link rel=\"{rel}\" href=\"a.css\">\n"))
            .relations
            .len()
    };
    assert_eq!(imports("preload stylesheet"), 2);
    assert_eq!(imports("alternate stylesheet"), 0);
    assert_eq!(imports("preload"), 0);
}
