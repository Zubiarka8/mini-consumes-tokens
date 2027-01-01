# ADR-066: Migration 54 parses CSS files again

## Status
Proposed (2027-01-01). It needs the owner's approval before merge.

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
- Indexes grow with the files that were missing. One `init` per build on one laptop, in release builds: on 1,619 CSS files (110 more indexed, 63% more symbols) 192 → 298 G instructions and 57 → 98 MB; on this repository 187 G with both and the same size.
- A no-op `reindex` and `find_symbol` cost the same within 3% on both sets. Editing one file of the CSS set takes 6.1 → 8.2 G instructions, as the index is larger.

## Upgrade and rollback
As in [ADR-063](063-markdown-reparse-migration.md#upgrade-and-rollback).

## Verification
- `mct-index/src/schema.rs` `css_migration_reparses_css_files_and_retries_rejected_ones`.
- `mct-lang-css/tests/rejected_syntax.rs`.
- Release builds on both sets: a plain `reindex` from version 53 equals a new index (`compare-index`: no symbol or relation differs), and the old binary refuses version 54.
- Not tested: a rollback, an upgrade while another process writes, Linux and Windows.
