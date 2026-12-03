# ADR-055: Qualified names as symbol aliases

## Status
Proposed (2026-12-03).

## Context
- `docs/02-crates/parsers/language-gaps.md` §3 marked "Symbol aliases" ❌ for every language but PHP, GDScript and Markdown.
- An alias is a name a declaration answers to besides its own (ADR-005, ADR-051). PHP records `\App\Models\User`, so `find_symbol` finds a class by its fully qualified name. No other language could: `com.acme.billing.Invoice` was a fuzzy word search on `Invoice`, ranked by qualifier words in the path or parent. Two `Invoice` classes in different packages were told apart only by that ranking.

## Decision
- **A declaration's qualified name is an alias of it** in Rust, Python, Java, Kotlin, C#, C++, Go and Swift. `mct_core::add_qualified_aliases(parsed, root)` computes it from the parsed symbols alone, with no grammar:
  - the qualifier is `root` (a path-derived module: Python's dotted path with `__init__` dropped, Rust's path under `src/` with `mod`/`lib`/`main` dropped), then the enclosing namespaces (every `Module` symbol but the file's own: a package, a namespace, a Rust inline `mod`), then the enclosing types, outermost first;
  - a method declared outside its type's body (a Go receiver, a Rust `impl`, a Swift extension, an out-of-line C++ definition) is qualified through the type its `parent` names;
  - the segments are joined by `.` whatever the language writes (`::`, `.`);
  - a declaration inside a function (a local, a parameter, a nested function) has none, and neither does one with no qualifier.
- **Search ranks alias matches first.** `search_symbols` and `hybrid_search` turn a qualified query into the alias form: `::` and `.` separate segments, and a leading `crate`, `self`, `global` or `::` is dropped. The declarations whose alias is that name, or ends with `.` plus it (`models.Order` finds `shop.models.Order`), come first. The other hits follow, so a language without aliases is still found. A PHP FQN keeps its own exact-only path.
- No migration: aliases are stored in `symbol_aliases` as before. A file gets its aliases on its next reparse.

## Not done
- JavaScript/TypeScript, C, Objective-C, Lua, Bash and PowerShell write no namespace in source. A JS module is its file, and imports bind names.
- Swift's module is a build target, so Swift has only type-qualified names (`Invoice.Line.amount`).
- Declared re-names (`pub use x as y`, `typedef`, `typealias`, `Set-Alias`) are not aliases here.
- Relation resolution does not use qualified aliases beyond what ADR-051 allows: path-pinned relations and module lookups. The corpus snapshots do not change.

## Verification
- `mct-core/src/qualified.rs` unit tests cover namespaces, nested types, out-of-body methods, nested namespaces, path roots and query normalisation.
- `crates/mct-lang-{java,kotlin,csharp,cpp,go,rust,python,swift}/tests/qualified_aliases.rs` give two same-named types in different namespaces. Each qualified query's best hit is the right one.
