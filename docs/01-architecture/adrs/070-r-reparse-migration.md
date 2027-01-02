# ADR-070: Migration 58 parses R files again

## Status
Proposed (2027-01-02). The owner has not approved the migration or its cost; issue [#836](https://github.com/Zubiarka8/mini-consumes-tokens/issues/836) asks for that decision.

## Context
- The R parser now records calls in default values and assignment targets, functions used as values, S4, R6 and S7 declarations in the forms R accepts, and what a call's scope proves. It no longer records a variable for a data.table column (`:=`).
- A plain `reindex` skips files whose content is unchanged, so an existing index would mix old and new rows until each file changes. [ADR-069](069-python-reparse-migration.md) solved the same problem for Python.

## Decision
- Migration 58 changes data only: it clears `files.content_hash` of R files. No table, column, index or view changes, and no row is deleted.
- Syntax errors keep their hash: this parser change accepts no file that was rejected before.

## Alternatives
- No migration, and a changelog note to run `init --force`: indexes stay mixed without any warning, and `--force` parses every language.
- Add R to migration 57: an index already at 57 would never run it.

## Consequences
- Every binary that shares an index must be updated together: an older one refuses version 58.
- The first reindex after the upgrade parses all R files once. Release builds of both versions on one laptop, `init` in alternating order, on 1,412 R files (medians of 3):

  | Measure | Before | After |
  |---|--:|--:|
  | `init` instructions | 59.6 G | 62.4 G |
  | `init` time | 3.62 s | 3.86 s |
  | One-file `reindex` instructions | 3.47 G | 3.53 G |
  | One-file `reindex` time | 0.27 s | 0.27 s |
  | Index size | 26.9 MB | 28.4 MB |
  | First `reindex` after the upgrade | | 9.1 s |

  Replacing the rows of a file costs more than writing them into an empty index, so that reindex takes 2.3 times a new `init`.

## Upgrade and rollback
As in [ADR-063](063-markdown-reparse-migration.md#upgrade-and-rollback). `status` is enough to migrate the index, and the migration makes no backup.

## Verification
- `mct-index/src/schema.rs` `r_migration_reparses_only_r_files`.
- `mct-cli/tests/r_upgrade.rs`: an index of schema 57 with a saved decision is upgraded, gets a second decision and is rolled back to the copy; both decisions still apply.
- `mct-lang-r/tests/scope_and_objects.rs` for the parser.
- Release builds of both versions on 216 files in several languages, on macOS: a plain `reindex` parsed the 40 R files and no other, and the index equaled a new one (`compare-index`). The old binary refused `status`, `reindex` and `reindex --force`. Going back with the copy and without it both equaled a new index of the old version. Review decisions were not part of that run.
- R 4.6.2's own `parse()` as the oracle on the separate set of 1,412 R files measured under Consequences, without one that R rejects: the calls it finds and the parser does not went from 3,867 to 21 of 140,119, leaving out the callees that declare, import or construct something.
- Not tested: an upgrade while another process writes or that is interrupted, an index older than version 57, a decision about a finding only one version reports, decisions through a rollback by rebuild, and upgrades or rollbacks with real binaries on Linux or Windows.
