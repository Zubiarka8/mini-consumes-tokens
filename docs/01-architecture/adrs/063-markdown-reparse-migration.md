# ADR-063: Migration 51 parses Markdown files again

## Status
Accepted (2026-12-31). The owner directed to choose the recommended approach and continue the language PR workflow; the decision is recorded in issue [#822](https://github.com/Zubiarka8/mini-consumes-tokens/issues/822).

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
  | 392 Markdown files, this repository | 8 | 16.9 → 17.1 G | 761 → 744 ms | 105 → 111 ms | +4% |
  | 635 package READMEs and changelogs | 8 | 22.6 → 22.7 G | 1,085 → 1,113 ms | 140 → 164 ms | +0.4% |
  | 2,000 generated `README.md`, each linking the next | 4 | 13.4 → 13.7 G | 1,293 → 1,327 ms | 423 → 465 ms | +30% |

  A one-file `reindex` is 6% to 17% slower. Query times did not change, and peak memory grew by at most 2 MB on these sets. The size growth is the new relations.
- Without the lookup by file, the last set took 3,893 ms to `init` and 3,017 ms for a one-file `reindex`: every link to a `README` tested every `README`.

## Upgrade and rollback
- Upgrade: stop every MCP server and dashboard that uses the index, optionally copy `.mct-index/index.sqlite3`, update every binary, and run a plain `reindex`. The migration makes no backup.
- There is no in-place downgrade. Review decisions are in `review-decisions.toon` and `finding-numbers.tsv`, beside the database and not in it, so both ways back keep the ones made after the backup. Stop every server and dashboard first.
  - With the copy: delete `index.sqlite3-wal` and `index.sqlite3-shm` if they exist, put the copy back as `.mct-index/index.sqlite3`, and run a plain `reindex` with the old binary. Restore only that file: a copy of the whole folder brings the old decision files back and loses every later decision.
  - Without it: rebuild with the old binary, as in [ADR-059](059-java-reparse-migration.md#upgrade-and-rollback), which lists what that loses.

## Verification
- `mct-index/src/schema.rs` `markdown_migration_reparses_markdown_files_and_retries_rejected_ones`.
- `mct-lang-md/tests/parse.rs` and `note_graph.rs`.
- Release builds of both versions on 155 files: only Markdown is parsed again and the index equals a new one; the old binary refuses version 51; after a decision added and one changed since the backup, both ways back keep them and equal a new index of the old version; restoring the whole folder loses them; an upgrade killed at 16 points is completed by the next `reindex` and equals a new index each time.
- An independent review repeated the upgrade, the refusal and a rollback with its own debug builds.
- Not tested: an upgrade while another process writes, a power loss, the rollback on Linux or Windows, an index of an older release than version 50, and a decision about a finding that only one version reports.
