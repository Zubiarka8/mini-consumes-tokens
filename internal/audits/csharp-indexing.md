# C# indexing audit (dotnet/aspnetcore)

Source: `examples/csharp/base/aspnetcore` at `62f6ef6d`, copied to `/Users/arkaitz/orca/workspaces/mct-csharp-audit-data/aspnetcore` (original untouched).
Code: `20080d0e`, release build of mct-cli 0.4.0, tree-sitter-c-sharp 0.23.5 (crates.io latest: 0.25.1).
Model: claude-sonnet-5-6, effort medium. Evidence: `/Users/arkaitz/orca/workspaces/mct-csharp-audit-data/evidence`.

## Metrics

| Measure | Value |
| --- | --- |
| `.cs` files indexed | 10,601 of 10,785 (98.3%) |
| Dropped files / lines | 184 / 52,474 of 1,797,264 (2.9%); 50 under test or template paths |
| All languages | 12,250 files, 713,262 symbols, 404 parse failures |
| C# symbols | 390,237 (235,328 variables, 74,476 methods) |
| C# relations | 514,882 calls, 363,527 references, 74,043 imports, 6,698 overrides, 5,493 extends, 4,562 implements |
| Full index | 176.8 s, 490 MB max RSS, 384 MB database, 73 MB Obsidian vault |
| No-op reindex | 5.2 s |
| One `mct-cli call` query | 2.5-4.7 s wall (0.85 s user, 1.3-1.6 s sys), cause not profiled |

## Finding 1: one syntax error drops the whole file

`CSharpParser::parse` returns an error when `root.has_error()`. `RewriteMiddleware` and others are absent from the index.

Attribution: each failed file re-probed after one textual rewrite (`attribute.py`, `cs_failure_attribution.txt`).
It shows which rewrite makes the file parse, not that a fix will recover it.

| Cause | Files |
| --- | --- |
| `#if` / `#else` splitting a construct | 108 |
| Null-conditional assignment (`a?.X = 1`) | 19 |
| `union` declaration | 13 |
| `allows ref struct` | 8 |
| `extension` block | 7 |
| `ref struct` modifier form | 2 |
| Combination | 2 |
| Unattributed | 25 |

Minimal snippets that fail (`snippet_probe.txt`): the rows above, `Unsafe.Add(ref root, i++) = v`,
and `internal ref partial struct S { }`.

## Finding 2: relations missing (`fixture_A.cs`, `fixture_relations.txt`)

| Source | Expected | Actual |
| --- | --- | --- |
| `Count = Count + 1`, `rec.Id` | references to the member | none |
| `Changed += Target`, `Select(Convert<int>)` | reference to the method group | none |
| `is Sub { Count: > 0 } matched` | reference `Count`, local `matched` | neither |
| `foreach (var (left, right) in items)` | two locals | none |
| LINQ `from n`, `let m`; lambda `z =>` | locals | none |
| `this[int i]`, `delegate void Handler(int code)` | parameters `i`, `code` | none |
| `Sub other = new();` | constructor call | type reference only |

Real effect: `find_references AllowCachingResponses` returns nothing, but the property is read at
`HealthCheckMiddleware.cs:61` and written in a test. Some rows may be deliberate; not checked against the docs.

## Checked and correct

- `HealthCheckMiddleware.cs`: types, fields, methods, parameters, locals (including `out var`), imports.
- `find_calls InvokeAsync`: 5 of 5.
- `find_callers CheckHealthAsync`: 24, equal to a filtered grep count (heuristic, not matched line by line).
- Query output warns that unparsed files were not searched.

## Independent improvements

| # | Change (all in `mct-lang-csharp`) | Gain | Risk |
| --- | --- | --- | --- |
| 1 | Mask inactive `#if` branches, keeping offsets, when the raw parse fails | up to ~108 files | symbols in masked branches are lost; nesting and template markers |
| 2 | Upgrade grammar to 0.25.1 | unknown, measure first | node kinds may change across the walker |
| 3 | Mask `?.` assignment, `allows ref struct`, `union`, `extension` if 2 does not cover them | up to ~47 files | rewrites must preserve offsets; `union`/`extension` need real symbols |
| 4 | Keep symbols from error trees instead of dropping the file | all 184 | wrong symbols from error recovery |
| 5 | Index member reads, writes and method groups | correct references and dead code | large database and query growth |
| 6 | Add missing locals and parameters | completeness | low; more symbols |

Next step: try 2 on the 184 files with `mct-cli probe`, then do 1. Both wait until the C++ work is finished.

## Limits

- Stable MCP server: still `indexing` this worktree after 485 s; not investigated.
- Queries ran through `mct-cli call`; the stdio server was built but not driven.
- No tests or check.sh run: no code changed.

## Follow-up: grammar 0.25.1 and conditional compilation

Changes 1, 2 and 3 of the table above, all in `mct-lang-csharp`. Measured on the same aspnetcore copy by dumping
the parser output of every `.cs` file before (`20080d0e` code) and after.

| Measure | Before | After |
| --- | --- | --- |
| Files that fail to parse | 184 | 3 |
| Symbols | 390,237 | 399,997 |
| Files that parsed before and fail now | | 0 |
| Null-conditional calls (`x?.M()`) with a newly typed receiver | | 134 |

- Grammar 0.25.1 alone parses 177 of the 184, but reads only the first branch of each `#if`: symbols under `#else`
  that were indexed would vanish. `conditional.rs` blanks the directives first and keeps every offset. All branches
  stay when each holds whole declarations or statements; only the first stays when they split a construct.
- `extension` blocks and `union` types are indexed; before, one short `extension` block was read as a constructor.
- `var (a, b)` in a `foreach` declares its locals (part of finding 2).
- References that disappeared are mostly misreadings of the old grammar: `a.Size * n` was a pointer type.

Known limits:

- Three files still fail. Two pass an argument named `async:`, which the grammar rejects; the third
  (`ILEmitTrieFactory.cs:575`) lacks a `)` in the source itself, under `#if IL_EMIT_SAVE_ASSEMBLY`.
- Conditions are not evaluated: `#if false` counts as a first branch.
- Under a split construct the other branches are not indexed. In files that parsed before this loses one call
  (`IsAscii`, `UpperInvariantLookupNormalizer.cs:36`).
  In the 181 recovered files a regex scan finds 2,622 type and method declarations (some are `new X(` false hits);
  3 are missing for this reason: `TryGetValueSlow`, `TreeRouter.Route` and the partial `WebAssemblyRenderer`.
- Of several conditional `namespace X;` lines the first is used; it was the last. 40 files lose 91 namespace symbols,
  and the types in them get the first namespace as parent.
- `x is A.B or A.C` records no reference to `A`. The old grammar recorded some of these by accident.
