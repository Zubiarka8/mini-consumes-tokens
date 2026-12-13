# ADR-056: Stored relation candidates

## Status
Proposed (2026-12-13). The owner still has to approve it, as an issue and ADR upstream. The implementation is on the local branch `perf/041-before-after` and has not been pushed.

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
A table `relation_candidates(relation_id, symbol_id)` holds exactly what the view returns. The view stays, renamed `relation_candidates_view`, as the specification the table must equal and as the oracle in tests. Callers keep reading `relation_candidates` unchanged.
- Pro: reads become index lookups, a relation's candidates are one primary-key range, and "which relations may name this symbol" is the second index.
- Con: extra state to keep consistent, disk, and extra work in a reindex. The design below bounds both.

### C. Store a resolved target per relation (`to_symbol_id`)
Rejected earlier (migration 7 dropped `to_symbol_id`): a backfilled-by-name target outlives a reindex of the file that declared it, and ambiguity has no single value.

## Decision
Option B.

- **Migration 42** drops the view `relation_candidates`, recreates its text as `relation_candidates_view`, and creates `relation_candidates` (`WITHOUT ROWID`, primary key `(relation_id, symbol_id)`, `ON DELETE CASCADE` on both foreign keys), the index `idx_relation_candidates_symbol(symbol_id)` and `relation_candidates_state(key, value)`. The table starts empty; the first reindex fills it (`ready` is absent from the state table until then), so the migration itself is instant and needs no reparse. Until that reindex a migrated index reports every relation unresolved, as after migrations 35 and 37.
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
4. The recomputed relations' old rows are deleted and the view's rows inserted. The rest of the table is untouched.

The two differences of the fill statement from the view: the relation's same-named symbols are read from a temporary table indexed by `(name, parent)` and cut to the ones that can pass the qualifier test (the same symbols the view's first predicate lets through), and the qualifier's inheritance chain is read from a temporary table computed once per `(qualifier, language, name)` instead of per candidate. `relation_candidate_differences()` evaluates the real view and diffs it with the table; the tests below use it.

### Verification
- `crates/mct-index/tests/relation_candidates_table.rs`: seeded random histories over a toy parser (three languages, files with symbols, parents, `extends`, qualified, path-pinned, module, include and web-app calls, `mod` symbols, Cargo manifests). Each step adds, edits, deletes or renames a file or edits a manifest, reindexes by full walk or by paths, and requires the table to equal the view. A targeted test covers an inheritance change that touches none of the relation's names. The default runs 40 histories of 25 steps; `MCT_CANDIDATE_SEEDS=150` runs more.
- Unit tests in `candidates.rs` for the rules the toy parser cannot reach (include directories, Svelte config, ts alias imports).

## Cost
Measured against HEAD `c70c4310` and v0.4.0 `0cc39930`; the full tables are in the report that goes with this change. Summary (medians of 5, interleaved):

| | v0.4.0 | HEAD | stored table |
|---|---|---|---|
| `init --no-obsidian`, mid (130 crates) | n/a | 7.3 s | 37.2 s |
| `init` with vault, mid | n/a | 48.4 s | 38.0 s |
| `init`, small / repo | 0.84 / 7.1 s | 0.70 / 5.9 s | 1.73 / 26.5 s |
| 1-file reindex, mid | 101 s | 43.9 s | 0.74 s |
| 1-file reindex, small / repo | 0.08 / 1.7 s | 0.08 / 1.1 s | 0.28 / 1.4 s |
| reindex of a file defining very common names, mid | 102 s | 43.8 s | 15.2 s |
| database size, mid / small / repo | 77 / 9.8 / 53 MB | same as v0.4.0 | 236 / 12.9 / 67 MB |
| `find_path`, `find_tests`, `build_context_pack` on common names, mid | over 60 s | over 60 s | 2.1 s / 0.10 s / 0.53 s |

The price is `init` without the vault (about 5x slower on mid) and database size (about 3x on mid). HEAD hides part of the init gap because its vault export evaluates the view (39 s on mid); the stored table makes that export 0.7 s. A reindex that touches a file defining many common names recomputes every relation named like those symbols, which is where the remaining reindex time goes.

## Rollback
The index is a cache that a reindex rebuilds. To go back to a binary without migration 42, delete `.mct-index/` (or run `mct-cli clean` for the index) and `init` again with the old binary. The migration is forward only, like the ones before it; there is no in-place downgrade. The view `relation_candidates_view` is the previous behaviour, so a code revert that reads the view instead of the table needs no data change beyond renaming the view back.

## Consequences
- Common-name relation queries read stored rows instead of evaluating the view. `relation_candidates` keeps its name and columns for every caller.
- A reindex pays for the relations a change reaches. A file defining a very common name (`new`, `fmt`) reaches every relation to it; this is the worst case of the incremental update (see the report for its measured cost).
- Any new writer of `symbols`, `relations`, `symbol_aliases` or `files` outside the reindex must either run inside `candidates::begin`/`finish` or call `Index::refresh_relation_candidates`. Tests that insert rows by hand do the second.
- A change to the view's rules is a new migration that must also update `STORE_CANDIDATES_SQL` and, for a rule with a new input table or column, the rows of the table in the list above. The oracle test fails when they drift.

## Not done
- Parallel filling of the table: SQLite has one writer.
- Dropping the view once the oracle test is no longer wanted.
