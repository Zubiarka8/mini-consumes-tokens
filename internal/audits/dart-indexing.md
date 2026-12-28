# Dart indexing

## What changed

| Finding | Cause | Now |
| --- | --- | --- |
| Generic calls missing | the callee of `f<T>()` sits in an `instantiation_expression`, and `T<A>.name()` is a `constructor_invocation`; the walker read neither | calls |
| No type references, tear-offs or static reads | never emitted | `references`, except locals, type parameters, `dart:core` primitives and `x.name` of unknown type |
| `Type.name()` unresolved | the symbol was `Circle.unit`, the call `unit` | the symbol is `unit` of `Circle`; calls carry the type; tools accept `Type.member` |
| Names ignore scope and imports | no target evidence on calls and supertypes | own members, this file's top level, import prefixes, and SDK `show` or prefix imports are used |
| `ui.Paint()` recorded as a call of `ui` | the first `type_identifier` was taken | the type |
| Calls in top-level initializers, `: this.x()`, redirecting factories, enum entries | not visited | calls |

`names.rs` holds the rules. Evidence is set only when the file proves it: a name bound in any block of a declaration claims nothing.

## Verification

Measured with release builds before and after the change, on a large Dart codebase.

- About three times as many calls resolve to one definition, and `extends` relations with one candidate go from 20% to 87%. References, which were not recorded, now are.
- No call site was lost. A random sample of 40 relations with one candidate was read against the source: 40 correct.
- Dead code candidates in library code drop to about one in thirteen of the earlier count.
- Cost of indexing: see below. `find_dead_code` takes about twice as long and `get_indexing_status` about three times. A reindex without changes and the other queries stay about the same.
- All 28 MCP tools were called on small fixtures: 47 of 48 checks pass (31 before). The one that fails is the extension limit below. The 8 watcher checks pass (edit, new file, rename, delete).
- Scoped queries: 36 `find_references` and `find_callers` queries with `path` and `language` return exactly the rows of the unscoped query under that path (19,485 rows), and 12 with another language return none.
- The `dot` and `mermaid` exports of `get_dependency_graph` have the edges of the plain answer. A repeated `search_symbols` gets the short cached reply, `cache: false` the full one, and an edit drops it. A duplicate group dismissed in the dashboard leaves `find_duplicate_code`, and `include_reviewed` lists it again.
- Not tested: `semantic_search` and `hybrid_search` with a model, because the build has none; the reuse of cached answers for similar queries needs one too. `pubspec.yaml` is not read.

## Cost of indexing

Release builds before the change and now, a new index each time and the builds in alternating order. The two larger sets were measured twice, by the author and by an independent check (5 runs and 2 runs each, on slightly different copies of the mixed tree); the other two once, 5 runs. Times are medians on one machine in normal use, and single runs differ by up to 25%, so read them as an order of magnitude. The instruction counts are steadier.

| Code | `init` time | Instructions | Database |
| --- | --- | --- | --- |
| Large Dart package, 1,700 files | about 20% longer (14 to 18 s, 20 to 24 s) | +13% to +14% | 92 to 172 MB (+87%) |
| Dart command line tool, 900 files | about 15% longer (4.0 to 4.6 s) | +14% | 30 to 49 MB (+60%) |
| Small Dart apps, 1,200 files | about 10% longer (1.5 to 1.7 s) | +11% | 9.6 to 15.5 MB (+61%) |
| Mixed tree, over 11,000 files, more than half Dart | 25% to 33% shorter (107 to 80 s, 107 to 72 s) | -11% to -12% | 273 to 423 MB, 302 to 464 MB (+53% to +55%) |

- An earlier version of this document gave +60% time and +40% size. It was measured on the mixed tree only, whose other files dilute the cost, and the size was that of the whole index folder, notes included. On the large package that build took about twice the time (+63% instructions).
- Most of the added time was not parsing but storing the candidates of each relation: every relation was tested against every symbol of its name, and most symbols of a common name are locals of other files, which can never match. They are now skipped, and relations that differ only in their file share one evaluation when the file cannot change the answer. This serves every language: over the same rows, the stored candidates of 16 projects in 15 languages (3.7 million relations) are identical, with 2% to 43% fewer instructions for `init`.
- A reindex after editing one file costs more, because more relations carry each changed name, and how much depends on the names in the file. On the large package, two small files took 0.7 to 1.4 s and 0.9 to 1.0 s, and one of the largest 2.4 to 4.3 s and 2.7 to 4.8 s in the two measurements, about 1.8 times as long. Before the candidates were fixed, the large file took 12 to 18 s.
- The size is the data itself: the large package goes from 500,000 to 1,000,000 relations, 457,000 of them references, each with its indexes and candidates. Nothing was found to remove without losing answers.
- Peak memory varies between runs. It stays within about 10% on the two larger sets and grows by about a third on the tool (45 MB) and a quarter on the apps (15 MB).

## `Type.member` queries

`Foo.make` also listed `Ghost.make()`: the query kept every relation to `make` without a candidate, in every language that stores the written type.

A relation without a candidate now counts only when it is written on the type, on a type alias of it, or on a renamed import of it. Relations with candidates are unchanged, so `x.make()` on an unknown `x` is still listed as ambiguous. A Dart `typedef` of the same file is read as the type it names.

Java and Kotlin call each other's types, and relations resolve inside one language, so those calls have no candidate. They count when the packages, imports (also of the member, `import p.Foo.make`) and supertypes of the files lead to the type: a `Foo` imported from another package, declared in the caller's own, or not visible to the caller is another type. A Java name that nothing in the file explains is taken as written in full, unless `java.lang` has it. The length of an import tells `p.Foo.make` from `p.Foo.In.make`, whose paths are not stored whole. They stay unresolved. On a mixed Java and Kotlin codebase, 14 queries lost no row, and every added one names the type or inherits it in the source.

`crates/mct-cli/tests/type_member.rs` covers it in eight languages, and Java and Kotlin in both directions. In 32 queries on large Dart and Java codebases, every removed row was checked against its source line and none was written on the queried type. The check adds up to about 40 ms per call; a synthetic mixed project with 8,000 calls of a type name that 51 packages declare takes about 55 ms in total, and one with 4,000 subclasses about 0.5 s. The time follows the number of subclasses whether they are in many files, in one, or nested in one type and imported one by one (about 0.15 s for 4,000). Names without a type do not run it.

## Contracts and migration

- `Circle.unit` is no longer a symbol name. A lookup by that text still finds it, through `Type.member`. That fallback works for every language, and only when no symbol has the written name.
- Migration 44 clears the hash of Dart files, so a plain reindex parses them again. An older binary cannot open the index afterwards, as with 41 to 43.
- The `Type.member` fix changes queries only and needs no reindex. The same-file `typedef` reading does: it is covered by migration 44, except in an index already built by a development binary of this branch, which needs `mct-cli init --force`.

## Limits

- An unqualified name inside a class, such as `refresh()`, may be inherited or imported, so it stays ambiguous when several definitions share the name. Choosing by the imports needs the export graph, which the resolver does not read.
- `x.name` outside a call is not recorded, and `x.name()` is matched by name only.
- A member called through a `typedef` of its type from another file is unresolved.
- `Type.member` queries, by language: a Rust `use m::Rod as Rol` stores only the new name, so `Rol::bend()` without a candidate is left out; a Kotlin `typealias` records no target, so calls on any alias stay listed as unresolved; TypeScript and Swift do not store the written type, so calls on other types stay listed as ambiguous.
- Between Java and Kotlin, `Type.member` leaves out calls whose parser does not store the type: `p.Foo.make()` in Kotlin, `Kob.INSTANCE.go()` and `Kom.Companion.go()` in Java, a receiver of unknown type, and a Kotlin `typealias` of a Java type. Nor does it list a call through `import p.Foo.*` or `import p.Foo.make as mk` in Kotlin, one through `import static p.Kob.*` in Java, a parameter type written in full in Kotlin, or a type written in full in a file with a wildcard import of another package. A type named as one of `java.lang` and written in full (`p.Math.abs()`), and an unqualified call in a class nested in a subtype, are not listed either. An import with backticks or unusual spacing counts for the outer type and the nested one. A renamed import of a nested type (`import s.Shapes.Aaa as Z`) also counts for a sibling whose name is as long (`Bbb`). A supertype written in full whose last segment is also the name of a local type is not followed. Inside one language, a renamed import (`import q.Foo as F`) or one of a nested type (`import q.Foo.In`) counts for every `Foo`, whatever its package. A member import whose name also exists in the caller's language stays with the candidates of that language. Only the last segment of an imported package is stored, so `a.p.Foo` and `b.p.Foo` are not told apart.
- Calls between Swift and Objective-C, or C and C++, are not listed by `Type.member`: the written type is not stored.
- An extension used only through its members is still a dead code candidate.
- An unnamed extension gives no member symbols; its calls belong to the file.
- A type that refers to itself, or two that refer to each other, are not dead code candidates, as in the other languages.
- `Type` receivers are recognised by `UpperCamelCase`; `IO.x()` claims nothing.
- Not changed: oversized failure lists in `get_indexing_status` and `reindex`, the direct caller count of `impact_analysis`, `status` creating an index folder.
