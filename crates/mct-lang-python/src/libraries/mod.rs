//! Library-pattern regression tests for the shared Python parser.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::{Arc, LazyLock};

use mct_core::{ParsedFile, RelationKind, RelationTarget, SymbolKind};
use mct_corpus::Corpus;

mod boto3;
mod certifi;
mod charset_normalizer;
mod cryptography;
mod django;
mod flask;
mod idna;
mod packaging;
mod requests;
mod typing_extensions;
mod urllib3;

fn corpus() -> &'static Corpus {
    static CORPUS: LazyLock<Corpus> =
        LazyLock::new(|| Corpus::load(Arc::new(crate::PythonParser), env!("CARGO_MANIFEST_DIR")));
    &CORPUS
}

fn lines(path: &str, name: &str, kind: SymbolKind) -> (u32, Option<u32>) {
    let s = corpus().symbol(path, name, kind);
    (s.location.line, s.location.end_line)
}

fn parent(path: &str, name: &str, kind: SymbolKind) -> Option<&'static str> {
    corpus().symbol(path, name, kind).parent.as_deref()
}

/// Parses an inline application file at `path`.
fn parse(path: &str, source: &str) -> ParsedFile {
    mct_corpus::parse_source(&crate::PythonParser, path, "Python", source)
}

/// The relation `from -kind-> to`, with its index, where `from` is the
/// owning symbol's name. Panics when the file has no such relation.
fn relation(parsed: &ParsedFile, from: &str, kind: RelationKind, to: &str) -> usize {
    parsed
        .relations
        .iter()
        .position(|r| {
            r.kind == kind
                && r.to_name == to
                && parsed
                    .symbols
                    .iter()
                    .any(|s| s.id == r.from && s.name == from)
        })
        .unwrap_or_else(|| panic!("no {kind:?} relation {from} -> {to}"))
}

/// The evidence the parser attached to `from -kind-> to`, if any.
fn evidence(
    parsed: &ParsedFile,
    from: &str,
    kind: RelationKind,
    to: &str,
) -> Option<RelationTarget> {
    let index = relation(parsed, from, kind, to);
    parsed
        .relation_targets
        .iter()
        .find(|t| t.relation == index)
        .cloned()
}

/// Whether some symbol owns a relation of `kind` to `to`.
fn has_relation(parsed: &ParsedFile, kind: RelationKind, to: &str) -> bool {
    parsed
        .relations
        .iter()
        .any(|r| r.kind == kind && r.to_name == to)
}

/// The module evidence on `from -kind-> to`.
fn module(parsed: &ParsedFile, from: &str, kind: RelationKind, to: &str) -> Option<String> {
    evidence(parsed, from, kind, to).and_then(|t| t.module)
}

/// How many `kind` relations to `to` carry module evidence `expected`.
fn count_with_module(parsed: &ParsedFile, kind: RelationKind, to: &str, expected: &str) -> usize {
    parsed
        .relations
        .iter()
        .enumerate()
        .filter(|(_, r)| r.kind == kind && r.to_name == to)
        .filter(|(i, _)| {
            parsed
                .relation_targets
                .iter()
                .any(|t| t.relation == *i && t.module.as_deref() == Some(expected))
        })
        .count()
}
