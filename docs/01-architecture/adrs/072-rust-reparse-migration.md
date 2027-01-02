# ADR-072: Migration 60 parses Rust files again

## Status
Proposed (2027-01-02). The owner has not approved the migration or its cost.

## Context
- The Rust parser now records uses of constants and statics, imported functions and unit types used as values, and the traits and types in generic bounds and `where` clauses. An alias (`use m::Ledger as Book`) names the original item, `use m::*` and `use m::{self}` import the module, and an item declared in a function has that function as its parent.
- It also reads four constructs `tree-sitter-rust` 0.24.2 rejects the whole file for, by masking them as [`mct-lang-js-ts`](067-js-ts-reparse-migration-2.md) does: `safe` items of an `extern` block, a destructuring assignment with a rest (`S { q, .. } = w`), a turbofish in a struct pattern and an attribute on a field of a struct pattern.
- A plain `reindex` skips files whose content is unchanged, rejected ones included, so an existing index would mix old and new rows until each file changes.

## Decision
- Migration 60 changes data only: it clears `files.content_hash` of Rust files, and `index_issues.content_hash` of `.rs` files with a syntax error, so that they are tried again. No table, column, index or view changes, and no row is deleted.
- A constant's name is recorded when it is written in capitals, or when the file declares it. In a macro's flat tokens only a constant the file declares or imports counts, because any other word there can be something else.

## Alternatives
- No migration, and a changelog note to run `init --force`: indexes stay mixed without any warning, and `--force` parses every language.
- Record only constants the same file declares: smaller, but a constant read from other files would still look unused.

## Consequences
- Every binary that shares an index must be updated together: an older one refuses version 60.
- Release builds of both versions on this repository's `crates/` (1,617 files, 1,014 of them Rust), on one laptop that was running other work:

  | Measure | Before | After |
  |---|--:|--:|
  | `init`, median of 3 | 8.22 s | 8.33 s |
  | `init` instructions, median of 3 | 160.2 G | 161.3 G |
  | Index size after `init` | 47.8 MB | 48.4 MB |
  | One-file `reindex` instructions, three files | 9.5, 12.6, 12.4 G | 9.3, 12.6, 12.7 G |

  The first `reindex` after the upgrade took 13.0 s and 174 G instructions.

## Upgrade and rollback
As in [ADR-063](063-markdown-reparse-migration.md#upgrade-and-rollback). `status` is enough to migrate the index, and the migration makes no backup.

## Verification
- `mct-index/src/schema.rs` `rust_migration_reparses_rust_files_and_retries_rejected_ones`.
- `mct-cli/tests/rust_upgrade.rs`: an index of schema 59 with a rejected file and a saved decision is upgraded, gets a second decision and is rolled back to the copy; both decisions still apply.
- `mct-lang-rust/tests/value_and_bound_uses.rs` and `tests/repair.rs` for the parser.
- Release builds of both versions: the upgraded index equaled a new one (`compare-index`: no symbol or relation differs), and the old binary refused it.
- Both parsers on a private set of Rust files, by text match, which is approximate. Figures are rounded, and each rate is over more than a thousand items:

  | | Before | After |
  |---|--:|--:|
  | Module-level constants and statics named again in their file that have a relation | about 5% | about 98% |
  | Traits used as a bound in their file that have a reference | about 12% | about 99% |

  The items counted for the first row differ between the versions, because constants declared in a function now have a parent, and because more files are read. About 5% more relations are recorded. A few percent fewer files are rejected, and none is newly rejected.

  Most of the files come from one project and the results were not split by project, so they are not an estimate for Rust code in general.
- Not tested: a compiler as the oracle for the new relations, an upgrade while another process writes or that is interrupted, an index older than version 59, and Linux or Windows.

## Known limits
- A constant that a glob brings in has no evidence of its module, so a unique constant of the same name elsewhere is its target.
- `let ZERO = x;` names a constant when the file declares one that reaches it, directly or through a `use` whose path leads to it through the file's inline modules, and binds a local otherwise. When the `use` leads elsewhere or starts at `crate::`, or a glob could bring the name in, it is recorded as neither.
- `thread_local!` statics, `extern crate`, and constants in format strings (`"{MAX}"`) are not recorded.
- The receiver of `let x = T::new()`, `&dyn Tr` and `impl Tr` is still unproven.
- Some files are still rejected as a whole. The causes were not classified, so how many of them are valid Rust is unknown. The duplicate-code tokenizer does not mask, so it still skips the files read this way.
