//! Long, multi-file fixture corpus (issue #74): `kv`, a small key-value
//! store split into an arena allocator (`src/arena.c`), a hash table
//! (`src/table.c`), a record codec (`src/codec.c`), a write-ahead journal
//! (`src/journal.c`) and its command line front end (`src/main.c`), each
//! 300–600 lines and calling the others. The shared header `kv.h` is
//! included but not part of the corpus: `.h` files belong to the C++ parser.
//! The shared checks (size, line ranges, golden snapshot, index round trip,
//! malformed input) come from `mct-corpus`; the tests below pin the
//! constructs and cross-file relations C is expected to extract.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content (see crates/mct-lang-c/src/ for that policy).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{RelationKind, SymbolKind};
use mct_lang_c::CParser;

mct_corpus::standard_tests!(CParser);

fn parent<'a>(path: &str, name: &str, kind: SymbolKind) -> Option<&'a str> {
    corpus().symbol(path, name, kind).parent.as_deref()
}

#[test]
fn types_fields_and_enum_constants_are_extracted() {
    let c = corpus();
    c.symbol("table.c", "record", SymbolKind::Struct);
    c.symbol("table.c", "record_flags", SymbolKind::Enum);
    c.symbol("arena.c", "arena_block", SymbolKind::TypeAlias);
    c.symbol("table.c", "record_visitor", SymbolKind::TypeAlias);
    assert_eq!(
        parent("table.c", "expires_at", SymbolKind::Field),
        Some("record")
    );
    assert_eq!(
        parent("journal.c", "JOURNAL_READ_ONLY", SymbolKind::Constant),
        Some("journal_error")
    );
    // `typedef struct { ... } buffer;` names the anonymous struct.
    c.symbol("codec.c", "buffer", SymbolKind::Struct);
    assert_eq!(parent("codec.c", "cap", SymbolKind::Field), Some("buffer"));
}

#[test]
fn macros_globals_and_prototypes_are_extracted() {
    let c = corpus();
    c.symbol("arena.c", "ARENA_MIN_BLOCK", SymbolKind::Constant);
    c.symbol("arena.c", "ALIGN_UP", SymbolKind::Function);
    c.symbol("table.c", "stats", SymbolKind::Variable);
    c.symbol("journal.c", "logger", SymbolKind::Variable);
    c.symbol("main.c", "commands", SymbolKind::Variable);
    // A forward declaration is a function, not a variable: the prototype and
    // the definition are both recorded.
    let print_usage = c
        .files
        .iter()
        .filter(|f| f.path.ends_with("main.c"))
        .flat_map(|f| &f.parsed.symbols)
        .filter(|s| s.name == "print_usage" && s.kind == SymbolKind::Function)
        .count();
    assert_eq!(print_usage, 2);
}

#[test]
fn locals_and_parameters_are_not_symbols() {
    for f in &corpus().files {
        for local in ["found", "mask", "number", "written", "opts", "store"] {
            assert!(
                !f.parsed
                    .symbols
                    .iter()
                    .any(|s| s.name == local && s.kind == SymbolKind::Variable),
                "{local} in {} is a local",
                f.path
            );
        }
    }
}

#[test]
fn includes_and_cross_file_calls_are_extracted() {
    let c = corpus();
    for path in ["arena.c", "table.c", "codec.c", "journal.c", "main.c"] {
        assert!(
            c.files
                .iter()
                .filter(|f| f.path.ends_with(path))
                .flat_map(|f| &f.parsed.relations)
                .any(|r| r.kind == RelationKind::Imports && r.to_name == "kv.h"),
            "{path} includes kv.h"
        );
    }
    c.relation(
        "main.c",
        "store_open",
        RelationKind::Calls,
        "journal_replay",
    );
    c.relation("main.c", "store_open", RelationKind::Calls, "table_create");
    c.relation("main.c", "cmd_set", RelationKind::Calls, "key_is_valid");
    c.relation(
        "journal.c",
        "journal_append",
        RelationKind::Calls,
        "encode_op",
    );
    c.relation("journal.c", "apply_op", RelationKind::Calls, "table_put");
    c.relation("table.c", "table_put", RelationKind::Calls, "arena_strdup");
    c.relation("codec.c", "decode_op", RelationKind::Calls, "sv_parse_u64");
    // A call through a struct field records the field name.
    c.relation("main.c", "main", RelationKind::Calls, "run");
}

#[test]
fn index_answers_cross_file_queries() {
    let index = corpus().index();
    let hits = index.find_symbol("table_put").unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].relative_path, "src/table.c");
    assert_eq!(hits[0].language, "c");

    let callers = index.find_callers("encode_op").unwrap();
    for file in ["src/journal.c", "src/codec.c"] {
        assert!(callers.iter().any(|h| h.relative_path == file), "{file}");
    }

    let calls = index.find_calls("store_open").unwrap();
    for callee in [
        "arena_create",
        "table_create",
        "journal_open",
        "journal_replay",
    ] {
        assert!(
            calls.iter().any(|h| h.to_name == callee),
            "store_open should call {callee}"
        );
    }
}
