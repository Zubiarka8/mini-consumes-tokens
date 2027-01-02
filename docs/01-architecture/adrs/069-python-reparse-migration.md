# ADR-069: Migration 57 parses Python files again

## Status
Proposed (2027-01-02). The owner has not approved the migration or its cost; issue [#834](https://github.com/Zubiarka8/mini-consumes-tokens/issues/834) asks for that decision.

## Context
- The Python parser now resolves bare names by lexical scope, and records more uses, generic bases, parameters and variables.
- A plain `reindex` skips files whose content is unchanged, so an existing index would mix old and new rows: false calls such as `open(path)` to a method `open` would stay until each file changes. [ADR-065](065-php-reparse-migration.md) solved the same problem for PHP.

## Decision
- Migration 57 changes data only: it clears `files.content_hash` of Python files (`.py` and `.pyi`). No table, column, index or view changes, and no row is deleted.
- Syntax errors keep their hash, as in migration 53: this parser change accepts no file that was rejected before.

## Alternatives
- No migration, and a changelog note to run `init --force`: indexes stay mixed without any warning, and `--force` parses every language.
- Hold the parser change until another migration ships: one version bump fewer, and the false calls stay until then.

## Consequences
- Every binary that shares an index must be updated together: an older one refuses version 57, and its message (`migration number that is too high`) does not say why.
- The first reindex after the upgrade parses all Python files once. Release builds of the previous version and this one in alternating order on one laptop, medians:

  | Set | Runs | `init` instructions | `init` time | First `reindex` after the upgrade |
  |---|---|---|---|---|
  | Python standard library, 721 Python files | 5 | 80.0 → 79.5 G | 3.95 → 3.88 s | 9.8 s |
  | Mixed languages, 734 Python files of 5,245 | 3 | 444.5 → 446.2 G | 30.2 → 28.4 s | 3.5 s |

  Parsing a file again costs more than parsing it into an empty index, because its old rows are replaced. Where every file is Python, that reindex takes 2.5 times a new `init`.
- A one-file `reindex` costs the same with both versions, over 7 alternating runs on the first set: 3.94 and 3.93 G instructions for the first one in a new index, 3.73 and 3.73 G for the second. The first is slower with either version (0.42 s against 0.29 and 0.30 s).

## Upgrade and rollback
As in [ADR-063](063-markdown-reparse-migration.md#upgrade-and-rollback). `status` is enough to migrate the index, and the migration makes no backup.

## Verification
- `mct-index/src/schema.rs` `python_migration_reparses_only_python_files`.
- `mct-cli/tests/python_upgrade.rs`: an index of schema 56 with a saved decision is upgraded, gets a second decision and is rolled back to the copy; both decisions still apply.
- `mct-lang-python/tests/lexical_scope.rs` and `value_uses.rs` for the parser.
- Release builds of both versions on 188 files in four languages, on macOS: a plain `reindex` parsed the 88 Python files and no other, and the index equaled a new one. The old binary refused `status`, `reindex` and `reindex --force`. Going back with the copy and without it both equaled a new index of the old version, and both kept a decision saved before the upgrade and one saved after it. An independent review repeated this with the author's script.
- Not tested: an upgrade while another process writes or that is interrupted, an index older than version 56, a decision about a finding only one version reports, and upgrades or rollbacks with real binaries on Linux or Windows.
