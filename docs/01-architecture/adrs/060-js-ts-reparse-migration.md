# ADR-060: Migration 48 parses JavaScript and TypeScript files again

## Status
Proposed (2026-12-30). Needs an issue and the owner's sign-off before the PR.

## Context
- The JS/TS parser now states the whole path of a relative import, binds `require` as an import, marks URL imports external, and records functions assigned to members and the callbacks of `test()` and `it()`.
- A plain `reindex` skips a file whose content hash is unchanged. Without a migration, an existing index keeps the old relations next to the new ones of edited files, until someone runs `reindex --force`.
- Migrations 43, 44, 46 and 47 solved the same problem for C, Dart, HTML and Java.

## Decision
- Migration 48 changes data only: it clears `files.content_hash` of `javascript_typescript` files (`.js`, `.ts`, `.jsx`, `.tsx`, `.vue`, `.astro` and their variants). No table, column, index or view changes, and no row is deleted. Rejected files are not retried, since the parser accepts no new syntax.
- A relative import states its path in the existing `relations.module`, which the candidates view already looks for in a file's path. The view does not change.

## Alternatives
- No migration, and a changelog note to run `reindex --force`: indexes stay mixed without any warning, and `--force` parses every language.
- Anchor the module at the repository root in the view, so that `src/fmt` never matches `packages/a/src/fmt`. It needs a new view and changes what `module` means for the other languages. Left out: the case stays ambiguous, never wrong, and can follow in its own migration.
- Resolve the path to a file while indexing: exact, but stale when only the target is renamed (`lib.js` to `lib.ts`).

## Requirements
- `CONTRIBUTING.md`, "Changing the `LanguageParser` trait, the SQLite schema, or an already-published MCP tool signature": an issue that describes the change, and explicit sign-off, before the PR.
- The trait and the MCP tool signatures do not change.

## Consequences
- Every binary that shares an index must be updated together: an older one refuses version 48.
- The first reindex after the upgrade parses all JS/TS files once.
- New symbols: methods for functions assigned to members, and one function per test, with their parameters and locals. A caller that was a file is now the method or the test.
- A name that a required file only re-exports is unresolved. Before, it resolved when a single definition in the project had that name.
- Cost of a full `init` of a 447-file JavaScript library, median of 5 alternating runs on one laptop, and calls by resolution. "Before" is the commit before the change:

  | | Before | After |
  |---|---|---|
  | Time | 2.45 s | 2.07 s |
  | Peak memory | 57 MB | 58 MB |
  | Index size | 15.0 MB | 16.0 MB |
  | Symbols | 38,359 | 40,356 |
  | Resolved calls | 8,798 | 9,616 |
  | Calls to a destructured `require` name resolved to the required path | 2,552 | 3,266 |
  | The same, resolved to another file | 38 | 20 |

## Upgrade and rollback
- Upgrade: open the index with the new binary and run a plain `reindex`. Review decisions stay.
- There is no in-place downgrade. The steps are those of [ADR-059](059-java-reparse-migration.md#upgrade-and-rollback).

## Verification
- `mct-index/src/schema.rs` `js_ts_migration_reparses_only_js_ts_files`.
- `mct-lang-js-ts/tests/import_paths.rs`, `tests/member_functions.rs` and `tests/test_calls.rs`.
- An index written by the previous binary, opened and refreshed by the new one, had the same files, symbols, relations and candidates as a new index (`mct-cli compare-index`).
