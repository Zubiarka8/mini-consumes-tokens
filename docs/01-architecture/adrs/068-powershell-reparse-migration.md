# ADR-068: Patched PowerShell grammar, and migration 56

## Status
Proposed (2027-01-01). The owner has not approved the migration or the bundled grammar.

## Context
- `tree-sitter-powershell` 0.26.4 rejects much valid PowerShell, and a rejected file has no symbols. Of the scripts of several projects that PowerShell 7.7.1 parses without error, it rejected 15%; the latest release, 0.26.6, rejects 13%.
- A `[patch.crates-io]` entry blocks publishing to crates.io, which is why release 0.4.0 has none.
- A plain `reindex` skips unchanged files and unchanged rejected files, so an existing index would keep missing them.

## Decision
- `mct-lang-powershell` compiles its own copy of the 0.26.6 grammar, with changes, from [`grammar/`](../../../crates/mct-lang-powershell/grammar/README.md).
- Migration 56 changes data only, as [ADR-067](067-js-ts-reparse-migration-2.md) did for JS/TS: it clears `files.content_hash` of PowerShell files and the hash of the syntax errors of `.ps1` and `.psm1` files.

## Alternatives
- Rewriting the source at the same offsets and parsing again, as Bash and JS/TS do: most gaps are grammar rules, not single characters, and the duplicate-code tokens would need the same rewrite.
- Waiting for upstream: 0.26.6 reads about a tenth of the rejected files.

## Consequences
- The repository holds a generated `parser.c` of about 5.7 MB, and an upstream release has to be merged by hand.
- Every binary that shares an index must be updated together: an older one refuses version 56, and its message (`migration number that is too high`) does not say why.
- The crate is `Apache-2.0 AND MIT`, not Apache-2.0 like the others, and its package holds the license texts: the upstream code stays MIT and our changes to it are Apache-2.0. What is known about the origin of each part, and that the origin of the scanner is not confirmed, is in the [grammar README](../../../crates/mct-lang-powershell/grammar/README.md#licenses).
- Against PowerShell's own syntax tree, on the same scripts:

  | | Before | After |
  |---|---|---|
  | Valid scripts rejected | 15% | 0.8% |
  | Functions found | 60% | 93% |
  | Calls found | 74% | 98% |
  | Classes and enums found | 77% | 100% |
  | Class methods found | 65% | 100% |

- Cost in CPU instructions, as the median of 7 alternating pairs on each of four projects, three of them with C# files. The projects gained 20 to 123% more PowerShell symbols:

  | Operation | Change, lowest to highest project |
  |---|---|
  | `init` | -2% to +14% |
  | No-op `reindex` | no reliable change: single pairs go from -11% to +23% with the order of the runs |
  | One-file `reindex`, PowerShell, C# or Markdown | +5% to +17% |
  | One-file `reindex` of a script that was rejected before | +16% to +65% |
  | `find_dead_code` | +3% to +32% |
  | `hybrid_search_like` | 0% to +5% |
  | `find_symbol`, `find_callers`, `list_symbols`, `get_dependency_graph` | -2% to +1% |

  No file, symbol or relation of another language changed.
- Where the increase comes from was measured in a second run on the same projects, 7 rounds in rotating order, for `find_dead_code` and a one-file `reindex`. Without the scripts that only the new grammar reads, the two builds differ by -0.3% to +0.5% and by -1.0% to +0.9%; with them, by +3.5% to +32.6% and by +4.4% to +16.2%. So the increase appears only when those scripts are present, and the new parser alone does not explain it.
- That run does not show which part of their content costs the time: files, symbols and relations grow together. The increase is not proportional to the symbols a project gains: the project that gained the most, relative to its size, did not have the largest increase. In two of the four projects the new build still read a few more files in the reduced set. It is one machine and four projects, so the ranges are not a bound for others.

## Upgrade and rollback
- From a release (0.4.0 has version 37): before running any command of the new version, stop every MCP server and dashboard that uses the index, and copy `.mct-index/index.sqlite3` to a place outside `.mct-index/`. Then update every binary and run a plain `reindex`, which parses all PowerShell files once.
- The step is one-way from the first open: `status` is enough to migrate the index. The migration makes no backup, so a copy made after it is a version 56 one.
- There is no in-place downgrade. The rollback, with the copy or without it, is that of [ADR-063](063-markdown-reparse-migration.md#upgrade-and-rollback).
- From an earlier, unreleased build of this branch: run `mct-cli --root <project> reindex --force` once. Those builds already wrote version 56, so the migration does not run again and a plain `reindex` skips the unchanged files. It keeps what the older parser stored, such as an import edge for `. '$PSScriptRoot/x.ps1'`, which PowerShell does not expand in single quotes. No release has version 56, so there is no migration for this case. If a build with version 56 is distributed before this is merged, a parser fix after it needs a new migration.

## Verification
- `mct-lang-powershell/tests/grammar_gaps.rs`, and `mct-index/src/schema.rs` `powershell_migration_reparses_scripts_and_retries_rejected_ones`.
- An upgrade from version 55 with a plain `reindex`, on two projects and, in an independent review, on a small one with a saved decision and a rollback from a copy.
- On a synthetic project of three scripts on macOS: an index of the released 0.4.0 was migrated by `status` and completed by a plain `reindex`; the 0.4.0 binary then refused `status`, `reindex` and `reindex --force`, and read the index again after the copy was restored.
- On an index of an earlier build of this branch, a plain `reindex` kept the false import edge and `reindex --force` removed it.
- `cargo package` builds the crate from its own archive: 347 KiB compressed.
- CI builds the C grammar and runs the workspace tests, with the unit test of the migration, on Linux, macOS and Windows. The upgrades and rollbacks above ran only on macOS. Not tested: the upgrade of an existing index, or its rollback, on Linux or Windows.
