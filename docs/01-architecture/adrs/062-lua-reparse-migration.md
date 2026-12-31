# ADR-062: Migration 50 parses Lua files again

## Status
Proposed (2026-12-31). `CONTRIBUTING.md` asks for an issue and explicit sign-off before the PR.

## Context
- The Lua parser now ties a call to the binding in scope, records functions used by name, and records calls it used to miss.
- A plain `reindex` skips a file whose content hash is unchanged, so an existing index would keep the old Lua rows next to the new ones of edited files. [ADR-061](061-kotlin-reparse-migration.md) solved the same problem for Kotlin.

## Decision
- Migration 50 changes data only: it clears `files.content_hash` of Lua files. No table, column, index or view changes, and no row is deleted.
- Rejected Lua files are not retried: the grammar is the same, so they would be rejected again.

## Alternatives
- No migration, and a changelog note to run `reindex --force`: indexes stay mixed without any warning, and `--force` parses every language.
- Hold the parser change until another migration ships: one version bump fewer, and wrong dead-code candidates until then.

## Consequences
- Every binary that shares an index must be updated together: an older one refuses version 50.
- The first reindex after the upgrade parses all Lua files once.
- Measured on three public projects, before and after, 5 or 6 alternating runs on one laptop also running other work (medians, wall time):

  | Project | `init` | One-file `reindex` | Index size | Dead-code candidates |
  |---|---|---|---|---|
  | 101 Lua files | 550 → 554 ms | 85 → 91 ms | +2% | 10 → 4 |
  | 162 Lua files | 496 → 492 ms | 89 → 90 ms | +3% | 1 → 0 |
  | 1,312 Lua files | 3,939 → 3,528 ms | 938 → 770 ms | +6% | 85 → 2 |

  On the two small projects the differences are within the spread of the runs. Peak memory of `init` grows by at most 5 MB. Five of the six candidates left have no use outside comments; the sixth is a table whose name is only read through another table.

## Upgrade and rollback
As for [ADR-059](059-java-reparse-migration.md#upgrade-and-rollback).

## Verification
- `mct-index/src/schema.rs` `lua_migration_reparses_only_lua_files`.
- `mct-lang-lua/tests/local_resolution.rs`.
- `luac -l` as an independent oracle on the same projects: of 17,009 bare calls tied to a binding of their file, none is a global access in the bytecode.
