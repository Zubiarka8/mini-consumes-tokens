//! A program's top-level statements (C# 9) declare its variables: `var x =
//! …;` and `int y = …;` are `variable`s and `const int Z = …;` a
//! `constant`, one per declarator, with no parent, like a module-level
//! variable in Python or Kotlin. A local of a method, local function or
//! lambda is not a symbol, and a top-level initializer's calls stay the
//! program's.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{RelationKind, SymbolKind};
use mct_lang_csharp::CSharpParser;

const SOURCE: &str = r#"using System;

var port = ReadPort();
int retries = 3, delay = 10;
const string Name = "app";
Func<int> twice = () => port * 2;
Console.WriteLine(port);

static int ReadPort()
{
    int local = 8080;
    return local;
}

class Worker
{
    void Run() { var inner = 1; }
}
"#;

fn parse() -> mct_core::ParsedFile {
    mct_corpus::parse_source(&CSharpParser, "src/Program.cs", "C#", SOURCE)
}

#[test]
fn top_level_locals_are_variables_and_constants() {
    let rows: Vec<_> = parse()
        .symbols
        .into_iter()
        .filter(|s| matches!(s.kind, SymbolKind::Variable | SymbolKind::Constant))
        .map(|s| (s.name, s.kind, s.parent))
        .collect();
    assert_eq!(
        rows,
        [
            ("port".to_string(), SymbolKind::Variable, None),
            ("retries".to_string(), SymbolKind::Variable, None),
            ("delay".to_string(), SymbolKind::Variable, None),
            ("Name".to_string(), SymbolKind::Constant, None),
            // A member's or local function's local is its, not the program's.
            (
                "local".to_string(),
                SymbolKind::Variable,
                Some("ReadPort".to_string())
            ),
            (
                "inner".to_string(),
                SymbolKind::Variable,
                Some("Run".to_string())
            ),
        ]
    );
}

#[test]
fn a_bound_lambda_stays_a_function_and_initializer_calls_stay_the_programs() {
    let parsed = parse();
    let twice = parsed.symbols.iter().find(|s| s.name == "twice").unwrap();
    assert_eq!(twice.kind, SymbolKind::Function);
    let module = parsed
        .symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Module)
        .unwrap();
    assert!(
        parsed
            .relations
            .iter()
            .any(|r| r.kind == RelationKind::Calls
                && r.to_name == "ReadPort"
                && r.from == module.id),
        "{:?}",
        parsed.relations
    );
}
