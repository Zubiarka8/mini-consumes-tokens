# ADR-056: Stored relation candidates

## Status
Accepted (2026-12-14). Approved by the owner in issue #789; implemented in PR #790.

## Context
- A relation's candidates are the symbols it may denote. `relation_candidates` derived them at read time as a SQL view (migration 33, rewritten up to migration 40). One row is one `(relation, symbol)` pair; resolved, ambiguous and unresolved follow from how many rows a relation has.
- Every relation query reads it: `find_references`, `find_calls`, `find_callers`, `impact_analysis`, `find_tests`, `build_context_pack`, `find_path`, `get_dependency_graph`, the dead-code check and the dashboard.
- On a project with a common name the view is the whole cost. The 130-crate `mid` fixture (355,652 relations, 144,902 symbols) has 1,057 symbols named `new` and 9,783 relations to that name, about 10 million `(relation, symbol)` pairs for that name alone and 32.6 million over all names. The view tests every pair: with the 0.4.1 work so far (HEAD `c70c4310`), `find_calls`, `build_context_pack`, `find_path`, `find_tests` and `impact_analysis` on `map`, `new` or `Error` still take 5 s to more than 60 s, and `find_calls` and `build_context_pack` do not finish in a 60 s cap. Version 0.4.0 does not finish them either.
- Measured with the view evaluated directly (SQLite 3.54, release build, `mid` index of the HEAD binary):

  | Query | Time |
  |---|---|
  | `small` fixture (45k relations), all candidates | 114 s |
  | `small`, relations named `new` (1,022 relations, 126 definitions) | 46 s |
  | `mid`, 1/10 of the relations named `new` | over 100 s |
  | `mid`, one relation in 500 | over 100 s |

  A profile on `small` shows where it goes: with the inheritance rule of the view cut out, the same 1/8 sample of `new` takes 0.02 s instead of 5.3 s. SQLite re-evaluates the qualifier's inheritance chain (a recursive query) for every candidate, although it depends on the relation alone. On `mid` the per-pair test is the next cost.
- The planner statistics fix (`dfb9c477`) removed the largest constant factor but not this one.

## Options
### A. Rewrite the view
Make the same rules cheaper to evaluate: hoist the inheritance chain, narrow the candidates by name and parent first.
- Pro: no stored state, nothing to keep consistent.
- Con: a view is evaluated per read. Even with the two costs above removed, every read of a common name still evaluates its relations (each `find_calls` of `new` would be 9,783 evaluations). SQLite cannot cache a correlated lookup across rows, so the hoisting needs temporary tables, which a view cannot create. Rewriting the rules by hand also risks changing which relations resolve.

### B. Store the candidates, keep them in step with reindex (chosen)
The candidates are stored, as sets (see Decision). `relation_candidates(relation_id, symbol_id)` stays readable under its name, as a view over the stored sets, and returns exactly what the rules view returns. The rules view stays, renamed `relation_candidates_view`, as the specification the stored data must equal and as the oracle in tests. Callers keep reading `relation_candidates` unchanged.
- Pro: reads become index lookups, a relation's candidates are one set, and "which relations may name this symbol" is the second index.
- Con: extra state to keep consistent, disk, and extra work in a reindex. The design below bounds both.

### C. Store a resolved target per relation (`to_symbol_id`)
Rejected earlier (migration 7 dropped `to_symbol_id`): a backfilled-by-name target outlives a reindex of the file that declared it, and ambiguity has no single value.

## Decision
Option B.

- **Migration 42** drops the view `relation_candidates`, recreates its text as `relation_candidates_view`, and creates:
  - `candidate_sets(id, hash UNIQUE)`: one row per distinct list of candidate symbols; `hash` is 16 bytes of SHA-256 over the sorted symbol ids.
  - `candidate_set_members(set_id, symbol_id)` (`WITHOUT ROWID`, primary key `(set_id, symbol_id)`, index on `symbol_id`, `ON DELETE CASCADE` on both foreign keys).
  - `relation_candidate_sets(relation_id PRIMARY KEY, set_id)` with an index on `set_id` and `ON DELETE CASCADE` on both foreign keys. A relation without candidates has no row.
  - the view `relation_candidates` = `relation_candidate_sets JOIN candidate_set_members`, with the columns `relation_id` and `symbol_id` of the old view.
  - `relation_candidates_state(key, value)`.

  The tables start empty; the first reindex fills them (`ready` is absent from the state table until then), so the migration itself is instant and needs no reparse. Until that reindex a migrated index reports every relation unresolved, as after migrations 35 and 37. An earlier revision of this branch stored one `(relation, symbol)` row per candidate (6.29 M rows on `mid`); nothing was released, so migration 42 was amended instead of adding 43.
- The view's SQL is written once, in `schema.rs`, as macro pieces. Migration 42's oracle view and the statement that fills the table are built from the same pieces. The fill statement differs in two places, both a different way to find the same rows (below), not different rules.
- **Migration 41** (`index_issues.content_hash`, a syntax-error file is not parsed again while its content is unchanged) is unreleased and is part of this branch. 42 follows it; nothing in 42 depends on it, and they ship together.

### How the table is kept equal to the view
`mct-index/src/candidates.rs`. A reindex (full walk, or by paths) calls `begin` before it writes and `finish` before it publishes, inside the run's transaction.

1. **Fresh table** (`ready` unset, which includes the first `init`): `finish` computes every relation.
2. **Otherwise** `begin` creates `TEMP` triggers that log what the run touches: symbol and alias names inserted or deleted, relations inserted, inheritance (`extends`/`implements`) relations inserted or deleted, file paths added or removed, a file's language or role changed in place, and whether a `module` symbol was among them. A run that touches none of these (the no-op reindex) writes nothing.
3. `finish` selects the relations those changes can reach and recomputes just those, with the view's rules:

   | Change | Relations recomputed |
   |---|---|
   | file added, edited or renamed (its symbols are replaced) | relations inserted by the run; every relation whose `to_name` or `target_module` is a name that file's symbols or aliases had or have |
   | file or symbol deleted | its rows leave by `ON DELETE CASCADE`; relations that named one of its names are recomputed (a name may now be unique, or shadowing ends) |
   | symbol renamed | both names, as above |
   | alias added or removed | relations to that alias |
   | `extends`/`implements` added or removed, or a type renamed | relations whose qualifier is that type or a subtype of it (closure over the inheritance edges, 9 levels, one more than the view's 8) |
   | file added or removed | relations whose `target_path` is that path; when it is a `svelte.config.*`, relations with a `web_app` |
   | a `module` symbol added or removed | the `@/` and `#` imports, which resolve through ts-alias lookups by path |
   | language or role of a file changed in place | relations from it and relations to its symbols' names |
   | any row of `cargo_packages`, `cargo_renames`, `package_manifests`, `package_imports`, `include_dirs`, `web_roots`, `ts_configs`, `ts_paths`, `vite_aliases` | everything: their digest is stored in the state table and a different one rebuilds |

   The rules of the view that look at other symbols of the same file (shadowed module, local scope, parent type) need no entry of their own: a changed file replaces all of its symbols, so all of its names are in the run.
4. The recomputed relations' mappings are deleted and recomputed (below). The rest of the data is untouched.

Storing sets:
- The fill evaluates the view's rules once per *group* of relations it cannot tell apart: same values of every relation column the view reads, and same language and role of the caller's file. The file itself counts only when it declares a symbol of the relation's name (or an alias of it) that other files may not see (a variable, a function, a file-scoped symbol), or when the relation has a `module` or an `include_spec`, which manifests and include directories place by path. The relation's line counts only when the caller's file declares a variable (or an alias of one) with the relation's name, because only the local-scope rule reads it. Those columns are the whole input of the view besides other tables, so the relations of a group have the same candidates. A name defined hundreds of times is written in thousands of places, many of them alike (215,210 relations, 87,057 groups on this repository before the line rule).
- A group's candidates are hashed. A hash that has no set gets a new set and its members; every relation of the group is mapped to the set.
- Sets are never edited. A symbol deleted by the run removes its member rows by cascade; a temporary trigger records the sets that lost a member and they are deleted (and with them their mappings, which are recomputed because the same names reach the same relations). Without this, a set could be matched by hash after a deleted symbol's id was reused in the same run. A temporary trigger on the mappings records the sets a relation stopped using, and those with no relation left are deleted.

The two differences of the fill statement from the view: the relation's same-named symbols are read from a temporary table indexed by `(name, parent)` and cut to the ones that can pass the qualifier test (the same symbols the view's first predicate lets through) and, without a qualifier, the local-scope rule (a variable local to a function is offered to its own file only), and the qualifier's inheritance chain is read from a temporary table computed once per `(qualifier, language, name)` instead of per candidate. `relation_candidate_differences()` evaluates the real view and diffs it with the table; the tests below use it.

A relation that names its target's file (`target_path`, without an include directory or a web root) reads the same-named symbols of that file through `symbols(name, file_id)` instead: the view accepts no other. Otherwise the cost grows with the square of the files that share a name, such as linked `README` notes.

### Verification
- `crates/mct-index/tests/relation_candidates_table.rs`: seeded random histories over a toy parser (three languages, files with symbols, parents, `extends`, qualified, path-pinned, module, include and web-app calls, `mod` symbols, Cargo manifests). Each step adds, edits, deletes or renames a file or edits a manifest, reindexes by full walk or by paths, and requires the table to equal the view. A targeted test covers an inheritance change that touches none of the relation's names. The default runs 40 histories of 25 steps; `MCT_CANDIDATE_SEEDS=150` runs more.
- The oracle also fails on a stored set no relation uses, an empty set, and two sets with the same members, after every step.
- Unit tests in `candidates.rs` for the rules the toy parser cannot reach (include directories, Svelte config, ts alias imports), for relations that differ only by line or by file, and for a deleted symbol's id coming back in the same run (removing the stale-set deletion makes it fail).

## Cost
Medians of 5, interleaved A/B, release builds, `--no-obsidian`, on a shared machine; vault files are byte-identical in all four binaries. The full tables and the equality evidence are in the report that goes with this change (`mct-0.4.1-candidate-sets-before-after.md`). "View" is `c70c4310` (no stored data), "one row per candidate" is `3a57836b`, "sets" is this design.

| | v0.4.0 | view | one row per candidate | sets |
|---|---|---|---|---|
| `init`, mid (130 crates) | 8.9 s | 8.9 s | 40.8 s | 24.5 s |
| `init`, repo / small | 6.5 / 0.41 s | 5.1 / 0.38 s | 25.3 / 0.82 s | 11.3 / 0.60 s |
| database size, mid / repo / small | 74.9 / 52.7 / 5.3 MB | same | 225.7 / 66.7 / 7.2 MB | 84.5 / 57.9 / 5.9 MB |
| 1-file reindex, mid / repo / small | 0.27 / 0.23 / 0.05 s | 0.30 / 0.24 / 0.04 s | 0.39 / 0.91 / 0.14 s | 0.47 / 0.64 / 0.09 s |
| reindex of a file defining common names, mid / repo / small | 0.27 / 0.25 / 0.09 s | 0.30 / 0.24 / 0.09 s | 13.1 / 4.5 / 0.24 s | 6.2 / 1.9 / 0.19 s |
| `find_path`, `find_tests`, `build_context_pack` on common names, mid | over 60 s | over 60 s / 3.0 s / over 60 s | 1.5 / 0.08 / 0.21 s | 1.8 / 0.10 / 0.27 s |

Factoring brought the database to 1.1x (mid) the size without stored data, down from 3.0x, and `init` to 2.8x on mid (4.6x before) and 2.2x on repo (5.0x before). It does not bring `init` or a common-name reindex back to the view's: evaluating the rules once per group of alike relations is still tens of millions of tests on `mid`, and a reindex of a file that defines a common name changes the ids of its symbols, so every relation to that name is recomputed. Queries stay where the one-row-per-candidate version had them (within about 25% on the slowest, `impact_analysis` and `find_path` on mid).

## Rollback
The index is a cache that a reindex rebuilds. To go back to a binary without migration 42, delete `.mct-index/` (or run `mct-cli clean` for the index) and `init` again with the old binary. The migration is forward only, like the ones before it; there is no in-place downgrade. The view `relation_candidates_view` is the previous behaviour, so a code revert that reads the view instead of the table needs no data change beyond renaming the view back.

## Consequences
- Common-name relation queries read stored rows instead of evaluating the view. `relation_candidates` keeps its name and columns for every caller.
- A reindex pays for the relations a change reaches. A file defining a very common name (`new`, `fmt`) reaches every relation to it; this is the worst case of the incremental update (see the report for its measured cost).
- Any new writer of `symbols`, `relations`, `symbol_aliases` or `files` outside the reindex must either run inside `candidates::begin`/`finish` or call `Index::refresh_relation_candidates`. Tests that insert rows by hand do the second.
- A change to the view's rules is a new migration that must also update `STORE_CANDIDATES_SQL` and, for a rule with a new input table or column, the rows of the table in the list above. The oracle test fails when they drift.

## Not done
- Parallel filling of the table: SQLite has one writer.
- Reindex that keeps unchanged symbols' ids and nets out unchanged candidates: the same-file rules (nesting, shadowing, local scope) make "unchanged" depend on the whole file, so it is not a small change. A file defining common names still recomputes every relation to them (6.2 s on mid).
- Dropping the view once the oracle test is no longer wanted.
