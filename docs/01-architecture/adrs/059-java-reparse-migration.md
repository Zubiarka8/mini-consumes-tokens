# ADR-059: Migration 47 parses Java files again

## Status
Accepted (2026-12-30). Approved by the owner; the decision is recorded in issue [#814](https://github.com/Zubiarka8/mini-consumes-tokens/issues/814).

## Context
- The Java parser now reads files it used to reject (qualified record patterns, decimals with leading zeros, raw NULs), states the package of the types it names, and records types used only as a qualifier, in a pattern, a bound, a type argument or an annotation.
- A plain `reindex` skips a file whose content hash is unchanged, and since migration 41 also a rejected file whose content is unchanged. Without a migration, an existing index keeps the old Java relations next to the new ones of edited files, until someone runs `reindex --force`.
- Migrations 43, 44 and 46 solved the same problem for C, Dart and HTML.

## Decision
- Migration 47 changes data only: it clears `files.content_hash` of Java files and `index_issues.content_hash` of `.java` syntax errors. No table, column, index or view changes, and no row is deleted.
- The next plain `reindex` parses those files again. Files of other languages are not read again.
- A relation states its package in the existing `relations.target_module`. A path is read by its usual case (`a.b.Outer.Inner` is in `a.b`). A file for which that reading is not its package (`package com.Acme`, a nested class of a lower-case class) gives its package symbol the other name in the existing `symbol_aliases`.
- The candidate refresh of [ADR-056](056-stored-relation-candidates.md) reads a pinned relation's candidates by name and module. Before, every relation tested all homonyms, so many packages with the same type names cost the square of their number. The stored result does not change.

## Alternatives
- No migration, and a changelog note to run `reindex --force`: no version bump and no rollback step, but indexes stay mixed without any warning, and `--force` parses every language.
- Hold the parser change until another migration ships: one version bump fewer, and valid Java files stay out of the index until then.

## Requirements
- `CONTRIBUTING.md`, "Changing the `LanguageParser` trait, the SQLite schema, or an already-published MCP tool signature": an issue that describes the change, and explicit sign-off, before the PR. Issue [#814](https://github.com/Zubiarka8/mini-consumes-tokens/issues/814) is that record.
- `crates/mct-index/tests/assets.rs`: the expected schema version is bumped "only with a new ADR or an approved issue".
- The trait and the MCP tool signatures do not change.

## Consequences
- Every binary that shares an index must be updated together: an older one refuses version 47.
- The first reindex after the upgrade parses all Java files once.
- Cost of a full `init`, median of 3 alternating runs on one laptop. "Before" is the commit before the Java change:

  | Project | Before | After | Index before | Index after |
  |---|---|---|---|---|
  | 240 files, 40 packages with the same types | 2.01 s | 2.04 s | 21 MB | 23 MB |
  | 600 files, 100 packages | 7.26 s | 6.02 s | 50 MB | 55 MB |
  | 900 files, 150 packages | 13.02 s | 10.21 s | 75 MB | 92 MB |
  | 2,357 JDK files | 13.15 s | 13.72 s | 126 MB | 126 MB |

## Upgrade and rollback
- Upgrade: open the index with the new binary and run a plain `reindex`. Review decisions stay.
- There is no in-place downgrade. To go back, stop every MCP server and dashboard that uses the index, then run, with the old binary:

  ```sh
  mct-cli --root <project> clean --yes --all
  mct-cli --root <project> init
  ```

  - Kept: review decisions (`review-decisions.toon`) and finding numbers. Do not add `--include-reviews`, and do not delete `.mct-index/` by hand: both lose them.
  - Rebuilt by `init`: the index and the Obsidian vault.
  - Lost: the dashboard settings, its remembered port and the local error log.
- A decision applies while its finding exists. A finding only one version reports (a type the old parser calls unused) is hidden or shown again with that version, and a decision about it waits in the file.

## Verification
- `mct-index/src/schema.rs` `java_migration_reparses_java_files_and_retries_rejected_ones`.
- `mct-index/src/candidates.rs` `pinned_relations_do_not_test_the_homonyms_of_other_modules` counts SQLite operations, not time. `mct-index/tests/relation_candidates_table.rs` compares the stored table with the view over random projects with pinned modules, aliases and locals.
- `mct-lang-java/tests/type_uses.rs` and `tests/rejected_syntax.rs`.
- Upgrade and rollback run by hand on a small project with one saved decision: `review-decisions.toon` was byte-identical after both, and the decided finding stayed hidden.
- This repository indexed with the refresh before and after: files, symbols, relations and their candidates are identical in every language.
