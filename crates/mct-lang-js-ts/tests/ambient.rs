//! Declarations with no body here: `declare function`, `declare const`, the
//! methods of a `declare class`, and what a `namespace`, `declare module` or
//! `declare global` block declares. An overload signature that its
//! implementation follows adds nothing.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use mct_core::{ParsedFile, RelationKind, SymbolKind};
use mct_lang_js_ts::JsTsParser;

fn parse(source: &str) -> ParsedFile {
    mct_corpus::parse_source(&JsTsParser, "src/a.ts", "TypeScript", source)
}

/// `kind parent.name` of every symbol but the file's own module, in order.
fn symbols(source: &str) -> Vec<String> {
    parse(source)
        .symbols
        .iter()
        .skip(1)
        .map(|s| match &s.parent {
            Some(parent) => format!("{:?} {parent}.{}", s.kind, s.name),
            None => format!("{:?} {}", s.kind, s.name),
        })
        .collect()
}

#[test]
fn ambient_declarations_are_symbols() {
    assert_eq!(
        symbols(
            "declare function gtag(id: string): void;\n\
             declare const VERSION: string;\n\
             export declare let mode: string;\n\
             declare class Ext {\n  constructor(a: Dep);\n  run(a: string): number;\n  \
             run(a: number): number;\n  get size(): number;\n}\n\
             declare module 'm' {\n  export function load(): void;\n  export const KEY: string;\n}\n\
             declare global {\n  var flag: boolean;\n}\n"
        ),
        [
            "Function gtag",
            "Constant VERSION",
            "Variable mode",
            "Class Ext",
            "Method Ext.constructor",
            "Method Ext.run",
            "Field Ext.size",
            "Function load",
            "Constant KEY",
            "Variable flag",
        ]
    );
}

#[test]
fn namespace_variables_are_fields_of_the_namespace() {
    assert_eq!(
        symbols(
            "namespace Geo {\n  export const ORIGIN = 0;\n  let last = 1;\n  \
             export function dist() { const local = 1; }\n}\n"
        ),
        [
            "Module Geo",
            "Field Geo.ORIGIN",
            "Field Geo.last",
            "Function dist",
            "Variable dist.local",
        ]
    );
}

#[test]
fn an_implemented_overload_is_one_symbol() {
    assert_eq!(
        symbols(
            "export function over(a: string): void;\n\
             // the numeric one\n\
             export function over(a: number): void;\n\
             export function over(a: any) {}\n\
             class A {\n  save(x: string): void;\n  save(x: number): void;\n  save(x: any) {}\n}\n"
        ),
        [
            "Function over",
            "Variable over.a",
            "Class A",
            "Method A.save",
            "Variable save.x",
        ]
    );
    let parsed = parse("function over(a: string): void;\nfunction over(a: any) {}\n");
    assert_eq!(parsed.symbols[1].location.line, 2, "the implementation");
}

/// The name of an overload signature declares the function, it does not use
/// it: an overloaded function nothing calls is still unused.
#[test]
fn an_overload_signature_is_no_use_of_its_function() {
    for source in [
        "function over(a: string): void;\nfunction over(a: any) {}\n",
        "declare function over(a: string): void;\ndeclare function over(a: number): void;\n",
    ] {
        let parsed = parse(source);
        assert!(
            parsed.relations.iter().all(|r| r.to_name != "over"),
            "{:?}",
            parsed.relations
        );
    }
}

#[test]
fn the_types_of_a_bodyless_method_are_its_own_references() {
    let parsed = parse("abstract class T { abstract go(d: Dep): Out; }\n");
    let go = parsed.symbols.iter().find(|s| s.name == "go").unwrap();
    let mut types: Vec<&str> = parsed
        .relations
        .iter()
        .filter(|r| r.from == go.id && r.kind == RelationKind::References)
        .map(|r| r.to_name.as_str())
        .collect();
    types.sort_unstable();
    assert_eq!(types, ["Dep", "Out"]);
}

#[test]
fn a_call_reaches_the_ambient_function_and_it_is_not_dead_code() {
    let root = std::env::temp_dir().join(format!("mct-ts-ambient-{}", std::process::id()));
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(
        root.join("src/globals.d.ts"),
        "declare function gtag(id: string): void;\ndeclare function unused(): void;\n",
    )
    .unwrap();
    std::fs::write(
        root.join("src/app.ts"),
        "export function start() { gtag('x'); }\nstart();\n",
    )
    .unwrap();
    let index = mct_corpus::open_fixture_indexed(&root, Arc::new(JsTsParser));
    let calls: Vec<String> = index
        .find_references("gtag")
        .unwrap()
        .into_iter()
        .filter(|h| h.kind == "calls")
        .map(|h| format!("{}:{} {:?}", h.relative_path, h.line, h.resolution))
        .collect();
    std::fs::remove_dir_all(root).unwrap();
    assert_eq!(calls, ["src/app.ts:1 Resolved"]);
    let parsed = parse("declare function unused(): void;\n");
    assert_eq!(parsed.symbols[1].kind, SymbolKind::Function);
    assert_eq!(parsed.entry_points.len(), 1);
    assert_eq!(parsed.entry_points[0].rule, "ambient-declaration");
}
