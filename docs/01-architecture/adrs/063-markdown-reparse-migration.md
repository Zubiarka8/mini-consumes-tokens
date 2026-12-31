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
- Measured on two sets of public documentation, before and after, 8 alternating runs on one laptop also running other work (medians, wall time):

  | Set | `init` | `init` instructions | One-file `reindex` | Index size |
  |---|---|---|---|---|
  | 388 files, this repository | 794 → 770 ms | 16.9 → 17.1 G | 107 → 119 ms | +4% |
  | 571 files, package READMEs and changelogs | 947 → 1,204 ms | 19.7 → 22.4 G | 127 → 149 ms | +0.4% |

  Query times do not change, and peak memory grows by at most 2 MB. Parsing costs the same; the difference is storing the candidates of the new relations.
- That cost grows with the square of the number of linked notes that share one name (`README`): 2,000 READMEs that each link to another take 4.2 s instead of 1.2 s to index. Wikilinks with a path already behaved this way. The candidate query is shared by every language, so it is not changed here.

## Upgrade and rollback
As for [ADR-059](059-java-reparse-migration.md#upgrade-and-rollback).

## Verification
- `mct-index/src/schema.rs` `markdown_migration_reparses_markdown_files_and_retries_rejected_ones`.
- `mct-lang-md/tests/parse.rs` and `note_graph.rs`.
