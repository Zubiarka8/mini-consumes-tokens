//! Valid CSS the pinned grammar rejects must not drop the file, and masking
//! it (`src/repair.rs`) must not change what is extracted around it.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{LanguageParser, ParseError, ParsedFile, RelationKind, SourceFile, SymbolKind};
use mct_lang_css::CssParser;

fn try_parse(source: &str) -> Result<ParsedFile, ParseError> {
    CssParser.parse(&SourceFile {
        relative_path: "styles.css".to_string(),
        contents: source.to_string(),
    })
}

fn parse(source: &str) -> ParsedFile {
    try_parse(source).unwrap_or_else(|error| panic!("{error:?}: {source}"))
}

fn names(parsed: &ParsedFile, kind: SymbolKind) -> Vec<&str> {
    parsed
        .symbols
        .iter()
        .filter(|s| s.kind == kind)
        .map(|s| s.name.as_str())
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
fn one_rejected_construct_does_not_drop_the_file() {
    for construct in [
        ".a { background: url(../img/mode-32.svg); }",
        ".a { fill: url(#grad); }",
        ".a { color: red ! important; }",
        ".a { *zoom: 1; margin: 1px \\9; }",
        ".a { filter: progid:DXImageTransform.Microsoft.gradient(startColorstr='#1', enabled=false); }",
        ".a { color: if(style(--x: 1): red; else: blue); }",
        ".a { content: \"one\\\ntwo\"; }",
        ".a { ;; color: red;; };",
        ".a { @apply flex p-4 }",
        "@container card (min-width: 400px) { .a { color: red; } }",
        "@media (400px <= width <= 700px) { .a { color: red; } }",
        "@page :first { margin: 1in; }",
        "@font-feature-values Font One { @styleset { nice-style: 12; } }",
        "@theme { --color-*: initial; }",
        "@plugin \"x\" { themes: light --default, dark --prefersdark; }",
        "input[type=tel i]:dir(ltr) { color: red; }",
        "@unknown2 foo;",
    ] {
        let source = format!(".before {{}}\n{construct}\n#after {{}}\n");
        let parsed = parse(&source);
        let after = parsed.symbols.iter().find(|s| s.name == "#after").unwrap();
        // Offsets survive the masking: the line is that of the source.
        assert_eq!(after.location.line as usize, source.lines().count());
        assert!(names(&parsed, SymbolKind::Rule).contains(&".before"));
    }
}

#[test]
fn names_in_a_masked_file_are_the_ones_written() {
    let parsed = parse(
        "@import url(//cdn.example/x.css) layer(base) supports(display: grid);\n\
         @import \"theme.css\" layer(base);\n\
         :root { --gap:;--obj: {a: b}; --size: 2px; }\n\
         .café, .w-1\\/2, .\\31 0, #\\#id { background: url(a-32.svg) var(--bg, var(--alt)); }\n\
         .b { animation: spin 1s var(--ease) infinite ! important, \"fade out\" 2s; }\n\
         .c::after { content: \"Read more here\" url(a-32.svg); }\n\
         @keyframes spin { 33.3% { opacity: var(--mid); } }\n\
         @keyframes \"fade out\" { entry 0% { opacity: 0; } }\n",
    );
    let rules = names(&parsed, SymbolKind::Rule);
    for rule in [".café", ".w-1/2", ".10", "##id", ".b", ".c"] {
        assert!(rules.contains(&rule), "{rule}: {rules:?}");
    }
    assert!(!rules.iter().any(|r| r.contains('%') || *r == "to"));
    let mut variables = names(&parsed, SymbolKind::Variable);
    variables.sort_unstable();
    assert_eq!(variables, ["--gap", "--obj", "--size"]);
    let gap = parsed.symbols.iter().find(|s| s.name == "--gap").unwrap();
    assert_eq!((gap.location.line, gap.location.column), (3, 9));
    assert_eq!(names(&parsed, SymbolKind::Animation), ["spin", "fade out"]);
    assert_eq!(
        references(&parsed),
        ["--bg", "--alt", "spin", "--ease", "fade out", "--mid"]
    );
    let imports: Vec<&str> = parsed
        .relations
        .iter()
        .filter(|r| r.kind == RelationKind::Imports)
        .map(|r| r.to_name.as_str())
        .collect();
    assert_eq!(imports, ["//cdn.example/x.css", "theme.css", "theme"]);
    assert!(parsed.literals.iter().any(|l| l.text == "Read more here"));
}

#[test]
fn an_ampersand_after_a_space_is_resolved() {
    let parsed = parse(".btn { .dark & { color: red; } :is(.x, .y) & .z { color: red; } }");
    let rules = names(&parsed, SymbolKind::Rule);
    for rule in [".dark .btn", ":is(.x, .y) .btn .z"] {
        assert!(rules.contains(&rule), "{rule}: {rules:?}");
    }
}

#[test]
fn selectors_inside_a_function_are_found_by_name() {
    // The second source needs masking; both must give the same names.
    for tail in ["", ".x { fill: url(#grad); }"] {
        let parsed = parse(&format!(
            ":is(.a, #b) p:not(.c:hover) {{}} ::slotted(.d) {{}} li:lang(en) {{}} ::highlight(mark) {{}}\n{tail}"
        ));
        let rules = names(&parsed, SymbolKind::Rule);
        for rule in [".a", "#b", "p", ".c", ".d", "::highlight(mark)"] {
            assert!(rules.contains(&rule), "{rule}: {rules:?}");
        }
        // Arguments and names that select no element.
        for other in ["en", "highlight", "mark", "slotted"] {
            assert!(!rules.contains(&other), "{other}: {rules:?}");
        }
    }
}

#[test]
fn a_property_rule_defines_its_custom_property() {
    for tail in ["", ".x { fill: url(#grad); }"] {
        let parsed = parse(&format!(
            "@property --angle {{ syntax: \"<angle>\"; inherits: false; }}\n{tail}"
        ));
        assert_eq!(names(&parsed, SymbolKind::Variable), ["--angle"]);
    }
}

#[test]
fn broken_structure_is_still_a_syntax_error() {
    for source in [
        ".a { fill: url(#grad);",
        ".a { fill: url(#grad; }",
        ".a { fill: url(#grad); } }",
        ".a { fill: url(#grad); width: calc(1px; }",
        ".a { fill: url(#grad); content: \"open; }\n",
        ".a { fill: url(#grad); } /* open",
        ".a { fill: url(#grad); nonsense; }",
        ".a { fill: url(#grad); color:; }",
    ] {
        assert!(try_parse(source).is_err(), "accepted: {source}");
    }
}

#[test]
fn deeply_nested_functions_are_bounded() {
    let source = format!(
        "{}.a{} {{}} .b {{ fill: url(#g); }}",
        ":is(".repeat(2000),
        ")".repeat(2000)
    );
    // Only that it returns: no stack overflow, whatever the verdict.
    let _ = try_parse(&source);
}

/// Every name and reference of `source`, with runs of whitespace made one
/// space: a selector's name keeps the line breaks it is written with.
fn extracted(source: &str) -> Vec<String> {
    let parsed = parse(source);
    let symbols = parsed
        .symbols
        .iter()
        .map(|s| (format!("{:?}", s.kind), s.name.as_str()));
    let relations = parsed
        .relations
        .iter()
        .map(|r| (format!("{:?}", r.kind), r.to_name.as_str()));
    let mut all: Vec<String> = symbols
        .chain(relations)
        .map(|(kind, name)| {
            let name: Vec<&str> = name.split_whitespace().collect();
            format!("{kind} {}", name.join(" "))
        })
        .collect();
    // A custom property without a value is listed after the other symbols.
    all.sort_unstable();
    all
}

#[test]
fn any_whitespace_gives_the_same_extraction() {
    for construct in [
        ".p { .dark & { color: red; } }",
        ".p { .a & .b &.x:hover , .c & { .d & { color: red; } } }",
        ".p { .a > & { color: red; } & > & { color: red; } }",
        ".p { :is( .a & , & ) & { color: red; } li:nth-child( 2n of & & ) { color: red; } }",
        ".p { @media print { [ data-x = y ] & { color: red; } } }",
        ".p { .a /* c */ & { color: red; } } .a /* c */ .b { color: red; }",
        ".p { * & { color: red; } } .a _b { color: red; }",
        ".p { @apply flex p-4 }",
        ".p { --x: ; --y: }",
        "a[ href = \"x\" i ] .b { color: var( --a , 1. ) var( --b ); }",
        "@import url( a.css ) layer( x ) ; @keyframes k { 0% , 33.3% { color: red; } }",
    ] {
        // The last rule makes every variant need masking.
        let source = format!("{construct} .force {{ fill: url(#x); }}");
        let spaces = extracted(&source);
        assert!(spaces.contains(&"Rule .force".to_string()), "{source}");
        assert!(!spaces.iter().any(|n| n.contains("&")), "{spaces:?}");
        for blank in ["\n", "\r\n", "\n\t", "\n\n"] {
            let variant = source.replace(' ', blank);
            assert_eq!(extracted(&variant), spaces, "{variant:?}");
        }
    }
}

#[test]
fn an_ampersand_after_a_newline_keeps_its_line_and_names() {
    let parsed = parse(".parent { .dark\n& { color:red } } .force{fill:url(#x)}");
    let rules = names(&parsed, SymbolKind::Rule);
    assert_eq!(rules, [".parent", ".dark\n.parent", ".dark", ".force"]);
    let force = parsed.symbols.iter().find(|s| s.name == ".force").unwrap();
    assert_eq!((force.location.line, force.location.column), (2, 19));
}

#[test]
fn a_comment_in_a_selector_list_is_no_selector() {
    // The second source needs masking; both must give the same names.
    for tail in ["", " .x { fill: url(#grad); }"] {
        let parsed = parse(&format!(
            ".a, /* why */\n.b {{ .c, /* nested */ .d {{ color: red; }} }}{tail}"
        ));
        let rules = names(&parsed, SymbolKind::Rule);
        assert!(!rules.iter().any(|r| r.contains("/*")), "{rules:?}");
        assert!(rules.contains(&".b .d"), "{rules:?}");
    }
}
