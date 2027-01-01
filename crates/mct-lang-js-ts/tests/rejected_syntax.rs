//! Valid TypeScript that `tree-sitter-typescript` 0.23.2 cannot read: the
//! file is read again with those spots masked (`src/repair.rs`), and every
//! name, type and line stays the one written in the source.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{LanguageParser, ParsedFile, RelationKind, SourceFile, TokenSource};
use mct_lang_js_ts::{JsTsParser, JsTsTokenSource};

fn parse(path: &str, source: &str) -> Option<ParsedFile> {
    JsTsParser
        .parse(&SourceFile {
            relative_path: path.to_string(),
            contents: source.to_string(),
        })
        .ok()
}

#[test]
fn valid_syntax_the_grammar_rejects_is_indexed() {
    for source in [
        "let a: import('net').Socket[] = [];",
        "let a: import('x').M['b']['c'];",
        "let a: Extract<import('x', { with: { a: 'b' } }).M, { b: 1 }>;",
        "function f(a: readonly import('./x.js').a.B[]) {}",
        "const a = await original<typeof import('pkg')>();",
        "for (let i = 1; i < unique.length; i++) { f(i); }",
        "const a = i < infer.length || i < keyof.length || i < abstract.length;",
        "interface A {\n  note: string\n  abstract: string\n  abstract?: number\n}",
        "const a: [spoken: string, symbol: string][] = [];",
        "export type * from './x';\nexport type * as y from './x';",
        "export { a } from './a' with { type: 'json' };",
        "function f<const T, const U>(x: T) {}\nclass B<in out T, out U> {}",
        "interface A<\n  /** note */\n  out T extends object = {},\n> {}",
        "class A {\n  accessor x = 1;\n  static accessor y = 2;\n}",
    ] {
        let source = format!("{source}\nfunction after() {{}}\n");
        let parsed = parse("src/a.ts", &source).unwrap_or_else(|| panic!("rejected: {source}"));
        assert!(parsed.symbols.iter().any(|s| s.name == "after"), "{source}");
    }
}

#[test]
fn a_bare_ampersand_in_jsx_text_is_text() {
    let source = "const Page = () => <p>Look & feel, R&D &amp; a && b <b>{a && b & c}</b></p>;\n";
    for path in ["src/a.tsx", "src/a.jsx"] {
        let parsed = parse(path, source).unwrap_or_else(|| panic!("rejected: {path}"));
        assert!(parsed.symbols.iter().any(|s| s.name == "Page"));
    }
}

#[test]
fn syntax_errors_are_still_rejected() {
    for source in [
        "let a: import('net').Socket[] = [;",
        "export type * from './x'; function {",
        "interface A { abstract: string",
        "const a = 'import(\"x\").T[]' b c;",
    ] {
        assert!(parse("src/a.ts", source).is_none(), "accepted: {source}");
    }
}

/// A mask never makes an error valid: each of these would parse if the spot
/// it masks elsewhere were masked here too.
#[test]
fn a_mask_never_hides_an_error() {
    let any = [
        "export const x = 1 &| 2;",
        "export const x = 1 |& 2;",
        "export const x = 1 &&| 2;",
        "export const x = 1 & | 2;",
        "export const x = a &&& b;",
        "if (a &| b) {}",
        "const a = 'a' with { b: 1 };",
        "{ accessor x = 1 }",
    ];
    let typescript = [
        "f(a, const b);",
        "const a = [b, in c];",
        "f(a, out b);",
        "const a = b < const c;",
        "function f<in\nT>() {}",
        "export { a } from './a' with { type 'json' };",
        "let a: import('x' junk).T[];",
        "let a: import('x', { with }}).T[];",
        "const a = f<typeof import('x')a>();",
        "import b = import('x').c;",
        "namespace import('x').y {}",
        "let a: Foo<keyof.length>;",
        "let a: Foo<infer, B>;",
        // Next to a construct that is repaired.
        "export type * from './x';\nconst y = 1 &| 2;",
        "let a: import('x').T[] = 1 &| 2;",
    ];
    let jsx = [
        "const p = <p>a & b {1 &| 2}</p>;",
        "const p = <p>a & b</p>;\nconst q = 1 &| 2;",
    ];
    let cases = any
        .iter()
        .flat_map(|s| [("a.ts", s), ("a.tsx", s), ("a.js", s)])
        .chain(typescript.iter().map(|s| ("a.ts", s)))
        .chain(jsx.iter().flat_map(|s| [("a.tsx", s), ("a.jsx", s)]));
    for (path, source) in cases {
        assert!(parse(path, source).is_none(), "{path} accepted: {source}");
    }
}

/// Operators, types and attribute strings around repaired JSX text still parse.
#[test]
fn valid_code_next_to_a_repair_keeps_its_meaning() {
    let source = "const Page = () => (\n  <a title=\"a&b\" href={x & y}>\n    \
                  Look &| feel && go {a && b & c} R&D\n  </a>\n);\n\
                  const mask = (1 & 2) | (a && b ? 3 : 4);\n";
    for path in ["src/a.tsx", "src/a.jsx"] {
        let parsed = parse(path, source).unwrap_or_else(|| panic!("rejected: {path}"));
        assert!(parsed.symbols.iter().any(|s| s.name == "mask"), "{path}");
    }
}

/// Names, signatures and strings come from the source, not from the mask.
#[test]
fn a_masked_file_keeps_its_own_text() {
    let parsed = parse(
        "src/a.ts",
        "interface Words {\n  note: string\n  abstract: string\n}\n\
         function f<const T>(a: import('./net').Socket[]): T {}\n\
         const s = \"import('./no').T[]\";\n",
    )
    .expect("parses");
    let field = parsed
        .symbols
        .iter()
        .find(|s| s.name == "abstract")
        .expect("the member keeps its name");
    assert_eq!(field.location.line, 3);
    let f = parsed.symbols.iter().find(|s| s.name == "f").unwrap();
    let detail = parsed
        .symbol_details
        .iter()
        .find(|d| d.symbol == f.id)
        .unwrap();
    assert_eq!(detail.generics.as_deref(), Some("<const T>"));
    assert_eq!(
        detail.parameters[0].type_text.as_ref().unwrap().text,
        "import('./net').Socket[]"
    );
    let imports: Vec<&str> = parsed
        .relations
        .iter()
        .filter(|r| r.kind == RelationKind::Imports)
        .map(|r| r.to_name.as_str())
        .collect();
    assert_eq!(imports, ["net"], "the string is no import");
    assert!(parsed
        .relations
        .iter()
        .any(|r| r.kind == RelationKind::References && r.to_name == "Socket"));
}

#[test]
fn the_duplicate_tokenizer_reads_the_same_files() {
    let source = "export type * from './x';\nfunction f(a: import('x').T[]) { return a; }\n";
    let tokens = JsTsTokenSource.tokenize("src/a.ts", source).unwrap();
    assert!(tokens.error_lines.is_empty(), "{:?}", tokens.error_lines);
}
