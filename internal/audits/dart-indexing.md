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
- Cost: `init` takes about 60% longer, the index grows by about 40%, `find_dead_code` takes about twice as long and `get_indexing_status` about three times. Peak memory, a reindex without changes and the other queries stay about the same.
- All 28 MCP tools were called on small fixtures: 47 of 48 checks pass (31 before). The one that fails is the extension limit below. The 8 watcher checks pass (edit, new file, rename, delete).
- Not tested: `semantic_search` with a model, `get_dependency_graph` `export`, review groups, the query cache and the groups of `find_duplicate_code`. `pubspec.yaml` is not read.

## Contracts and migration

- `Circle.unit` is no longer a symbol name. A lookup by that text still finds it, through `Type.member`. That fallback works for every language, and only when no symbol has the written name.
- Migration 44 clears the hash of Dart files, so a plain reindex parses them again. An older binary cannot open the index afterwards, as with 41 to 43.

## Limits

- An unqualified name inside a class, such as `refresh()`, may be inherited or imported, so it stays ambiguous when several definitions share the name. Choosing by the imports needs the export graph, which the resolver does not read.
- `x.name` outside a call is not recorded, and `x.name()` is matched by name only.
- A member called through a `typedef` of its type from another file is unresolved.
- An extension used only through its members is still a dead code candidate.
- An unnamed extension gives no member symbols; its calls belong to the file.
- A type that refers to itself, or two that refer to each other, are not dead code candidates, as in the other languages.
- `Type` receivers are recognised by `UpperCamelCase`; `IO.x()` claims nothing.
- Not changed: oversized failure lists in `get_indexing_status` and `reindex`, the direct caller count of `impact_analysis`, `status` creating an index folder.
