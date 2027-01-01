# ADR-065: Migration 53 parses PHP files again

## Status
Accepted (2026-12-31). The owner directed to take the recommended option in MCT decisions and to continue with PHP, without a separate approval of this migration or its cost; the direction is recorded in issue [#826](https://github.com/Zubiarka8/mini-consumes-tokens/issues/826).

## Context
- The PHP parser now qualifies calls on typed properties and typed closure parameters, and records the uses of constants, class constants, enum cases and static properties.
- A plain `reindex` skips files whose content is unchanged, so an existing index would mix old and new rows. [ADR-061](061-kotlin-reparse-migration.md) solved the same problem for Kotlin.

## Decision
- Migration 53 changes data only: it clears `files.content_hash` of PHP files, Blade templates included, since they are indexed as PHP. No table, column, index or view changes, and no row is deleted.
- Syntax errors keep their hash, unlike in migrations 51 and 52: this parser change accepts no file that was rejected before.

## Alternatives
- No migration, and a changelog note to run `reindex --force`: indexes stay mixed without any warning, and `--force` parses every language.
- Hold the parser change until another migration ships: one version bump fewer, and PHP calls stay ambiguous until then.

## Consequences
- Every binary that shares an index must be updated together: an older one refuses version 53.
- The first reindex after the upgrade parses all PHP files once: 1 to 9 s on projects of 125 to 627 PHP files, 16 to 31 s on one of 1,845, and 20 to 40 s on one of 2,075 PHP files and 854,000 symbols, most of them in bundled JavaScript. These are single runs with other tests running.
- Release builds of the previous version and this one, alternating runs on one laptop also running other work, so instructions are the reliable figure. Medians of 3 runs for `init` and of 5 for the `reindex` of a median PHP file, except where noted:

  | Set | PHP files | `init` instructions | One-file PHP `reindex` instructions | Index size |
  |---|---|---|---|---|
  | 1 | 230 | +4% | -23% | +4% |
  | 2 | 627 | +3% | 0% | +3% |
  | 3 | 342 | +5% | -6% | +4% |
  | 4 | 125 | +2% | -9% | +2% |
  | 5, with a TypeScript front end | 1,845 | -89% (25.9 → 3.1 s) | -7% | +1% |
  | 6, with bundled JavaScript | 2,075 | one run: 827 → 150-190 s of CPU | -39% (15.3 → 9.4 G) | +1% |

- The gains on sets 5 and 6 come from the candidate refresh ([ADR-056](056-stored-relation-candidates.md)), which ships with this change and applies to every language, not from the PHP parser. It stores the same candidates.
- Every PHP file without a namespace declares the same module, so a one-file `reindex` used to compute again every relation pinned to it: 27,000 on set 6. It now reaches those that name something the file declares, in every language. The large PHP files measured there take 27% fewer instructions.
- On set 6 an edit of a small JavaScript file takes up to 10% more instructions, for the functions the refresh looks up once instead of once per relation. An edit of a large bundle takes 51% to 92% less (61 → 8 s for the largest measured).
- `find_dead_code` lists as many candidates as before on the six sets. Its time did not change with this version: on set 6 it takes 24 or 95 G instructions with either one, depending on the sample `ANALYZE` took.

## Upgrade and rollback
As in [ADR-063](063-markdown-reparse-migration.md#upgrade-and-rollback). Stopping every server and dashboard before restoring the copy matters: a process that keeps the replaced database open gets read errors until it is restarted.

## Verification
- `mct-index/src/schema.rs` `php_migration_reparses_only_php_files`.
- `mct-lang-php/tests/value_uses.rs`.
- `mct-index/src/candidates.rs` `colliding_scopes_keep_the_table_equal_to_the_view`, `a_file_of_a_shared_module_reaches_only_the_names_it_declares` and `changes_to_shared_modules_keep_the_table_equal_to_the_view`.
- Release builds on the six sets, from version 51 and from version 52: a plain `reindex` parses only PHP files again, and its symbols, relations and candidates equal those of a new index. The old binary refuses `status`, `reindex` and `init`, and leaves the index as it was.
- Decisions on 4 to 7 real findings per set, dead code and duplicates, some saved or changed after the backup: `review-decisions.toon` was byte-identical after the upgrade, after both ways back (the restored copy, and a rebuild with the old binary) and after a second upgrade, and every decision applied each time. On set 6 the rebuild ran only from version 51, since the old binary needs 17 minutes from 52. That rebuild and the whole run from 52 used the build before the last change to the refresh, which stores the same rows.
- Candidates of the previous version and this one, with the same parser rows, are equal for the 811,493 relations of set 6 and for every relation outside PHP files of the other sets and of this repository.
- An independent review repeated the upgrade and the restored copy with its own debug build of this version, from versions 51 and 52, on small projects with one decision each. It found no regression, compared dead-code reports but not the stored candidates, and did not measure a large project.
- Not tested: an upgrade while another process writes, a power loss, an interrupted upgrade, the rollback on Linux or Windows, and a decision about a finding that only one version reports.
