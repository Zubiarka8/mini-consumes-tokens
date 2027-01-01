# ADR-066: Migration 54 parses CSS files again

## Status
Proposed (2027-01-01). The owner has not approved the migration or its cost; issue [#828](https://github.com/Zubiarka8/mini-consumes-tokens/issues/828) asks for that decision.

## Context
- The CSS parser now reads valid files the grammar rejected, and records selectors inside `:is()` and similar functions and `@property` names.
- A plain `reindex` skips unchanged files and unchanged rejected files, so an existing index would keep missing them.

## Decision
- Migration 54 changes data only, as [ADR-063](063-markdown-reparse-migration.md) did for Markdown: it clears `files.content_hash` of CSS files and the hash of `.css` syntax errors. No table, column, index or view changes.

## Alternatives
- No migration, and a changelog note to run `reindex --force`: stylesheets stay missing without any warning.
- Hold the parser change until another migration ships: one version bump fewer, and the files stay missing until then.

## Consequences
- Every binary that shares an index must be updated together: an older one refuses version 54.
- The first reindex after the upgrade parses all CSS files once.
- Indexes grow with the files that were missing. Release builds, alternating runs on one laptop, medians of 3, in CPU instructions:

  | Set | `init` | One-file `reindex` | Symbols | Index size |
  |---|---|---|---|---|
  | 1,619 stylesheets, 110 more indexed | 193 → 300 G | 6.4 → 8.5 G | 258,227 → 420,296 | 58 → 94 MB |
  | Only the 1,498 the old parser accepted | 169 → 180 G | 6.1 → 6.1 G | 258,227 → 263,559 | 58 → 59 MB |
  | This repository | 187 → 187 G | 16.1 → 16.0 G | 124,496 → 124,558 | 62 → 62 MB |

- About 80% of the extra `init` cost of the first set is the content itself: the old version needs 280 G for the same files once rewritten into CSS it can read. Parsing is a small part; most of the time goes to storing symbols one at a time, in every language.
- A no-op `reindex`, `find_symbol` and `find_references` cost the same within 2%.

## Upgrade and rollback
As in [ADR-063](063-markdown-reparse-migration.md#upgrade-and-rollback).

## Verification
- `mct-index/src/schema.rs` `css_migration_reparses_css_files_and_retries_rejected_ones`.
- `mct-lang-css/tests/rejected_syntax.rs`.
- Release builds on both sets: a plain `reindex` from version 53 equals a new index (`compare-index`: no symbol or relation differs), and the old binary refuses version 54.
- An independent review saved one decision with version 53, upgraded, and restored only the database file: the decision applied after both steps.
- Not tested: a rebuild with the old binary, an upgrade from a version older than 53 or while another process writes, an interrupted upgrade, and the rollback on Linux or Windows.
