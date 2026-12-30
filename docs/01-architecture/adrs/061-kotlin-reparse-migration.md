# ADR-061: Migration 49 parses Kotlin files again

## Status
Accepted (2026-12-30). The owner directed to take the recommended approach; the decision is recorded in issue [#818](https://github.com/Zubiarka8/mini-consumes-tokens/issues/818).

## Context
- The Kotlin parser now reads files it used to reject, keeps the members of a class that delegates an interface, and records calls and names it used to miss.
- A plain `reindex` skips a file whose content hash is unchanged, and since migration 41 also a rejected file whose content is unchanged. Without a migration, an existing index keeps the old Kotlin rows next to the new ones of edited files, until someone runs `reindex --force`.
- Migrations 43, 44 and 46 to 48 solved the same problem for C, Dart, HTML, Java and JS/TS ([ADR-059](059-java-reparse-migration.md), [ADR-060](060-js-ts-reparse-migration.md)).

## Decision
- Migration 49 changes data only: it clears `files.content_hash` of Kotlin files and `index_issues.content_hash` of `.kt` and `.kts` syntax errors. No table, column, index or view changes, and no row is deleted.
- The next plain `reindex` parses those files again. Files of other languages are not read again.

## Alternatives
- No migration, and a changelog note to run `reindex --force`: no version bump and no rollback step, but indexes stay mixed without any warning, and `--force` parses every language.
- Hold the parser change until another migration ships: one version bump fewer, and valid Kotlin files stay out of the index until then.

## Requirements
- `CONTRIBUTING.md`, "Changing the `LanguageParser` trait, the SQLite schema, or an already-published MCP tool signature": an issue that describes the change, and explicit sign-off, before the PR.
- `crates/mct-index/tests/assets.rs`: the expected schema version is bumped "only with a new ADR or an approved issue".
- The trait and the MCP tool signatures do not change.

## Consequences
- Every binary that shares an index must be updated together: an older one refuses version 49.
- The first reindex after the upgrade parses all Kotlin files once.
- Cost of a full `init`, against the commit before the Kotlin change, on one laptop also running other work. CPU is user plus system time, median of 8 alternating runs; the last row is wall time, median of 8:

  | Project | Before | After | Relations before | Relations after |
  |---|---|---|---|---|
  | 618 files | 3.71 s CPU | 4.05 s CPU (+9%) | 86,998 | 108,609 |
  | 1,102 files | 3.46 s CPU | 3.55 s CPU (+3%) | 66,072 | 78,325 |
  | 300 copied fixtures | 0.97 s wall | 1.03 s wall (+6%) | | |

  The index file grows by 7% to 19%, with the relations.

## Upgrade and rollback
- Upgrade: open the index with the new binary and run a plain `reindex`. Review decisions stay.
- There is no in-place downgrade. The steps, and what they keep and lose, are those of [ADR-059](059-java-reparse-migration.md#upgrade-and-rollback).

## Verification
- `mct-index/src/schema.rs` `kotlin_migration_reparses_kotlin_files_and_retries_rejected_ones`.
- `mct-lang-kotlin/tests/type_uses.rs` and `tests/rejected_syntax.rs`.
- Upgrade and rollback run on a small project with two rejected files and one saved decision: the plain `reindex` parsed the four Kotlin files and not the Java one, a second one parsed none, the older binary refused the index, and `review-decisions.toon` was byte-identical after both, with the decided finding still hidden.
