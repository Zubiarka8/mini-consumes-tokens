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

Changes 1, 2 and 3 of the table above, and part of 6, all in `mct-lang-csharp`. Measured on the same aspnetcore copy
by dumping the parser output of every `.cs` file. `68b884dd` is the first version of this change, replaced after review.

| Measure | Before (`20080d0e`) | `68b884dd` | Now |
| --- | --- | --- | --- |
| Files that fail to parse | 184 | 3 | 3 |
| Symbols | 390,237 | 399,997 | 400,187 |
| Relations | 959,595 | 979,528 | 979,840 |
| Files that parsed before and fail now | | 0 | 0 |
| Conditional `namespace X;` symbols lost | | 91 in 40 files | 0 |
| Calls lost with a split `#else` | | 2 (`IsAscii`, `IndexOf`) | 0 |

- Grammar 0.25.1 alone parses 177 of the 184, but silently skips every `#else` and `#elif`. `conditional.rs` blanks the
  directives, keeps every offset, and parses the file until each branch was read once without an error. Branches of
  whole declarations are read together; the others in turn, and `merge.rs` keeps what the readings share once.
- **A file is indexed in full or reported.** A branch that never parses, directives that do not pair up, a branch the
  grammar still skipped, or more than 64 readings or 8 MiB of them are a syntax error for the file, as any other is.
- `68b884dd` lost `#else` code without a word when an interpolated string held `//` or `/*`, and when any branch of the
  file had an error. Both are fixed.
- `extension` blocks and `union` types are indexed; the receiver is a symbol and types the calls of its block. Before,
  one short `extension` block was read as a constructor.
- `var (a, b)` in a `foreach` declares its locals (part of finding 2). 134 null-conditional calls (`x?.M()`) got the
  type of their receiver.
- Of the calls and references that disappeared, those read by hand are misreadings of the old grammar (`a.Size * n` was
  a pointer type) or the `or` pattern below. Not every one was read.
- In the 181 recovered files a regex scan finds 2,622 type and method declarations. The 116 without a symbol of that
  name are `new X(` expressions (94), code inside string templates (20) and attributes on type parameters (2).

MCP tools, driven on a small fixture and seven real files with the expected rows taken from the source (`toolcheck.py`;
the server over stdio for the two later versions, `mct-cli call` for the first): `find_symbol`, `list_symbols`,
`find_callers`, `find_calls`, `find_references` (types, imports, calls), `get_indexing_status`, `find_dead_code` and the
"Incomplete" note. 6 of 25 checks pass before, 11 on `68b884dd`, 23 now. The fixture is built around these findings, so
the numbers say nothing about C# at large. The two that fail, in every version, ask `find_symbol` for a name with its
namespace (`A.B.Type`): the index stores it, the tool does not look there.

### After independent QA of `7d02d389`

QA found a type in a tuple type argument of `new X<(...)>()` that grammar 0.25.1 had lost. Fixed, with three related
defects. Compared on the same 10,782 files that parse:

- The type arguments of `new` are references: 8,543 more. The baseline had one of them, the one QA found
  (`EvictionReason`); `new List<Row>()` never gave any. The constructed type itself stays a call.
- The name of a tuple element (`Entry` in `(object Entry, int)`) is no longer a reference: 709 fewer. It was one in every
  version, and could keep a class of that name out of the dead code.
- Two headers with different names for one body (`RouteAsync` and `Route` in `TreeRouter.cs`) both make its calls and
  references: 17 calls and 4 references more. Only the first had them. (Some were in a branch the owner never compiles
  with; corrected in the last section.)
- A file whose split branches need more readings than allowed is refused before the first one, on the line of the widest
  `#if`. It was refused after all of them, on line 1. The first version of this also refused files that `7d02d389`
  indexed, because it counted branches without code (empty, or comments only). They count for nothing now.
- A method whose header and closing brace are both split was two symbols, and its calls were listed twice. Two readings
  of a declaration that overlap, neither inside the other, are now one symbol (see below for overloads).

A script checked every added and removed reference against the source text: each is a type argument of `new`, a tuple
element name or one of the 4 above, and no owner has the same reference twice. Symbols did not change.
Relations are now 987,695.

`init --force` with release builds, runs alternated, on a machine with other work running (CPU seconds, lowest run):

| Input | Before | `7d02d389` | Now |
| --- | --- | --- | --- |
| `src/Http` of aspnetcore | 9.62 | 9.30 | 9.86 |
| 3,000 methods, one split `#if` of 2 branches | syntax error | 0.43 | 0.43 |
| The same with 8 branches | syntax error | 1.40 | 1.48 |
| The same with 40 branches | syntax error | 6.55 | 7.09 |
| The same with 70 branches | syntax error | 8.78, then refused | refused at once |

The cost of a split `#if` is one reading of the whole file per branch. Between the last two versions the difference is
within the noise of the runs (the 40-branch medians are 8.86 and 7.35).

After merging main at `2795c9cf` (C++ PR #806, no file in common), the parser output for all 10,785 files is the same
as before these last two corrections: aspnetcore has no such code. 13 of 13 MCP queries on the fixture of this round
pass (10 before them), and the earlier set stays at 23 of 25. Timings, alternated, did not change beyond noise.

### Overloads that share a body

A review of `06a6f413` found that two overloads were taken for one when a branch closes the first and opens the second
and they share the last brace, or overlap. The second vanished without a word, and its calls went to the first. The
readings were matched by name and position alone. Now:

- Headers that start apart are one declaration only if they are in the same type and repeat the parameter types,
  `ref`/`out`/`in` and the number of type parameters. `string?` is `string`, as in the language.
- A declaration that a reading has under its own header is never matched to another one of the same reading.
- What was read before is told apart by its owner too, so a shared call belongs to each of the overloads.

This also changes two headers with other parameters over one body, which were one symbol on purpose: they are two
overloads now, each with the calls of the body. aspnetcore has six, all read by hand (`Match`, `TreeRouter`,
`ResolveResourceCollection`...): 400,193 symbols (6 more) and 987,751 relations (56 more). 54 relations had an owner
that no build gives them, which this section did not say at first; see the next one. 13 of 13 MCP queries on these cases pass (5 on `06a6f413`). In the
earlier set 22 of 25 pass: the third failure is the check that expected one symbol for `Save(string)` and
`Save(object)`. Timings did not change beyond noise.

### Calls that no build makes, and one method in two spellings

A review of `5b7a5520` found that an overload got calls from branches it can never be compiled with (the two `TreeRouter`
constructors each had the calls of both), and that `F(int)` and `F(Int32)`, or a default value, made one method two.

- `#if` conditions are read now, only to know which branches can be compiled together. Where a branch opens a
  declaration that goes on after `#endif`, or moves a bracket, the file is also read as real builds, one for each pair
  of branches that some build has. A relation stays with an owner only if a build can give it that owner.
- **No guess.** If a call of some build is left without an owner, or the conditions are too many to solve, the file fails
  and is reported on that line.
- Parameter types are compared as the compiler does where the text is enough: `Int32` and `System.Int32` are `int`,
  `dynamic` is `object`, tuple element names and `global::` do not count, `?` does not count after a type known to be a
  reference. `ref`, `out` and `in` come from the syntax tree, so attributes and default values do not count.

`builds.py` preprocesses, without MCT, every file with `#if` and up to 6 symbols (288 files, 1,516 builds), parses each
build on its own, and compares the relations and the start and end of their owners with the index:

| Relations in the index | `06a6f413` | `5b7a5520` | Now |
| --- | --- | --- | --- |
| With an owner that no build gives them | 21 | 54 | 0 |
| Of some build, missing | 2 | 2 | 2 |
| In code that no build has, or has only in a build that does not parse | 91 | 91 | 91 |

The 54 are the only difference in the parser output of the 10,785 files: 400,193 symbols and 987,697 relations. The 2
missing are attributes (limits below). The builds are parsed with the same grammar and extractor, so an error those make
in plain code does not show here. `tests/conditional_builds.rs` does the same comparison on fixtures with overloads,
indexers, operators, constructors and nested conditions.

18 of 18 MCP queries over stdio on these cases pass (10 on `5b7a5520`). The earlier sets do not change (13 of 13 twice,
22 of 25). `init --force`, CPU seconds, lowest run, alternated on a busy machine: `src/Http` 9.64 before and 8.41 now,
3,000 methods with 40 branches 4.22 and 4.29, 200 split headers with 8 split `#if`s in each body 0.08 and 0.09.

### Code after an `#if` without `#else`

A review of `6f3a0dde` found calls lost without a word. An `#if` without `#else` that ends one method and starts another
(`} void F(long p) {`) left the code after `#endif` to the second only; without the symbol it is of the first. The lone
branch is read together with the empty one of its condition not being true, and that counted as having read both. Two
more cases came up while fixing it, both also silent: a method that stays open through several such `#if`s in a row, which
takes one build of all of them and not of each two, and one ended by the `#else` of a nested `#if`.

- The file is read as the build that leaves a declaration open for as long as one can, for each branch that decides on
  an owner and all later code in it. Files with more of these than the 64 readings allow are refused with their line.
- The work on conditions has a limit per file. 1,000 nested `#if`s took over a minute on `6f3a0dde`; they are refused in
  0.1 s.

Main (`2795c9cf`) lost no such call silently: it does not parse these files, and says so.

| Random files, each against its 8 builds | Files | `6f3a0dde`: calls lost | Now: calls lost | Now: false owners | Now: refused |
| --- | --- | --- | --- | --- | --- |
| Generator of the review (`hard.py`), two seeds | 1,400 | 1,306 | 0 | 0 | 0 |
| Several `#if`s in a row, nested, `#elif` (`chains.py`), two seeds | 1,200 | 2,338 | 0 | 0 | 1, with its line |

The parser output of the 10,785 aspnetcore files is the same as before, row by row: none has this code. 13 of 13 MCP
queries over stdio pass (7 on `6f3a0dde`, 1 on main); the earlier sets do not change. Timings are within noise.

### Conditions that depend on each other

A review of `b28d99e9` found a caller lost without a word when three `#if`s share symbols and a branch closes a block and
opens another (`} if (p) {`). The last section chose, for one `#if` after the other, the branch that closes the fewest
brackets. That is a guess: another branch can leave the method open as well, and be the only one that a later condition
allows. It is replaced:

- `conditional/worlds.rs` follows the open brackets and headers through every branch and keeps apart the builds that end
  in different places. So it knows each declaration that a build has a piece of code in, and one reading is made for each
  that no reading has. Builds that go on alike are followed once, so unrelated `#if`s do not multiply.
- A header with only the name in the `#if` (`void`, then `F` or `G`) had the calls of both builds in both methods. Each has
  its own now.
- Too many readings, or too much work on the conditions, still refuse the file with a line.

Main (`2795c9cf`) reports a syntax error for each file of the review.

| Random files, each against its 8 builds | Files | `b28d99e9`: lost / false | Now: lost / false | Now: refused |
| --- | --- | --- | --- | --- |
| Blocks closed and opened again, types (`deep.py` of the review), two seeds | 1,200 | 6 / 0 | 0 / 0 | 0 |
| Several `#if`s in a row (`chains.py`) | 600 | 3 / 0 | 0 / 0 | 0 |
| Generator of the earlier review (`hard.py`) | 700 | 0 / 0 | 0 / 0 | 0 |
| Split names, modifiers and attributes (`heads.py`), two seeds | 1,200 | 194 / 512 | 0 / 0 | 0 |

The parser output of the 10,785 aspnetcore files is the same, row by row: none has this code. 11 of 11 MCP queries over
stdio pass (4 on `b28d99e9`, 1 on main). The earlier sets do not change, but for one file that was refused and is now
read. `init --force` stays within noise, on a busy machine: `src/Http` 16.3 CPU seconds (median) and 16.7 before, a
file of 3,000 methods that each end in an `#if` 0.69 s and 0.55 s, 1,000 nested `#if`s refused in 0.7 s.

### Long conditions, and builds that the rest of the file rules out

A review of `b6ca0195` found two faults in the section above:

- Every value of the symbols of a condition was tried before any limit counted. One `#if` of 16 clauses (`A0 && B0 ||
  A1 && B1 ...`, 287 bytes) kept `init` busy for more than a minute, with gigabytes of memory. A part of a condition
  whose symbols are nowhere else in the file is now one symbol, since only its value matters. What is left is counted
  while it is done, and so is the memory: too much of it refuses the file with a line.
- A build that decides on an owner was read with the other symbols all unset, then all set. If neither is valid code the
  caller was lost without a word, as in a file where `#if B` opens a block that `#if !C` closes. The brackets of the
  whole file now choose the other symbols, then the readings that had no error, then, in a file with up to 10 symbols,
  every build. If that rules out all of them, no valid build has the call there. With more symbols it is not known, and
  the file is refused with a line.

The random files of this check showed a third one, older: a caller was kept if its conditions can hold together, even if
each build with it has an error somewhere else in the file, or if a reading only had it because it puts branches
together that no build does. Such a caller is now checked against real builds, and goes if no valid build has it and
the call has another owner. The check has its own limits: what it cannot find out leaves the caller where it was.

| Check | `b6ca0195` | Now |
| --- | --- | --- |
| 16 to 22 clauses, each symbol used once | stopped after 60 s | read, 0.1 s, 15 MB |
| A condition of 3,000 clauses, three times (146 KB) | stopped after 40 s | read, 0.1 s |
| 40 to 1,000 clauses, each symbol also asked for alone | stopped after 8 s of CPU, over 1.5 GB | refused with a line, 0.1 s, 37 MB |
| 600 random files with such pairs (`pairs.py`), each against its 16 builds | 84 calls lost in 59 files, 166 false callers in 111, 3 refused | 0 lost, 0 false, 2 refused |
| 2,800 files of the generators above | 0 lost, 0 false | 0 lost, 0 false |
| Queries over MCP | 17 of 25 | 25 of 25 |

The parser output of the aspnetcore files has one row more: a local variable of `RouteValueDictionary.cs` (line 695) that
only the builds without its `#if` declare. The time of `init --force` is within noise.

Known limits:

- Three files still fail. Two pass an argument named `async:`, which the grammar rejects; the third
  (`ILEmitTrieFactory.cs:575`) lacks a `)` in the source itself, under `#if IL_EMIT_SAVE_ASSEMBLY`.
- No branch is left out for its condition: prose or broken code under `#if false` fails the file, as it did before, and
  calls there stay with the owner they were read with.
- A declaration with several headers for one body is one symbol, with the signature and modifiers of the first, unless
  the name or the parameter types differ and each header starts in its own branch. `Row?` and `Row` count as different, since the text does not say whether
  `Row` is a value type. The members of a type with two names have the first as parent, and the second
  only in their qualified name: a copy of each member would make every call to it ambiguous. A call through the second
  type is still listed by `find_callers`, but as unresolved. Nothing else says so. aspnetcore has no such type.
- A type after several conditional `namespace X;` has the first as parent (it was the last) and a qualified name in
  each.
- Duplicate-code analysis reads the main reading only: callables of a later branch of a split `#if` are not in it.
- The random files have 3 symbols and calls only; they say nothing of shapes the generators do not make. A symbol that the file
  itself sets with `#define` or `#undef` is still taken as one that can have either value.
- A build that does not parse is taken for one that nobody makes, and what only it would show is not looked for. A
  declaration or a call that is written only there is kept where it was read. A false caller can stay in a file with
  more than 10 symbols, or with so many readings that there is no room to check.
- A condition with nine or more clauses of two symbols that other `#if`s ask for one by one is refused as too complex.
  So is a file with ten methods where one `#if` opens a block and an `#if` of another symbol closes it.
- Between ten and twenty methods in a row that each end in an `#if` of their own symbol, inside one another's body, are too many
  readings: the file is refused. `6f3a0dde` took such files, without some of their calls.
- An `#if` inside a parameter list makes one symbol, although its builds have methods with different parameters
  (`RangeRouteConstraint.Match`, `TreeRouteBuilder.MapInbound`, `Rfc6238AuthenticationService.ComputeTotp`). It has the
  signature of the first branch and the calls of every build; nothing says that there is another signature. Two symbols
  would start at the same place, and each call to them would be ambiguous.
- Attributes before an `#if` that holds a complete method in each branch belong to the first method only
  (`FileConverterFactory.CanConvert`), in every version.
- Only a short list of library types is known to be a reference type for `?`. An alias (`using X = ...`) is not followed.
- `x is A.B or A.C` records no reference to `A`. The old grammar recorded some of these by accident.
- The type arguments of a method call (`x.Use<Row>()`) and of a base type (`: Base<Row>`) record no reference, in any
  version. Neither does the type of an array creation (`new Row[3]`) or an inner segment (`new Outer<Row>.Inner()`), so
  `find_dead_code` can list a type used only there.
