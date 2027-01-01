# ADR-067: Migration 55 parses JS/TS files again

## Status
Proposed (2027-01-01). The owner has not approved the migration or its cost; issue [#830](https://github.com/Zubiarka8/mini-consumes-tokens/issues/830) asks for that decision.

## Context
- The JS/TS parser now reads valid files the grammars rejected, and records ambient declarations and namespace variables.
- A plain `reindex` skips unchanged files and unchanged rejected files, so an existing index would keep missing them.

## Decision
- Migration 55 changes data only, as [ADR-066](066-css-reparse-migration.md) did for CSS: it clears `files.content_hash` of JS/TS files and the hash of the syntax errors of their extensions. No table, column, index or view changes.

## Alternatives
- No migration, and a changelog note to run `reindex --force`: the files stay missing without any warning.
- Hold the parser change until another migration ships: one version bump fewer, and the files stay missing until then.

## Consequences
- Every binary that shares an index must be updated together: an older one refuses version 55, and its message (`migration number that is too high`) does not say why.
- The step is one-way from the first open. Almost any command of the new version migrates the index, `status`, `files` and `call` included, so a backup made after it is a version 55 one.
- The first reindex after the upgrade parses all JS/TS files once.
- A file is parsed again only when its first parse fails: once with its unreadable spots masked, and once more when a mask falls where its construct is not legal and is undone.
- Cost, in billions of CPU instructions, on a mid-size set that is mostly JS/TS:

  | Operation | Pairs | Before | After |
  |---|---|---|---|
  | `init` | 15 | 56.4 | 56.7 (+0.5%) |
  | No-op `reindex` | 7 | 0.97 | 0.97 |
  | One-file `reindex` | 7 | 5.20 | 5.19 |
  | `find_symbol`, index up to date | 7 | 0.65 | 0.65 |
  | `find_references`, index up to date | 7 | 0.65 | 0.65 |
  | `list_symbols`, index up to date | 7 | 1.03 | 1.03 |
  | Whole set parsed again: `reindex --force` before, first `reindex` after the upgrade | 5 | 101.1 | 98.7 |

  On a large project `init` takes 1.1% more (3 pairs) and stores about 1% more symbols; its peak memory was 3% higher. On the mid-size set peak memory and index size do not change measurably.
- How it was measured: release builds of `97e53e4e` and of this change's code, from clean exports, with Rust 1.96.0 and the same `Cargo.lock`; a second build of each from another directory gave the same bytes. Medians of pairs run in alternating order on one Apple M4 laptop that was doing other work, so times are not given.
- On the large project no symbol is lost. About 0.3% of the relations kept go from unresolved to resolved and 0.05% from resolved to ambiguous, mostly names that a `.d.ts` file and a source file both declare.

## Upgrade and rollback
- Before running any command of the new version: stop every MCP server and dashboard that uses the index, and copy `.mct-index/index.sqlite3` to a place outside `.mct-index/`. The migration makes no backup.
- Then update every binary and run a plain `reindex`. An interrupted upgrade is finished by running it again with the new binary.
- The rollback is that of [ADR-063](063-markdown-reparse-migration.md#upgrade-and-rollback).

## Verification
- `mct-index/src/schema.rs` `js_ts_migration_reparses_js_ts_files_and_retries_rejected_ones`.
- `mct-lang-js-ts/tests/rejected_syntax.rs` and `mct-lang-js-ts/tests/ambient.rs`.
- By hand on macOS with release builds, on copies of local projects. `compare-index` finds no different file, symbol or relation between:
  - a new index, and one upgraded from version 54, from the released 0.4.0, after a kill 0.05 to 3 s into the upgrade, or while the old binary ran `reindex --force`;
  - the original version 54 index, and the one left by the rollback with a copy or by the rebuild with the old binary.
- The old binary refuses `status`, `reindex`, `reindex --force` and `init` on version 55 and leaves the database file unchanged.
- An independent review saved one decision with version 54, upgraded, and restored only the database file, with the WAL and SHM files moved away: its state and note applied after both steps. It used the author's binaries and one small project.
- Not tested: a kill during the migration statement itself, a power loss, a restore beside a WAL file that is not empty, an upgrade while an MCP server or dashboard runs, a decision about a finding only the new version reports, and Linux or Windows.
