# ADR-067: Migration 55 parses JS/TS files again

## Status
Proposed (2027-01-01). The owner has not approved the migration or its cost.

## Context
- The JS/TS parser now reads valid files the grammars rejected, and records ambient declarations and namespace variables.
- A plain `reindex` skips unchanged files and unchanged rejected files, so an existing index would keep missing them.

## Decision
- Migration 55 changes data only, as [ADR-066](066-css-reparse-migration.md) did for CSS: it clears `files.content_hash` of JS/TS files and the hash of the syntax errors of their extensions. No table, column, index or view changes.

## Alternatives
- No migration, and a changelog note to run `reindex --force`: the files stay missing without any warning.
- Hold the parser change until another migration ships: one version bump fewer, and the files stay missing until then.

## Consequences
- Every binary that shares an index must be updated together: an older one refuses version 55.
- The first reindex after the upgrade parses all JS/TS files once.
- A file is parsed again only when its first parse fails: once with its unreadable spots masked, and once more when a mask falls where its construct is not legal and is undone.
- Release builds, alternating runs on one laptop, medians of 3, in CPU instructions, on a mid-size set of projects:

  | Operation | Before | After |
  |---|---|---|
  | `init` | 56.4 G | 56.6 G |
  | No-op `reindex` | 0.91 G | 0.91 G |
  | One-file `reindex` | 5.14 G | 5.14 G |
  | `find_symbol` | 3.67 G | 3.67 G |
  | `find_references` | 0.63 G | 0.63 G |
  | Index size | 22.5 MB | 22.5 MB |

- On a large project no symbol is lost and about 1% more are found. About 0.3% of the relations kept go from unresolved to resolved and 0.05% from resolved to ambiguous, mostly names that a `.d.ts` file and a source file both declare.

## Upgrade and rollback
As in [ADR-063](063-markdown-reparse-migration.md#upgrade-and-rollback).

## Verification
- `mct-index/src/schema.rs` `js_ts_migration_reparses_js_ts_files_and_retries_rejected_ones`.
- `mct-lang-js-ts/tests/rejected_syntax.rs` and `mct-lang-js-ts/tests/ambient.rs`.
- Release builds: a plain `reindex` from version 54 equals a new index (`compare-index`: no symbol or relation differs), and the old binary refuses version 55.
- Not tested: an upgrade from a version older than 54 or while another process writes, an interrupted upgrade, the rollback, and Linux or Windows.
