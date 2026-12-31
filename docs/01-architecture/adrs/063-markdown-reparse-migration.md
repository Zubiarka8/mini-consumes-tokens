# ADR-063: Migration 51 parses Markdown files again

## Status
Proposed (2026-12-31). It needs an issue and the owner's sign-off before the PR (`CONTRIBUTING.md`, schema changes).

## Context
- The Markdown parser now records standard links to notes and headings, and reads files it used to reject.
- A plain `reindex` skips files and rejected files whose content is unchanged, so an existing index would mix old and new rows. [ADR-061](061-kotlin-reparse-migration.md) solved the same problem for Kotlin.

## Decision
- Migration 51 changes data only: it clears `files.content_hash` of Markdown files and `index_issues.content_hash` of `.md` syntax errors. No table, column, index or view changes, and no row is deleted.

## Alternatives
- No migration, and a changelog note to run `reindex --force`: indexes stay mixed without any warning, and `--force` parses every language.
- Hold the parser change until another migration ships: one version bump fewer, and valid files stay out of the index until then.

## Consequences
- Every binary that shares an index must be updated together: an older one refuses version 51.
- The first reindex after the upgrade parses all Markdown files once.
- Measured before the Markdown change and after it with the candidate lookup of [ADR-056](056-stored-relation-candidates.md) by file, alternating runs on one laptop also running other work. Instructions are the reliable figure; wall time varies by 10% to 40% between equal runs:

  | Set | Runs | `init` instructions | `init` median | One-file `reindex` median | Index size |
  |---|---|---|---|---|---|
  | 389 notes, this repository | 8 | 16.9 → 17.1 G | 753 → 758 ms | 100 → 112 ms | +4% |
  | 603 notes, package READMEs and changelogs | 8 | 21.2 → 21.4 G | 966 → 1,008 ms | 127 → 139 ms | +0.6% |
  | 2,000 generated `README.md`, each linking the next | 3 | 13.5 → 13.7 G | 1,127 → 1,087 ms | 321 → 337 ms | +30% |

  Query times did not change, and peak memory grew by at most 2 MB on these sets. The size growth is the new relations.
- Without the lookup by file, the last set took 3,893 ms to `init` and 3,017 ms for a one-file `reindex`: every link to a `README` tested every `README`.

## Upgrade and rollback
As for [ADR-059](059-java-reparse-migration.md#upgrade-and-rollback).

## Verification
- `mct-index/src/schema.rs` `markdown_migration_reparses_markdown_files_and_retries_rejected_ones`.
- `mct-lang-md/tests/parse.rs` and `note_graph.rs`.
