# Symbol coverage by language

> **Measurement status:** The coverage inventory, scores and examples below
> come from the parser probes at commit `71ec6d0` on 2026-10-19. On
> 2026-11-11 every checklist item not marked `[x]` was probed again with a
> release `mct-cli` built from the phase 2–3 branch stack, and the stale
> ones were corrected. Items marked `[x]` were not probed again; parser PRs
> keep them current. The score tables are recomputed from the checklists,
> and `crates/mct-languages/tests/coverage_scores.rs` fails when they
> disagree.

What each `mct-lang-*` parser puts in the index, construct by construct:
functions, methods, classes and the rest of object-oriented programming,
fields, constants, global and local variables, and the relations between
them. It also covers which features work for each language: symbol search,
callers and references, dead code, repeated code, the import graph, and the
rest. Each language has a checklist, so you can see how much of the
language it covers and what is missing.

Use this page:

- before relying on a tool result for a language, to know what can be in it.
  For example, `find_symbol` returns a Python lambda only when it is bound
  to one name (`f = lambda …`), because other lambdas are not indexed;
- when adding a language. The [language crate template](../../06-templates/lang-crate-base.md)
  asks for inventory entries and a checklist here;
- when changing a parser. Update the cells it changes in the same PR.

Other coverage records, and what each is for:

| Record | What it holds |
|---|---|
| This page | What each parser indexes, by construct, with a checklist per language |
| [`internal/checklist.md`](../../../internal/checklist.md), "Language coverage" | How each crate was built and decided, as a dated history |
| [`internal/corpus-progress.md`](../../../internal/corpus-progress.md) | Corpus size, counts, and parser bugs found while writing the corpus |
| [`CONTRIBUTING.md`](../../../CONTRIBUTING.md#frameworklibrary-coverage-beyond-the-language-table), framework table | Frameworks and libraries (React, Vue, Django, Tailwind…) |
| [`library-support.md`](../../01-architecture/library-support.md) | Where library and manifest support is implemented |

Framework and library coverage stays in the `CONTRIBUTING.md` table. It is
not repeated here, as `library-support.md` asks. Frameworks only add rows to
this page when they change what a language parser emits.

## How this was checked

Initial fixtures from 2026-10-17 were rechecked on 2026-10-19 against parser
sources at commit `71ec6d0` (branch `feat/207-token-twins`), using debug builds.
The review rebuilt `mct-cli` offline
against this checkout; all indexing used temporary roots outside it. For each language, a probe file wrote
the checked constructs with distinctive names (`p_local`,
`P_CONST`, `Circle::area`…). The probe was run through
`mct_languages::build_registry()`, the registry the CLI, the MCP server and
`mct-eval` share, and emitted symbols (kind, parent, name, line range) and relations were
read back. The review repeated the registry probe and cross-checked its
counts with the rebuilt CLI; unverified forms remain `[?]`. Corpus snapshots
are supporting examples, not proof of every syntax form.

Feature probes use a small multi-file project per programming language:
an imported helper, unused callables/types where applicable, duplicate functions,
and `"probe literal message"`. The entry calls the helper and, where present, a
method. Separate HTML/CSS and Markdown fixtures check selectors, note links,
embeds and prose literals.
The applicable tools below were run through `mct-cli call`, the same code
the MCP server runs, plus `mct-cli duplicates`. The review repeated these
checks in temporary projects. Python's duplicate fixture has 33 normalized
tokens: it produces a group with `--min-tokens 20`, not with the default 40.
The tool catalog was checked with `discover_tool_categories`; semantic
inference and attention-mode selection were not exercised.

Implementation facts are defined and recounted in the
[implementation inventory](#implementation-inventory). Source evidence is the
linked parser crate, its `src/` walker and `tests/parse.rs`/`tests/corpus.rs`;
checks for absent forms inspect traversal as well as positive probe output.
Feature gates are linked in [Features by language](#features-by-language).

The "Syntax it recognizes" tables list the grammar nodes each walker
matches. The "Why the gaps exist" tables take their causes from the crate
docs (`//!` comments), `internal/checklist.md`, `errors/REGISTRY.md` and the
probes.

Cells describe the checked forms, supported by parser traversal or probes.
`[?]` means no confirming probe or source evidence was established in this
review; its checklist item states the remaining uncertainty. It does not
mean the construct is missing. See [Re-checking a cell](#re-checking-a-cell)
to repeat a probe.

Legend:

| Mark | Meaning |
|---|---|
| ✅ | Indexed with the expected kind, name and parent |
| ⚠️ | Indexed, but with a different kind, without its parent, or only in some forms |
| ❌ | Not indexed: no symbol or no relation |
| — | Not applicable: the language has no such construct |
| [?] | Unverified; excluded from scores |

## What the index can hold

Read this first. Some gaps are not parser gaps: the shared model has no
place for the information.

A symbol row stores only **name, kind, parent, start line and column,
end line, byte length**, plus file identity and a heading `level` for Markdown (`symbols`
table in `crates/mct-index/src/schema.rs`, `SymbolRecord` in
`crates/mct-core/src/symbol.rs`). The kinds are `function`, `method`,
`class`, `struct`, `interface`, `enum`, `trait`, `type_alias`, `module`,
`variable`, `constant`, `field`, `element`, `rule` and a few web/3D kinds.
Relations are `calls`, `imports`, `extends`, `implements` and `references`,
from one symbol to a target name. Parser-supplied `RelationTarget` evidence
can also constrain resolution by language, parent, qualifier or import path;
ordinary graph queries are not all name-only. Dead-code counts are name-only.

Declaration details ([ADR-034](../../01-architecture/adrs/034-symbol-details.md))
add a separate, sparse store for the signature as written, the parameters
(name, type, default, kind), the return type, visibility, modifiers and
generics. Each parser fills it from syntax only. A language not in this
table emits none yet:

| Language | Symbols with details | Visibility mapping | Modifiers | Not covered |
|---|---|---|---|---|
| Rust | `fn` (free, method, trait, `extern` block), `struct`, `union`, `enum`, `trait`, `type`, associated `type`, `const`, `static` | `pub` → public, `pub(crate)` → crate, `pub(super)`/`pub(in …)` → restricted, `pub(self)` or no keyword → private; none recorded in a trait or `impl Trait for T`, where the trait decides | `async`, `const`, `unsafe`, `extern` (functions); `unsafe` (traits) | closures bound by `let`, enum variants, fields, macro-generated items; parameter defaults (Rust has none) |
| JS/TS | `function` (and generator), methods, functions or arrows assigned to `const`/`let`/`var` or to a class field, classes, interfaces, type aliases, enums, class fields | class members: `private`/`protected`/`public` keyword, `#name` → private, otherwise public (the language default); none outside a class | `async`, generator (`*`), `static`, `readonly`, `abstract`, `override`, `const` (enums) | CommonJS/`export default` function values, abstract method signatures. Types come from TS annotations (`syntax`) or, without one, from a JSDoc `@param {T} name` / `@returns {T}` right above (`doc`); a destructured parameter has no name for JSDoc to match |
| Python | `def` (functions and methods), `class` (an `enum` when it subclasses a standard `enum` base, an `interface` when it subclasses `typing.Protocol`), PEP 695 `type`, module-level and class-body assignments, a lambda bound to one name | none: Python has no visibility syntax (`_name` is a convention) | `async`; `@staticmethod` → static, `@abstractmethod` → abstract, `@override`, `@final` (last name of the decorator) | docstring types, lambdas not bound to one name. A method's first parameter is the receiver (`self`/`cls`, any name) unless `@staticmethod`; after `*` or `*args`, parameters are keyword-only |
| Java | methods, constructors, classes, records, interfaces, annotation types, enums, each declarator of a field declaration | `public`/`protected`/`private`; none → package, but public in an interface or annotation type (the language default) | `abstract`, `static`, `final`, `sealed`, `@Override` → override | record accessors (synthesized, not written), enum constants, `throws` (kept in the signature only). The explicit `Type this` parameter is the receiver; `T...` is variadic |
| Kotlin | `fun` (top-level, member, extension), classes, interfaces, objects, enum classes (`enum`), member properties, `val`/`var` constructor parameters | `public`/`protected`/`private`/`internal`; none → public at top level or in a class (the language default), none recorded for a local declaration | `abstract`, `open`, `final`, `sealed`, `override`, `const`, `inline`, `external` | enum entries, inferred return and property types (an expression body without a written type has none). An extension's receiver type is the `this` receiver; `vararg` is variadic |
| C# | methods, constructors, destructors, operators, conversion operators, local functions, lambdas and anonymous methods bound to a local, delegates, classes, structs, interfaces, records, enums, properties, indexers, events, each declarator of a field declaration, each declarator of a top-level statement's local declaration (a `variable`, or a `constant` with `const`), a record's positional parameters (type and name: `int X`, public) | `public`/`private`/`protected`/`internal`, `file` → file_private, `protected internal`/`private protected` → restricted; none → public in an interface, private in a class/struct/record, internal in a namespace or at top level (the language defaults); none recorded for an explicit interface implementation, a destructor, a static constructor or a local function | `abstract`, `async`, `const`, `extern`, `sealed`, `static`, `override`, `virtual`, `readonly`, `unsafe` | enum members, accessor bodies, `var` types. An extension method's `this` parameter is the receiver; `params` is variadic; `ref`/`out`/`in` stay in the signature only |
| PHP | functions, methods (Laravel's anonymous migration `up`/`down` included), classes, interfaces, traits, enums, each element of a property declaration, promoted constructor parameters | `public`/`protected`/`private` (`private(set)` reads as its first word); none → public for a method or property (the language default); functions and types have none | `abstract`, `final`, `static`, `readonly` | closures assigned to a variable, enum cases, class constants, `@template` generics. A type the syntax leaves out comes from the PHPDoc block right above (`@param T $name`, `@return T`) as `doc`; a written type always wins. `...$x` is variadic; `&$x` stays in the signature only |
| C++ | function and method definitions and prototypes (out-of-line `Class::method` included), classes, structs, unions, enums, `using` aliases, `typedef`s, each declarator of a variable or field declaration; a templated one keeps its `template <…>` | the access label in force in the class body; none → private in a `class`, public in a `struct`/`union` (the language defaults); none recorded outside a class (C++ has linkage there) or for an out-of-line definition (its access is the declaration's) | `virtual`, `static`, `extern`, `inline`, `constexpr` → const, `override`, `final`, `= 0` → abstract | enumerators, unnamed lambdas (one bound to a name has the binding up to its body and its parameters), `auto` deduction (an `auto` return without `-> T` stays `auto`). A type is everything the declaration writes but the name (`const char*`, `int&`); C `...` is a variadic parameter with no name or type |
| Lua | `function` declarations (`local`, dotted, `T:m`), functions assigned to a name or field, functions in a module table's fields | none: Lua has no visibility syntax (`local` is scope, not access) | — (Lua has none) | classes, fields and variables (no declaration header), `@generic`, `@class`/`@field`. Lua writes no types: every type comes from the LuaLS `---` lines right above (`@param name type`, `@return type`, several `@return`s joined as one multiple return) as `doc`. `function T:m()` has the implicit `self` receiver; `...` is variadic |
| Bash | functions (`function f()` and `f()`), file-level variables (bare or under `readonly`/`export`/`declare`/`typeset`/`local`) | none: Bash has no access control (`export` passes a variable to child processes) | `readonly`, or a `-r` flag of `declare`/`typeset`, → readonly | parameters (a shell function declares none: it reads `$1`, `$@`, so they are recorded as unknown), types (Bash has none), a variable's value |
| PowerShell | functions and filters (header up to the body, inline parameter list included), file-level variables (the assignment target as written: `$Global:Limit`, `[int]$Max`), classes and enums (the header: `class Animal : Base`), class properties (without the value: `hidden static [int] $Count`), class methods and constructors (the header; a `[type]` before the name is the return type), enum members (`Green = 2`) | none: PowerShell functions have no access modifiers (`Export-ModuleMember` is a runtime call) | `static` on a class property or method | parameters come from the inline list or the body's `param()` block; a `[type]` literal is the type, other attributes (`[Parameter(Mandatory)]`, validators) are not. A function with neither form has unknown parameters (it can read `$args`). A function's return type (`[OutputType()]` is advisory); `hidden` on a class member |
| Go | `func`, methods, interface methods, `type` (struct, interface, defined type, alias), struct fields, package-level `const`/`var` (a `function` for `var f = func…`) | an upper-case first letter → public, otherwise package (the exported-name rule) | — (Go has none) | function literals. A result list is one return type as written: `(n int, err error)` |
| C | function definitions, prototypes, function-like macros | none: C has no access control (`static` is linkage) | `static`, `extern`, `inline` | types, variables and object-like macros (no header recorded). A type is everything the declaration writes but the name (`const char *`); `f(void)` declares no parameters; `...` is variadic; a macro parameter has no type |
| Objective-C | the C functions above, plus methods (declared and defined) | none: Objective-C has no access keyword on a method | `+` → static | the implicit `id` return of a method without a written `(Type)`. One parameter per selector keyword, named after its argument and typed by its `(Type)`; a trailing `, ...` is variadic |
| Swift | `func` (free, member, protocol requirement), `init`, `deinit`, `subscript` | the written keyword: `public`, `internal`, `fileprivate`, `private`; `open` → public plus the `open` modifier; no keyword records none | `async`, `static`/`class` → static, `override`, `final`, `open` | types, properties, enum cases, the default `internal`. A parameter is named by its internal name (`to limit` → `limit`, `_` → none); `T...` is variadic; a default is kept; the return type is the type after `->`, as written |
| GDScript | `func` (methods and `static func`), `_init`, lambdas bound to a name, `signal` declarations, the script class (its header: `class_name X extends Y`) | none: GDScript has no access keyword (`_name` is a convention) | `static`; a `func` without a body → abstract | inferred types (`:=`). A parameter's type is the written `: T`; `...args` is variadic; a default is kept; the return type is the type after `->`. Parameters are also `Variable` symbols of their function |

A Rust receiver is stored with the type it stands for: `&mut self` is `&mut Self`; a Go receiver keeps its declared type (`*Stack[T]`). `a, b int` is two `int` parameters.
A destructuring or `_` parameter keeps its type but has no name.

Without such details (every language but those above), the index has no:

- visibility (`pub`, `private`, `protected`, `internal`);
- modifiers: `static`, `abstract`, `final`/`sealed`, `virtual`/`override`, `async`, `readonly`;
- parameter names and types, return types, or full signatures;
- generic type parameters and their constraints.

An `overrides` relation (which method overrides which, D8) exists for Rust
`impl Trait for T` methods, Java `@Override` methods, Kotlin `override fun`,
C#, TypeScript and C++ `override` methods, Python `typing.override`
methods, PHP `#[\Override]` methods, and Kotlin `override val`/`var`, C# `override` properties,
indexers and events and TypeScript `override` fields only. No language
records variable or field types.

Because of this, where details are missing:

- a `private` method and a `public` method look the same;
- an abstract class is a plain `class`;
- `override` is not linked to the method it overrides (except Rust, Java,
  Kotlin, C#, TypeScript, Python, C++ and PHP methods, above);
- overloads are separate rows with the same name and parent, with no
  signature to tell them apart.

Persisting these as structured symbol metadata needs a shared-model/schema
design, not necessarily new kind variants. Tools can already read signatures
and modifiers from source snippets without persisting them. A cross-cutting
contract/schema change needs an issue first (`CONTRIBUTING.md`, "Changing the `LanguageParser`
trait, the SQLite schema, or an already-published MCP tool signature").

## Coverage score

Each language gets two scores: one for the constructs it indexes, one for
the features that work on it. Every applicable check counts: ✅ is 1,
⚠️ is 0.5, ❌ is 0. Checks marked — or `[?]` are left out.

The construct score compares a language with its own checklist, not the
whole language specification. Do not rank languages by it: their constructs
and denominators differ. The feature score uses ten common checks, but
measures these fixtures and known limits, not general tool accuracy. Scores
round to the nearest whole percent, with halves rounded up.

| Language | Constructs | Checks | Features | Checks | Unverified |
|---|--:|--:|--:|--:|--:|
| Rust | 98% | 26 | 90% | 10 | 0 |
| Python | 98% | 30 | 95% | 10 | 0 |
| JS/TS | 91% | 35 | 100% | 10 | 1 |
| Java | 87% | 27 | 85% | 10 | 0 |
| Kotlin | 83% | 35 | 85% | 10 | 0 |
| C# | 91% | 34 | 90% | 10 | 0 |
| C++ | 89% | 28 | 70% | 10 | 0 |
| Go | 78% | 18 | 90% | 10 | 0 |
| PHP | 88% | 30 | 95% | 10 | 0 |
| Lua | 93% | 14 | 80% | 10 | 0 |
| Bash | 88% | 8 | 80% | 10 | 0 |
| PowerShell | 81% | 18 | 70% | 10 | 0 |

## Language by language

The [checklists](#checklist-by-language) are the canonical per-language
comparison: they define scored checks and explain partial results. The syntax
tables map source forms to grammar nodes. A ✅ confirms the stated forms, not
every possible use of a construct or complete semantic analysis.

| Cause | Meaning | What fixing it takes |
|---|---|---|
| Not implemented | Missing extraction or normalization, with no written decision to omit it | A parser change |
| By design | A cited, explicit scope or mapping decision | Revisit that decision |
| Model limit | The shared persisted model cannot represent the information | Shared-model/schema design and an issue first |
| Grammar | The grammar rejects or misreads code independently known to be valid | A grammar fix or parser recovery |
| Bug | Incorrect output, rather than absence alone | A parser fix with regression coverage |

### Implementation inventory

All paths below are relative to `crates/`. Grammar versions are the requirements
in each crate's `Cargo.toml`, also checked against `Cargo.lock`. Parser lines
count Rust source under `src/`, excluding `src/libraries/`. Test counts are
actual `#[test]` declarations in `src/` and direct `tests/*.rs` files,
including ignored tests. Fixture code, text inside strings and macro-generated
tests are excluded; these counts do not claim that tests passed. Corpus counts
include only `tests/corpus/project/`, excluding malformed inputs,
snapshots and metadata. They were recounted for this review.

| Language / crate | Grammar requirement | Id; extensions | Parser lines |
|---|---|---|--:|
| Rust / [`mct-lang-rust`](../../../crates/mct-lang-rust) | tree-sitter-rust 0.24.2 | `rust`; .rs | 1141 |
| Python / [`mct-lang-python`](../../../crates/mct-lang-python) | tree-sitter-python 0.25.0 | `python`; .py, .pyi | 701 |
| JS/TS / [`mct-lang-js-ts`](../../../crates/mct-lang-js-ts) | tree-sitter-javascript 0.25.0, tree-sitter-typescript 0.23.2 | `javascript_typescript`; .js, .jsx, .mjs, .cjs, .ts, .mts, .cts, .tsx, .astro, .vue | 1064 |
| Java / [`mct-lang-java`](../../../crates/mct-lang-java) | tree-sitter-java 0.23.5 | `java`; .java | 401 |
| Kotlin / [`mct-lang-kotlin`](../../../crates/mct-lang-kotlin) | tree-sitter-kotlin-ng 1.1.0 | `kotlin`; .kt, .kts | 539 |
| C# / [`mct-lang-csharp`](../../../crates/mct-lang-csharp) | tree-sitter-c-sharp 0.25.1 | `csharp`; .cs | 591 |
| C++ / [`mct-lang-cpp`](../../../crates/mct-lang-cpp) | tree-sitter-cpp 0.23.4 | `cpp`; .cpp, .cc, .cxx, .hpp, .hh, .h | 693 |
| Go / [`mct-lang-go`](../../../crates/mct-lang-go) | tree-sitter-go 0.25.0 | `go`; .go | 458 |
| PHP / [`mct-lang-php`](../../../crates/mct-lang-php) | tree-sitter-php 0.24.2 | `php`; .php | 854 |
| Lua / [`mct-lang-lua`](../../../crates/mct-lang-lua) | tree-sitter-lua 0.5.0 | `lua`; .lua | 484 |
| Bash / [`mct-lang-bash`](../../../crates/mct-lang-bash) | tree-sitter-bash 0.25.1 | `bash`; .sh, .bash | 471 |
| PowerShell / [`mct-lang-powershell`](../../../crates/mct-lang-powershell) | tree-sitter-powershell 0.26.6, patched | `powershell`; .ps1, .psm1 | 500 |
| GDScript / [`mct-lang-gdscript`](../../../crates/mct-lang-gdscript) | tree-sitter-gdscript 6.1.0 | `gdscript`; .gd, .godot, .tscn, .tres | 1549 |
| HTML / [`mct-lang-html`](../../../crates/mct-lang-html) | tree-sitter-html 0.23.2 | `html`; .html, .htm | 412 |
| CSS / [`mct-lang-css`](../../../crates/mct-lang-css) | tree-sitter-css 0.25.0 | `css`; .css | 1041 |
| XML / [`mct-lang-xml`](../../../crates/mct-lang-xml) | tree-sitter-xml 0.7.0 | `xml`; .xml | 233 |
| XAML / [`mct-lang-xaml`](../../../crates/mct-lang-xaml) | tree-sitter-xml 0.7.0 | `xaml`; .xaml | 410 |
| Markdown / [`mct-lang-md`](../../../crates/mct-lang-md) | tree-sitter-md 0.5.3 | `markdown`; .md | 721 |

### Verification inventory

Tests are **parse / corpus / index integration / other**, where other includes
unit tests and all remaining integration files. Every listed crate has its own
`fuzz/fuzz_targets/parse_<suffix>.rs` (JS/TS uses `parse_js_ts.rs`, Markdown
`parse_md.rs`) and appears in the [CI fuzz-smoke matrix](../../../.github/workflows/ci.yml).
This verifies wiring, not a new fuzz campaign. Library folders below contain
**test-only regression modules** behind `#[cfg(test)]`; they are not production
framework adapters. See [library support](../../01-architecture/library-support.md).

| Language | Tests: parse / corpus / index / other | Ignored | Corpus: files / lines | Test-only libraries |
|---|---|--:|---|---|
| Rust | 23 / 7 / 9 / 26 (src/lib.rs: 3, tests/dead_code.rs: 4, tests/depgraph.rs: 3, tests/tokens.rs: 16) | 1 | 6 / 2,179 | — |
| Python | 9 / 8 / 8 / 28 (src/libraries/django/mod.rs: 1, src/libraries/flask/mod.rs: 1, tests/depgraph.rs: 2, tests/tokens.rs: 24) | 0 | 15 / 2,765 | flask, django |
| JS/TS | 10 / 12 / 8 / 5 (src/libraries/react/mod.rs: 3, tests/depgraph.rs: 2) | 0 | 7 / 2,193 | react |
| Java | 11 / 11 / 4 / 3 (tests/depgraph.rs: 3) | 1 | 6 / 1,989 | — |
| Kotlin | 13 / 13 / 9 / 4 (tests/depgraph.rs: 2, tests/scanner_eof.rs: 2) | 1 | 5 / 1,527 | — |
| C# | 7 / 10 / 4 / 4 (tests/depgraph.rs: 4) | 0 | 6 / 2,048 | — |
| C++ | 6 / 9 / 4 / 2 (tests/depgraph.rs: 2) | 0 | 5 / 1,568 | — |
| Go | 8 / 11 / 5 / 4 (tests/depgraph.rs: 4) | 0 | 7 / 3,002 | — |
| PHP | 13 / 10 / 5 / 3 (tests/depgraph.rs: 3) | 0 | 6 / 2,463 | — |
| Lua | 11 / 9 / 4 / 2 (tests/depgraph.rs: 2) | 0 | 5 / 1,525 | — |
| Bash | 10 / 9 / 5 / 3 (tests/depgraph.rs: 3) | 1 | 5 / 1,539 | — |
| PowerShell | 10 / 8 / 5 / 2 (tests/depgraph.rs: 2) | 0 | 5 / 1,515 | — |
| GDScript | 2 / 11 / 7 / 55 (tests/declarations.rs: 18, tests/depgraph.rs: 4, tests/global_receivers.rs: 5, tests/project.rs: 4, tests/relations.rs: 18, tests/resources.rs: 6) | 0 | 9 / 2,278 | — |
| HTML | 14 / 9 / 7 / 2 (tests/depgraph.rs: 2) | 0 | 5 / 1,563 | — |
| CSS | 40 / 8 / 6 / 13 (src/lib.rs: 7, src/libraries/bootstrap/mod.rs: 1, src/libraries/tailwind/mod.rs: 3, tests/depgraph.rs: 2) | 0 | 12 / 3,240 | bootstrap, tailwind |
| XML | 9 / 10 / 6 / 0 (none) | 0 | 6 / 2,037 | — |
| XAML | 11 / 10 / 5 / 2 (tests/depgraph.rs: 2) | 0 | 6 / 1,860 | — |
| Markdown | 54 / 10 / 32 / 28 (tests/literals.rs: 4, tests/note_graph.rs: 24) | 0 | 6 / 1,825 | — |

### Area scores

Derived from the applicable checklist items with the same weights as the overall
score; unknown checks are excluded. Counts and unknowns remain in the checklists.

| Language | Functions | Types / OOP | Data | Relations | Search | Quality | Structure |
|---|--:|--:|--:|--:|--:|--:|--:|
| Rust | 100% | 100% | 100% | 90% | 80% | 100% | 100% |
| Python | 100% | 100% | 90% | 100% | 100% | 100% | 83% |
| JS/TS | 85% | 90% | 92% | 100% | 100% | 100% | 100% |
| Java | 80% | 95% | 50% | 100% | 100% | 75% | 67% |
| Kotlin | 83% | 92% | 58% | 88% | 100% | 100% | 50% |
| C# | 100% | 100% | 60% | 88% | 90% | 75% | 100% |
| C++ | 100% | 94% | 67% | 90% | 80% | 75% | 50% |
| Go | 83% | 90% | 60% | 80% | 90% | 100% | 83% |
| PHP | 93% | 89% | 67% | 100% | 100% | 100% | 83% |
| Lua | 100% | 100% | 75% | 100% | 80% | 75% | 83% |
| Bash | 100% | 100% | 67% | 100% | 100% | 100% | 33% |
| PowerShell | 90% | 100% | 50% | 80% | 80% | 100% | 33% |

### Rust

#### Syntax it recognizes

| Source | Grammar node | Indexed as |
|---|---|---|
| `fn f()` at top level or in `mod` | `function_item` | `function`, no parent |
| `fn` inside `impl T` / `impl Tr for T` | `function_item` | `method`, parent `T` (generic arguments kept) |
| `fn` inside `trait`, with or without body | `function_item`, `function_signature_item` | `method`, parent the trait |
| `struct`, unit struct, `union` | `struct_item`, `union_item` | `struct`; fields as `field` (tuple fields `0`, `1`) |
| `enum` | `enum_item` | `enum`; variants as `constant` owned by the enum |
| `macro_rules!` | `macro_definition` | `function` |
| `let` and parameter bindings | `let_declaration`, `parameter` | `variable` owned by the function; `let name = |..| ..` is a `function` |
| `trait` | `trait_item` | `trait` |
| `type X = …`, associated `type` | `type_item`, `associated_type` | `type_alias`, parent the impl type |
| `const`, `static` | `const_item`, `static_item` | `constant`, `variable`; like a type, owned by the function it is declared in |
| `mod m { … }`, `mod m;` | `mod_item` | `module` |
| `use a::{b, c as d}` | `use_declaration`, `use_list`, `scoped_use_list`, `use_as_clause` | `imports` per name |
| `f()`, `a::f()`, `x.m()`, `f::<T>()` | `call_expression`, `scoped_identifier`, `field_expression`, `generic_function` | `calls` |
| `impl Tr for T` | `impl_item` | `implements Tr`, owned by `T` when the file declares one struct, union or enum `T`, else by the file module; its associated types count as used |
| `trait B: A` | `trait_item` | `extends A` |
| `#[derive(Clone)]`, other non-compiler attributes | `attribute_item` | `references` to the item or derive named; a bare built-in attribute of the Rust reference (`#[ignore]`, `#[should_panic]`, `#[track_caller]`, `#[non_exhaustive]`…) is none, since an imported macro can't share its name (E0659) |
| a same-file free function used as a value, or inside a macro | `identifier`, `token_tree` | `references` |
| a `let` closure used as a value later in the same function (`.filter(eligible)`) | `identifier` | `references` |
| a type in a parameter, return type, field, `let`/`const`/`static` annotation, type alias, generic argument, cast or struct literal | `type_identifier`, `scoped_type_identifier` | `references`; the item's own type parameters and `Self` are skipped |
| the type a path goes through (`Dimension::Kind`, `Assessor::new()`) | `scoped_identifier` | `references` to the capitalized qualifier, besides the last segment |
| a same-file unit struct used as a value (`&Broken`) | `identifier` | `references` |
| a constant or static read or written (`MAX`, `COUNT += 1`, `[u8; MAX]`, a `MAX =>` arm, `let ZERO = x` after `const ZERO: () = ()`) | `identifier` | `references`, pinned to this file when it declares the name; in a macro's arguments only a name this file declares or imports, or a path (`limits::MAX`) |
| an imported function or unit type used as a value (`.filter(eligible)`) | `identifier` | `references` |
| a bound, default or predicate of `<T: Tr = D>` and `where T: Tr` | `type_parameters`, `where_clause` | `references` from the item, or from the file module for an `impl` |
| `<T as Tr>::f()` | `qualified_type` | `calls f` qualified by `Tr`, and `references` to both |
| `use m::*`, `use m::{self}` | `use_wildcard`, `self` | `imports m`; none for `use super::*` |
| a name behind `use m::T as U` | any of the above | the relation names `T` |
| `safe fn` in an `extern` block, `S { q, .. } = w`, `let G::<u8> { a } = g`, `#[cfg(x)]` on a field of a struct pattern | none: the grammar rejects them | read after masking (`src/repair.rs`) |
| `m::f(..)` and `x.f(..)` inside a macro's arguments (`vec![format::hits(..)]`) | `token_tree` | `references`; a `m::` path keeps its module/qualifier evidence, and `x.f(..)` the receiver evidence of a method call outside a macro: `self.f(..)` is qualified by the impl type, any other receiver is a member call (never resolved by a unique name) |
| a macro invoked through a path (`mct_corpus::standard_tests!`), or a same-file macro invoked inside another macro's arguments | `macro_invocation`, `token_tree` | `calls` |
| harness attributes such as `#[test]` / `#[tokio::test]` | `attribute_item` | a self-`references` relation to the following function |
| a bare call to an imported function inside a macro's arguments (`println!("{}", helper(x))`) | `token_tree` | `calls` |
| string literals | `string_literal`, `raw_string_literal` | literals for exact-text search |
| a prelude name (`Ok`, `Some`, `String`, `Box`, `Debug`, `Default`…) or a name imported from `std`/`core`/`alloc` where that `use` reaches (its own block, module or file), including a bare call inside a macro's arguments | any of the above | marked `external` only when the file declares no item of that name, no non-`std` `use` of it reaches the site, no lowercase local shadows it, and no glob that could bring it in reaches the site. An enum variant is not a bare name (`Level::Debug` doesn't shadow the `Debug` derive) unless a glob over its enum reaches the site. A glob over an enum declared in the file and a `use super::*` in a top-level inline `mod` are otherwise transparent |
| a bare name a `use` of another crate brings in (`use serde::Serialize` then `#[derive(Serialize)]`, `Serialize` in a type, `helper()`) | any of the above | the crate as module evidence (`serde`), so a same-named item of this repository outside `serde/` is never the target; a crate of this repository is found by its directory (`mct_core` in `crates/mct-core/`). Only an import whose block reaches the site counts, and all of them must name one crate. None for a `crate::`/`self::`/`super::` path, an alias, a name the file declares or binds, a path from a module of the file (`mod support; use support::X`), or any import in a test, example, bench, binary or build script (they may import their own package by a name no path spells) |
| the trait of `impl Tr<..> for T` / `impl m::Tr for T` / a supertrait bound | `impl_item`, `trait_bounds` | `implements`/`extends` the trait's last segment without generic arguments (`From`, `Display`), with `kind = trait` unless external |

#### Why the gaps exist

| Gap | Cause | Detail |
|---|---|---|
| `implements` of a type declared in another file is owned by the file module | Model limit | the parser sees one file, and a relation's owner must be a symbol of that file |
| A call to a function of another file inside a macro that is not imported or is reached through a field or path (`x.f()`) | By design | the traversal comment limits macro identifiers to imported names and same-file free functions; other forms are `references`, to avoid mistaking fields and paths for calls |
| Visibility, generics, signatures | Model limit | see [What the index can hold](#what-the-index-can-hold) |
| A bare prelude name under a glob whose source is another file (`use super::*` in a file module, `use other::*`) is not marked `external`, and resolves to a same-named item elsewhere when there is only one | By design (parser) + model limit (index) | the parser can't see what the glob brings in, so it proves nothing; the index then reports a unique name match as `resolved`. On this repository: 14 `String` references in `mct-index/src/reviews/tests.rs` and `mct-cli/src/web/tests/group_invariants.rs` resolve to `LiteralCategory::String`. Fixing it needs "resolved by name" to be told apart from "resolved by evidence" in the index |
| `u64::from(x)` (also `try_from`, `into`, `try_into`) on an unshadowed primitive is ambiguous, even with one candidate | By design | core's blanket impls (`impl<T> From<T> for T`) always implement the conversion for the primitive too, so a repository `impl From<Id> for u64` is never the only target; the argument's type would decide, and the parser does not prove it |
| `m::Type::f()` where `m` is an inline `mod` of the same file is `unresolved` | Model limit | an item declared in an inline `mod` has the module as its parent (`m::f()`, `m::Type` and `m::n::f()` resolve through that `module = m` evidence), but a method's parent is its type, so a path through the module and then the type finds no candidate (a missed edge, never a wrong one) |
| The prelude list is the 2021 edition's | By design | `TryFrom`, `TryInto` and `FromIterator` are not in the 2015/2018 prelude; a crate on those editions that defines one of them is still read correctly, because a declared or imported name is never external |

### Python

#### Syntax it recognizes

| Source | Grammar node | Indexed as |
|---|---|---|
| `def` / `async def` at top level | `function_definition` | `function` |
| `def` in a class | `function_definition` | `method`, parent the class |
| `@property` (or `@cached_property`) `def x`, then `@x.setter` / `@x.deleter` / `@x.getter` `def x` | `decorated_definition` | one `field` `x` of the class with the getter's `def` as signature, spanning every accessor and owning their calls; an accessor decorator references nothing. `@x.setter` of a property the class does not declare (an inherited one) stays a `method` |
| `def` inside a function or method | `function_definition` | `function`, parent the enclosing function or method |
| `class C(A, B)` | `class_definition` | `class`; `extends` per base |
| decorated `def`/`class` | `decorated_definition` | the symbol, plus `references` to each decorator |
| `type X = …` (PEP 695) | `type_alias_statement` | `type_alias` |
| `import a.b`, `from .x import y as z` | `import_statement`, `import_from_statement`, `aliased_import`, `relative_import` | `imports` for the module and each name |
| `f()`, `obj.m()` | `call`, `attribute` | `calls` |
| a bare builtin (`open()`, `len()`, `class E(Exception)`, `@property`) | `call`, `identifier` | marked `external` only when nothing in the file binds the name — no `def`, `class`, import, parameter, assignment, loop, `with`/`except`/walrus/`match` target, `global` or `type` of it — and the file has no `from m import *`, `globals()`, `exec`, `vars()` or `sys.modules`. The list is CPython 3.14's `builtins` without `site`'s names |
| a call to an imported name (`from app.util import parse; parse()`, `import app.legacy as lg; lg.parse()`, `import app.util; app.util.parse()`) | `import_from_statement`, `import_statement`, `call` | carries the module as evidence (`util`, `legacy`): only a definition under a path component of that name can be the target, so a third-party module never resolves to a repo function. Not applied when anything else in the file binds the name, or the file is opaque (see the builtin row) |
| the receiver of `x.m()`, `self.attr.m()` | `call` + `attribute` `object` | qualified by the type the code states for `x`: `self.m()`/`cls.m()` when the class body defines `m`, a parameter annotated with a class, a local bound once to `T(…)` or `x: T = …`, `T.m()` on a class the file defines or imports, or `self.attr.m()` when the enclosing class annotates `attr` (`attr: T` in its body, `self.attr: T = …` in a method), defines no method or class `attr`, and nothing in the file states another type for an attribute of that name or sets attributes dynamically (`setattr`, `__dict__`, `vars`, `__setattr__`, `__getattr__`). A builtin container or `str` type (`opts: dict`, `rows = []`, `title: str`) makes the call external, as does a module-level name the file binds once, to a builtin literal, and no import can bind (`TABLE = {}`; `TABLE.items()`). Any other receiver is left to name resolution |
| a function or class used by name as a value: an argument (`safely(score, x)`, `key=rank`), a tuple, list, set or dict value element (`isinstance(e, (A, B))`), an assignment's right side (`model = BookRecord`) or a returned name (`return wrapper`) | `argument_list`, `keyword_argument`, `tuple`, `list`, `set`, `pair`, `assignment` `right`, `return_statement` | `references`, only when the name has the evidence a bare call to it gets (this file's `def`/`class`, an import, a builtin); a parameter, local or unbound name records nothing |
| a bare call to a `def`/`class` of the same file (`count()` → `def count`) | `call`, `identifier` | `calls`, kept to this file when only a `def`/`class` outside a class body binds the name |
| `MAX = 3`, `a, b = …`, `timeout: int = 30` at module level | `assignment` | `variable`; `constant` when annotated `Final`. The first binding of a name only; `_` and attribute or subscript targets are skipped. Signature is the name, or `name: annotation` |
| `currency = "EUR"`, `sku: str` in a class body | `assignment` | `field`, parent the class |
| `self.x = …`, `self.x: T = …` in a method | `assignment` + `attribute` on the method's receiver | `field` of the class at its first assignment, unless the class declares `x` (a class attribute or a method). Only the receiver counts (the first parameter, any name, not rebound, not in a `@staticmethod`) |
| string literals (f-strings too), not a docstring or other string statement | `string`, `string_content` | literals for exact-text search, one per fixed fragment between f-string holes, escapes resolved unless raw |
| `v.m()`, `@v.m` whose receiver class is not proven, `v` not the method's own `self` | `call`, `decorator` + `attribute` | rules out a `field` as the target ([ADR-036](../../01-architecture/adrs/036-not-field-relation-target.md)): `CONFIG.items()` never resolves to a `Page.items` field by name. `self.key(row)` may still reach a callable field `key` |
| a call, decorator or base class naming something the file neither imports nor binds (`helper()`, `@cached`, `class C(Base)`) | `call`, `decorator`, `argument_list` | carries this file as evidence, so a same-file definition wins. A name the file binds at class level only hides an import inside that class body |
| `from pkg.util import x` | `import_from_statement` | the `imports` row for `x` carries `util` as module evidence; `from . import x` carries none |
| `v.m()` on a local or a non-name value whose type the code doesn't state (`path.stat()`, `rows.index(x)`, `f().close()`) | `call`, `attribute` | `calls` that must be a method; a single method candidate stays `ambiguous`, so a builtin's method never resolves to a repo function |

#### Why the gaps exist

| Gap | Cause | Detail |
|---|---|---|
| A name used in a file with `from m import *` gets no evidence | By design | the star import could bind any name, so the call is left to name resolution (`library/cli.py` `int(…)` still matches a fixture variable named `int`) |
| A lambda that is not bound to one name (an argument, one of several targets, a local) | By design | it has no name a caller could use; `f = lambda …` at module level or in a class body is a `function` or `method` |
| A subclass of a project enum (`class Color(BaseEnum)`) stays a `class` | By design | only a base the file proves to be the standard `enum` module's counts; the parser does not follow a base class into another definition |
| A builtin is not `external` anywhere in a file that binds its name once, even in another function | By design | bindings are read file-wide, not per scope: it loses some `external` answers but never claims a wrong one |
| Two nested `def`s of one name in the same file are `ambiguous` | Model limit | the call is kept to the file, but `RelationTarget` can't name the enclosing function (`suite-resolution.json`, `report.py` `fmt`) |

### JS/TS

#### Syntax it recognizes

| Source | Grammar node | Indexed as |
|---|---|---|
| `function f`, generators | `function_declaration`, `generator_function_declaration` | `function`; inside a function or method body, with that function or method as parent |
| `const f = () => …`, `= function …` | `variable_declarator` + `arrow_function`/`function_expression` | `function`; inside a function or method body, with that function or method as parent |
| `class` / `abstract class` | `class_declaration`, `abstract_class_declaration` | `class` |
| class methods, `constructor` | `method_definition` | `method` |
| class `get x()` / `set x()` | `method_definition` with a `get`/`set` keyword under `class_body` | one `field` `x` of the class with the first accessor as signature, spanning every accessor of that name and owning their calls; a typed getter (`get repo(): Repo`) or setter parameter types the field for `this.repo.m()`. An object literal's accessor stays a `function` |
| class fields (`#private`, `static`) | `field_definition`, `public_field_definition` | `field`; an arrow-function value becomes `method` |
| constructor parameter properties (`constructor(private readonly store: Store)`) | `required_parameter`, `optional_parameter` with an `accessibility_modifier` or `readonly` | `field` of the class at the parameter, with its visibility and `readonly`; a plain parameter declares nothing |
| `interface` | `interface_declaration` | `interface`; its method signatures are `method`s and its property signatures `field`s |
| `declare function f(): void`, an overload no implementation follows | `function_signature` | `function`, one per name, with an `ambient-declaration` entry-point hint: its code is elsewhere |
| methods, `constructor` and accessors of a `declare class` | `method_signature` under `class_body` | as those of a class with bodies; overloads give the first one |
| `declare const X`, and `const`/`let`/`var` in `declare module` or `declare global` | `ambient_declaration`, `statement_block` | `constant` or `variable`, with no parent |
| `enum` | `enum_declaration` | `enum`; each member (`A`, `B = 2`, `'c-d' = 3`) a `field` of the enum, and a call in a member's value is from the enum |
| `type X = …` | `type_alias_declaration` | `type_alias` |
| module-level `const X = 1`, `let x`, `var y` (exported or not) | `lexical_declaration`, `variable_declaration` under `program` | `const` is `constant`, `let`/`var` `variable`, with no parent and the declaration without its value as signature; a function value stays `function`; a destructuring pattern and a `require(…)` binding (an import, as an ES `import` is) declare nothing |
| `namespace N {}` | `internal_module` | `module`; its functions keep no parent, and its `const`/`let`/`var` are `field`s of `N`, as `N.x` reads them |
| `extends`, `implements` | `extends_clause`, `implements_clause` | `extends`, `implements` |
| ES `import`, CommonJS `require` | `import_statement`, `named_imports`, `namespace_import`, `call_expression` | `imports`; each bound name (default, `* as ns`, `{ x }`) names the module its specifier ends in (`pkg` for `@scope/pkg`, `core` for `../core/index.ts`), so a same-named definition in another module never matches it |
| string and template literals, not a directive (`"use strict"`) or other string statement, nor a JSX `className` / `class` value | `string`, `template_string` (`string_fragment`, `escape_sequence`) | literals for exact-text search, one per run of fixed text between `${…}` holes, escapes resolved |
| `export`, `module.exports.x = …` | `export_statement`, `assignment_expression` | `references`; a function value becomes `function` |
| `f()`, `new X()` | `call_expression`, `new_expression`, `member_expression` | `calls` |
| a bare call `f()` or a same-file function used as a value, with no import or global evidence | `call_expression` `identifier` | targets this file when nothing around it binds `f` and the file declares `f` outside any type (a function, class or module-level binding), or when an enclosing local binds `f` and the file declares no `f` of its own (the local has no symbol, so the call stays unresolved instead of matching another file's `f`). A local shadowing a file-level `f` gives no evidence |
| `super(…)` in a class declaration | `call_expression` with a `super` function | `calls` the base the `extends` clause names (`Base`, `ns.Base`), with the same global and import evidence as `new Base()`; none for `extends mix(A)` or inside a class expression |
| `@sealed`, `@ns.track`, `@Component({…})` on a class, field, method or parameter | `decorator` | `calls sealed` / `track` / `Component`, as the decorator function is called with what it decorates; from the decorated class, field or method, and from the method for a parameter's |
| the receiver of `x.m()` | `call_expression` + `member_expression` `object` | qualified by `x`'s declared type: a TS annotation (`x: T`, `const x: T`), `= new T()`, `new T().m()`, a class field or parameter property (`this.f.m()`). `this.m()` is qualified by the enclosing class when its body declares `m` as a method, field or parameter property; otherwise it is left as before, since `m` may be inherited. A local without a proven type, a call result or any other expression is a member call: ambiguous even with one candidate, and only a `method` can be its target, so a function reached through a module object (`core.f()` on a loaded module) is unresolved. A name that is no local (a top-level object, an import) is left as before. A value typed by an interface (`cart: Cart`, `cart.total()`) reaches the interface's signature. A method of an ancestor the index records (up to 8 levels) is a candidate when neither the class nor a nearer ancestor declares that name ([ADR-037](../../01-architecture/adrs/037-inherited-member-candidates.md)). A bare call to a local (`onSaved()` on a destructured parameter) can only reach a function, and `this.m()` outside a class proves no field |
| a same-file function used as a value (`onclick: toggle`, `.map(card)`, `return wrapped`, `{ toggle }`) | `identifier`, `shorthand_property_identifier` | `references`; a parameter, pattern or non-function `let`/`const` of the same name in an enclosing function hides it, and a function's use of its own name is skipped |
| JSX `<Button />` | `jsx_opening_element`, `jsx_self_closing_element` | `references` (DOM tags excluded) |
| a TS type in an annotation, return type, alias value, generic argument or cast (`props: Props`, `useState<Problem>()`) | `type_identifier` | `references`, never to a field (a type annotation can't name a field or an enum member); the enclosing declarations' type parameters are skipped (their constraints are not walked) |
| `export default f({ … })` | `export_statement` value | the call and its arguments are walked like any expression |
| object literal methods | `method_definition` under `object` | `function` |
| `X.prototype.f = function () {}`, `this.f = () => {}` | `assignment_expression` | `method` of `X`, of the class, or of the capitalized function `this.f` is written in |
| `obj.f = function () {}`, `{ f: function () {} }` outside any function | `assignment_expression`, `pair` | `method` of `obj`, or of the variable the literal is assigned to. Inside a function they are callbacks: no symbol, and their calls stay with the function |
| `test("adds", () => {})`, `it("adds", () => {})` | `call_expression` | `function` `test adds` that owns the calls of its body and is a declared test; a template title keeps its `${…}` as written (`test adds ${n}`). Not when the file declares its own `test`, the title is neither a string nor a template (`it(name, …)`, `it("a" + b, …)`) or the callback is passed by name |
| an ECMAScript global (`Math.max()`, `JSON.parse()`, `parseInt()`, `new Map()`) | `call_expression`, `new_expression` | marked `external` only when nothing in the file binds the name — no declaration, import, parameter, pattern or assignment of it — and the file has no direct `eval` or `with`. Host globals (`window`, `document`, `process`, `console`) are not on the list |
| a call to an imported name (`import { f } from "./fmt"; f()`, `import f from "m"`, `import * as m from "./m"; m.f()`, `new X()`) | `import_statement`, `call_expression`, `new_expression` | carries the module as evidence: for a relative specifier its whole repository path without extension, or the directory of an `index` file (`shop/src/fmt`, `shop/src/legacy` for `./legacy/index.js`); for any other, its last segment (`left-pad`). A URL is `external`. `const { f } = require("./fmt")` and `const m = require("./fmt")` bind the same way. Only a definition under a path component of that name can be the target, so a package never resolves to a repo function, and a re-export through a barrel file is unresolved rather than wrong. Not applied when anything else in the file binds the name, or under `eval`/`with` |

#### Why the gaps exist

| Gap | Cause | Detail |
|---|---|---|
| Overload signatures | Not implemented | only the implementation is a `method_definition` |
| A global is not `external` anywhere in a file that binds its name once, even in another function | By design | bindings are read file-wide, not per scope: it loses some `external` answers but never claims a wrong one |
| `console.log()`, `document.querySelector()` and other host calls are not `external` | By design | the language does not guarantee host globals, and a project may define them |

### Java

#### Syntax it recognizes

| Source | Grammar node | Indexed as |
|---|---|---|
| `class`, `record` | `class_declaration`, `record_declaration` | `class` |
| record components (`record P(T a)`) | `formal_parameter` of `record_declaration` | `method` `a`, the implicit accessor, unless the body declares `a()` |
| `interface`, `@interface` | `interface_declaration`, `annotation_type_declaration` | `interface` |
| `enum` and its constants | `enum_declaration`, `enum_constant` | `enum`; constants as `field` |
| methods and constructors | `method_declaration`, `constructor_declaration` | `method`, one row per overload |
| fields | `field_declaration` | `field` |
| `extends`, `implements` | superclass / interfaces of `class_declaration`, `extends_interfaces` of `interface_declaration` | `extends`, `implements`; the target is a `class` for a class's `extends` and an `interface` otherwise, so a same-named constructor or method is never a candidate |
| `@Audited`, `@a.b.Audited(…)` on a type, method, constructor or field | `marker_annotation`, `annotation` in `modifiers` | `references Audited` from the annotated symbol, to an `interface` only (annotation types are indexed as interfaces). `@Override` stays unresolved: nothing in the repository declares it |
| string literals and text blocks (`"""…"""`) | `string_literal` (`string_fragment`, `multiline_string_fragment`, `escape_sequence`) | literals for exact-text search, escapes resolved, split at a string template's `\{…}` holes |
| `import a.b.C`, `import static`, `.*` | `import_declaration`, `scoped_identifier`, `asterisk` | `imports` (each emitted twice) |
| `m()`, `obj.m()`, `new X()` | `method_invocation`, `object_creation_expression` | `calls` |
| the target of `m()`, `obj.m()` | `method_invocation` | only a `method` can be its target: Java cannot invoke a field, so a same-named field is never a candidate |
| the receiver of `x.m()`, `T.m()` | `method_invocation` `object` | qualified by `x`'s declared type (parameter, local, field, `for`, resource, `catch`, pattern; `this.f`), or by `T` for a capitalized name that is no variable in scope (`Outer.Inner` too). Any other receiver — a call result, `var`, an untyped lambda parameter, a type variable — is a member call: ambiguous even with one candidate. A method of an ancestor the index records (`extends`/`implements`, up to 8 levels) is a candidate when neither the type nor a nearer ancestor declares a member of that name ([ADR-037](../../01-architecture/adrs/037-inherited-member-candidates.md)). Otherwise such a call is unresolved |

#### Why the gaps exist

| Gap | Cause | Detail |
|---|---|---|
| Anonymous-class methods | Bug | in a method or a field initializer, generic traversal assigns them to the enclosing class instead of an anonymous owner (waiting on the naming decision, see the phase 2–3 tracker) |
| Lambdas, annotations on parameters and locals | Not implemented | no arm for `lambda_expression`; only declaration `modifiers` are read for annotations |
| Separate file/type import evidence | By design | [push_type_import](../../../crates/mct-lang-java/src/lib.rs#L325) explicitly targets the declaring file module, alongside the imported symbol; repeated names alone are not a defect |
| Dead code only checks types | By design | methods are explicitly excluded in [dead_code.rs](../../../crates/mct-index/src/dead_code.rs#L7) |
| Maven/Gradle dependencies | By design | explicitly excluded in [Dependency detection](../../../internal/checklist.md#dependency-manifest-detection); the scope decision mentions Gradle's DSL |

### Kotlin

#### Syntax it recognizes

| Source | Grammar node | Indexed as |
|---|---|---|
| top-level `fun`, extension `fun T.f()` | `function_declaration` | `function`; an extension is `method` with parent `T` |
| `fun` in a class, object or interface | `function_declaration` | `method` |
| `class`, `interface`, `object` | `class_declaration`, `object_declaration` | `class` / `interface`; `object` as `class` |
| `val`/`var` property in a class | `property_declaration` | `field` |
| top-level `const val`, `val`/`var`, `val (a, b) = …`, `val T.p` | `property_declaration` | `constant` for `const`, else `variable` (each destructured name too), with no parent; an extension property is a `field` with parent `T`, as an extension `fun` is a method of `T` |
| `val f = { x: Int -> … }`, `val f = fun(…) { … }` outside a class body | `property_declaration` with a `lambda_literal` / `anonymous_function` value | `function`, top-level or owned by the enclosing function; it owns the lambda's calls |
| `typealias Ids = List<Long>` | `type_alias` | `type_alias` |
| `class C(val x: Int)` | `class_parameter` | `field` |
| `enum class` entries | `enum_entry` | `field` |
| `: Base()`, `: Iface`, `: p.Base<T>()` | `constructor_invocation`, `user_type` | `extends` to a `class` (with `()`); without `()`, `extends` to an `interface` from an interface, else `implements`. A qualified type names its last segment (`Base`, not `p`) |
| `@Audited`, `@a.b.Audited`, `@field:Inject(…)` on a class, function or property | `annotation` in `modifiers` | `references Audited` from the annotated symbol, to a `class` only |
| string and raw (`"""…"""`) literals | `string_literal`, `multiline_string_literal` (`string_content`, `escape_sequence`, `interpolation`) | literals for exact-text search, one per run of fixed text between templates, escapes resolved unless raw. A plain string's `$name` has no `interpolation` node (a `$` `string_content` before the name), and is read as one |
| `import a.b.c`, `import … as x` | `import` | `imports` (alias when present) |
| `f()`, `obj.m()` | `call_expression`, `navigation_expression` | `calls` |
| `: Base(4)`, `constructor(x: Int) : super(x)` | `constructor_invocation`, `constructor_delegation_call` | `calls Base` from the class, to a `class` only; `super(…)` only when the header names one supertype without `()`, and to `Any`, external, when it names none |
| parameter defaults, property initializers, `init { … }`, secondary constructor bodies | `primary_constructor`, `class_body` | their calls come from the class, as no constructor is a symbol; a member function owns its own body |
| the receiver of `x.m()` | `call_expression` + `navigation_expression` receiver | qualified by `x`'s declared type: a parameter or `val x: T` (`T?` and `List<T>` name `T` and `List`), `= T(…)` (a capitalized callee), `T(…).m()`, a class property or a `val`/`var` constructor property (`this.f.m()`). A capitalized name (`Money.of()`, an object or companion) is its own qualifier. `this.m()` is qualified by the enclosing class when its body declares `m`; otherwise it is left as before, since `m` may be inherited; inside a lambda `this` is not the class. A local without a proven type (`it`, a lambda or `for` variable, `val x = f()`), a call result, `this@Label` or any other expression is a member call: ambiguous even with one candidate. A lowercase name that is no local (a package, a top-level property) is left as before. A method of an ancestor the index records (up to 8 levels) is a candidate when neither the class nor a nearer ancestor declares that name ([ADR-037](../../01-architecture/adrs/037-inherited-member-candidates.md)); extension methods are not found |

#### Why the gaps exist

| Gap | Cause | Detail |
|---|---|---|
| Primary and secondary constructors | Model limit | a constructor `method` named after its class (as Java and C# record one) would be a second candidate for every bare `B(…)` call, which the parser can't tell from a function call: in the corpus, 53 resolved constructor calls would become ambiguous. Java (31) and C# (26) corpus calls already are. Telling a constructor from its class needs an index change first |
| A `typealias` used only as a type | Not implemented | a type in a declaration is no reference, so dead code can list the alias, as it can a class used only as a type |
| `object` as `class` | By design | explicit mapping in [crate docs](../../../crates/mct-lang-kotlin/src/lib.rs#L8) |
| `companion object` without a symbol | Not implemented | not documented as a decision; a companion's members get the outer class as parent |
| Anonymous object in a function | Not implemented | no class symbol; its named functions become parentless `function` rows |
| Infix and operator calls (`a + b`) | Not implemented | [crate docs](../../../crates/mct-lang-kotlin/src/lib.rs#L16) describe a known limit, not an explicit decision to omit them |
| One-line member without separator (`class A { fun f() {} }`) | Worked around | tree-sitter-kotlin-ng reports a missing separator; the parser reparses with a `;` in the blank before each such `}` and keeps the result only when it is clean ([`reparse_with_terminated_lines`](../../../crates/mct-lang-kotlin/src/lib.rs)) |
| Duplicate import names | Bug | path/stem or symbol import evidence can leave an extra external entry; not every import produces two rows |
| A file-level annotated `annotation class` or one-entry `enum class` (`@DslMarker annotation class D`, `@X enum class E { A }`) | Worked around | tree-sitter-kotlin-ng 1.1.0 parses `annotation`/`enum` there as an identifier of an annotated infix expression, with no syntax error. The parser reparses with those annotations blanked ([`reparse_annotated_soft_modifiers`](../../../crates/mct-lang-kotlin/src/lib.rs)), so the class is indexed from its modifier on; its own annotations give no relation |

### C#

#### Syntax it recognizes

| Source | Grammar node | Indexed as |
|---|---|---|
| `namespace N {}` / `namespace N;` | `namespace_declaration`, `file_scoped_namespace_declaration` | `module`; types get `N::` in their parent |
| `class`, `record` | `class_declaration`, `record_declaration` | `class`; `record struct` is `struct` |
| record positional parameters (`record P(int X)`) | `parameter` of a `record_declaration`'s `parameter_list` | `field` `X` (public, `int X` as signature), the generated property, unless the body declares a member `X`; a class or struct primary-constructor parameter is no member |
| `struct`, `interface`, `enum` | `struct_declaration`, `interface_declaration`, `enum_declaration` | `struct`, `interface`, `enum`; members as `constant` |
| `union U(A, B)`, `extension(T x) { … }` (C# 14 and 15) | `union_declaration`, `extension_declaration` | `struct`, its cases as type references; the receiver `x` as a `variable`, typing the calls of the block |
| methods, constructors, destructors, operators | `method_declaration`, `constructor_declaration`, `destructor_declaration`, `operator_declaration`, `conversion_operator_declaration` | `method` |
| fields, events | `field_declaration`, `event_field_declaration` | `field` |
| properties, indexers, event properties | `property_declaration`, `indexer_declaration`, `event_declaration` | `field` |
| local functions | `local_function_statement` | `function`, parented by the enclosing method or function when present |
| `Func<int, int> f = x => …;`, `Action f = delegate { … };` in a body | `local_declaration_statement` declarator with a `lambda_expression` / `anonymous_method_expression` value | `function`, no parent, like a local function; it owns the lambda's calls, so `f(2)` reaches it. A field holding a lambda stays a `field`; a lambda passed as an argument declares nothing |
| `delegate` | `delegate_declaration` | `type_alias` |
| `: Base, IFoo` | base list | `extends` / `implements` by the `IFoo` heuristic |
| plain, verbatim (`@"…"`), raw (`"""…"""`) and interpolated (`$"…"`, `$@"…"`, `$"""…"""`) strings | `string_literal`, `verbatim_string_literal`, `raw_string_literal`, `interpolated_string_expression` | literals for exact-text search, one per run of fixed text between `{…}` holes; escapes resolved in a plain or interpolated string, `""` one quote in a verbatim one, `{{` one brace in a non-raw interpolated one |
| `using N;`, `using static`, `using A = N.T;` | `using_directive` | `imports`; an alias imports its target path only, and a use of the alias in its file (`new A()`, `A.M()`) uses the target (external under `System`/`Microsoft`); a `global using` alias is not followed |
| `f()`, `a?.F()`, `new T()` | `invocation_expression`, `conditional_access_expression`, `object_creation_expression` | `calls`; a field is never the target of `new T()` |
| the receiver of `x.M()`, `x?.M()` | `member_access_expression` `expression`, `conditional_access_expression` `condition` | qualified by `x`'s declared type: a parameter, a typed local (`T?` and `List<T>` name `T` and `List`), `var x = new T()`, a `foreach`, pattern (`is T x`), `out` or `catch` variable, `new T().M()`, a field, a property or a primary constructor parameter (`this.f.M()` too). A predefined type (`string`) is its own qualifier, so no repository method is its target. A capitalized name that is no local or field (`Money.Of()`, a static class) is its own qualifier, and the call also `references` it with a `class` target (`static` is class-only), so a struct, delegate or BCL qualifier (`Sku.Parse()`, `Math.Max()`) stays unresolved. `this.M()` is qualified by the enclosing type when its body declares `M`; otherwise it is left as before, since `M` may be inherited. A lambda parameter, `var x = F()`, a call result or any other expression is a member call: ambiguous even with one candidate. `base.M()` and a lowercase name that is no local or field are left as before. A method of an ancestor the index records (up to 8 levels) is a candidate when neither the type nor a nearer ancestor declares that name ([ADR-037](../../01-architecture/adrs/037-inherited-member-candidates.md)); extension methods are not found |
| `[Attribute]` | `attribute` | `references XAttribute` |

#### Why the gaps exist

| Gap | Cause | Detail |
|---|---|---|
| Base list split by naming | By design | C# syntax does not separate base class from interfaces; the [documented heuristic](../../../crates/mct-lang-csharp/src/lib.rs#L748) uses the `IFoo` convention |
| A struct used as a qualifier (`Sku.Parse()`) gets an unresolved reference | Model limit | a target has one kind, and a capitalized qualifier is far more often a static class; a method named like the type (its constructor) must never be the target |
| `#if` conditions do not leave code out | By design | every branch is indexed; conditions only decide which overload a call can belong to. A branch that never parses, a call whose owner is not certain, or over 64 readings (or 8 MiB of them), fails the file and is reported. Members of a type with two split names have the first as parent. A method with an `#if` inside its parameter list is one symbol with the signature of the first branch |
| Type arguments of a method call or a base type, and the type of an array creation (`new T[3]`) | Not implemented | they give no reference, so dead-code output can list a type used only there |
| Unnamed lambdas | Not implemented | a lambda passed as an argument declares no symbol; its calls and locals belong to the enclosing member. Plain locals are `variable`s of their member |
| `.csproj`/NuGet dependencies | By design | explicitly excluded in [Dependency detection](../../../internal/checklist.md#dependency-manifest-detection) |

### C++

#### Syntax it recognizes

| Source | Grammar node | Indexed as |
|---|---|---|
| `namespace n {}` | `namespace_definition` | `module` |
| `class`, `struct`, `union` | `class_specifier`, `struct_specifier`, `union_specifier` | `class` / `struct` (`union` as `struct`) |
| free functions, templates | `function_definition`; recursion through `template_declaration` | `function` |
| member functions, out-of-line `A::m` | `function_definition`, `qualified_identifier` | `method`, parent `A` |
| constructors, destructors, `operator+` | `function_declarator` with `destructor_name`, `operator_name` | `method` |
| data members | `field_declaration` | `field` |
| global and namespace variables | `declaration` | `variable` |
| `enum`, `enum class` and their values | `enum_specifier` | `enum`; values as `constant` |
| `using X = …`, `typedef` | `alias_declaration`, `type_definition` | `type_alias` |
| string and raw (`R"(…)"`) literals | `string_literal`, `raw_string_literal` (`string_content`, `raw_string_content`, `escape_sequence`) | literals for exact-text search, escapes resolved unless raw; each piece of a concatenation (`"a" "b"`) is its own literal |
| `#include "x.h"`, `<vector>` | `preproc_include` | `imports` (path and stem) |
| `#define MAX 4`, `#define SQ(x) …` | `preproc_def`, `preproc_function_def` | `constant` and `function` (as Rust's `macro_rules!`), with no parent: the preprocessor knows no namespace or class. An include guard (`#ifndef X` then `#define X` with no value) is no symbol |
| base classes | `base_class_clause` | `extends` |
| `f()`, `a.m()`, `p->m()`, `ns::f()`, `T()` | `call_expression`, `field_expression`, `qualified_identifier` | `calls` |
| `new T(…)`, `new T`, `new ns::T{}`, `new T<U>(…)` | `new_expression` | `calls T`, like `T()`; `new std::T` is external; `new int[4]` names no constructor |
| `B() : A(1)`, `B() : ns::A<int>{2}`, `B(int) : B()` | `field_initializer` | `calls A` from the constructor when the initializer names a base of the class, and `calls B` when it names the class itself (a delegating constructor), restricted to a constructor declared in that class; `std::` bases are external. Any other name is a member and calls nothing. The bases come from the class definition in the same file |
| `std::f()`, `::std::f()`, `std::f<T>()`, `std::chrono::f()` | `call_expression`, `qualified_identifier`, `template_function` | `calls` named `f` (template arguments dropped), external: a program may not add declarations to namespace `std` ([namespace.std]). Not proven in a file that opens `namespace std` itself (a `std::hash` specialization), nor for a bare `f()` after `using namespace std;` |

#### Why the gaps exist

| Gap | Cause | Detail |
|---|---|---|
| Unnamed lambdas, locals | Not implemented | only a lambda bound to a plain name declares a symbol; an argument lambda (`std::sort(…, [](…) { … })`) or an immediately invoked one declares none, and locals are skipped |
| Base-constructor calls of an out-of-line constructor whose class is defined in another file | Model limit | the base initializer `: A(1)` is a `field_initializer` named like a member; the parser sees one file, so without the class definition (in a header) it can't tell a base from a member, and a relation can't carry "a base if the class has one" for the index to settle |
| A type declared in another file and used only in a declaration (`Widget w;`) | Model limit | a by-name match can't be limited to types, so an unpinned reference could reach a method or constructor named like the type; only a type of the same file is pinned (#440) |
| Header and source files are two rows | By design | [crate docs](../../../crates/mct-lang-cpp/src/lib.rs#L3) explicitly choose independent header/source rows and correlate matching names and parents |
| Some valid C++ is rejected | Grammar | tree-sitter-cpp 0.23.4, issue #82 |

### Go

#### Syntax it recognizes

| Source | Grammar node | Indexed as |
|---|---|---|
| `package p` | `package_clause` | a `module` named `p` |
| `func F()` | `function_declaration` | `function`, parent the package |
| `func (r *T) M()` | `method_declaration` | `method`, parent `T` (pointer and generic receivers unwrapped) |
| `type T struct` | `type_spec` | `struct` |
| `ID string` in a struct, `x, Y int` | `field_declaration` | `field` per name, parent the struct; signature `ID string` (no tag). An embedded field (`*Base`) is none: the struct `extends` its type |
| an embedded type: `Base`, `*Base`, `pkg.Base`, `List[T]` in a struct; `Reader`, `io.Writer` in an interface | `field_declaration` without a name, `type_elem` of one type | `extends` from the struct or interface; in an interface the target must be an `interface`. A bare name is qualified by the package, `pkg.T` through a standard package is external, through an unaliased repository import qualified by `pkg`, through an aliased one declared under the import path's last directory. A union or `~T` element is a type set and gives none |
| `Cart{…}`, `&Cart{…}`, `store.Basket{…}`, `Box[int]{…}` | `composite_literal` | `references` the type, with an embedded type's evidence; a slice, map or elided-type literal references nothing |
| package-level `const X = 1`, `const ( … )` | `const_declaration`, `const_spec` | `constant` per name, parent the package; signature `const X` or `const X T` |
| package-level `var x T`, `var ( … )` | `var_declaration`, `var_spec`, `var_spec_list` | `variable` per name, parent the package; signature `var x T`. A call in the value belongs to the file module. `_` and a `const`/`var` inside a function are none |
| `type I interface { M() }` | `type_spec` | `interface`; each method as `method` |
| `type A = B`, `type A int` | `type_alias`, `type_spec` | `type_alias` |
| interpreted and raw strings, not a struct field tag | `interpreted_string_literal`, `raw_string_literal` (`…_content`, `escape_sequence`) | literals for exact-text search, escapes resolved unless raw |
| `import "x"`, grouped imports | `import_declaration`, `import_spec_list`, `import_spec` | `imports` (path and stem), each naming a `module` only, never a same-named field or variable |
| `f()`, `pkg.F()`, `x.M()`, `F[T]()` | `call_expression`, `selector_expression`, `type_instantiation_expression` | `calls` |
| a bare `f()` | `call_expression` `function` `identifier` | qualified by this file's package (Go has no implicit receiver), unless `f` is a local of the enclosing function |
| `pkg.F()` | `selector_expression` `operand` `identifier` | qualified by `pkg` when an unaliased domain-rooted import's path ends in `pkg`, no alias binds `pkg` and nothing local declares it: code can name a package by its directory only if its `package` clause uses that name. Through an aliased domain-rooted import (`db "…/database"`), and when nothing local declares `db`, `F` must be declared under the path's last directory (`database/`), whatever its `package` clause says; a blank or dot import binds no name |
| the receiver of `x.M()` | `call_expression` + `selector_expression` `operand` | qualified by `x`'s declared named type: the method receiver, a parameter, `var x T`, `x := T{…}`, `x := &T{…}`, `x := new(T)`, a package-level `var` (`*T`, `Stack[T]` and `pkg.T` name `T`, `Stack` and `T`), `T{…}.M()`, `x.(T).M()`, or a field of a struct this file declares (`s.repo.M()`). A declared type without a name (`interface{ … }`, a slice, a variadic parameter) makes a member call: ambiguous even with one candidate. So does a struct this file declares with an embedded field and without a method `M` in this file, since `M` may be promoted. Where the syntax does not state the type of a value (`x := f()`, a `range` variable, a multi-value assignment, a call result, an index expression, a field of a struct declared in another file) the target must be a method, never a package-level name or a field; a name nothing declares (an imported package) is left to the `pkg.F()` row, else to name resolution, and a unique name is reported as `name` evidence. A promoted method on a struct declared in another file is not found through the qualifier, so such a call is unresolved |

#### Why the gaps exist

| Gap | Cause | Detail |
|---|---|---|
| Implicit interface satisfaction | By design | explicitly deferred pending type resolution in [Go crate docs](../../../crates/mct-lang-go/src/lib.rs#L3) and [open decision 3](../../../internal/checklist.md#open-decisions) |
| Conversions and types of unknown packages as uses | Not implemented | a conversion `T(x)` appears as a call; a declared type of a package no import binds (`var c x.Conn`) gives no relation. A type of an aliased import (`var c db.Conn` with `db "…/database"`) references a type under `database/` |
| Closures inside a function, locals | Not implemented | only a package-level `var f = func…` is a symbol; no arm for short variable declarations |

### PHP

#### Syntax it recognizes

| Source | Grammar node | Indexed as |
|---|---|---|
| `function f()` | `function_definition` | `function` |
| `class`, `interface`, `trait`, `enum` | `class_declaration`, `interface_declaration`, `trait_declaration`, `enum_declaration` | `class`, `interface`, `trait`, `enum` |
| methods, `__construct` | `method_declaration` | `method` |
| properties, promoted constructor parameters | `property_declaration`, `property_promotion_parameter` | `field` |
| `const` top-level and in types | `const_declaration` | `constant` |
| `case` in an enum | `enum_case` | `field` |
| `$f = function () {}`, `fn() =>` | `assignment_expression` | `function` |
| `$x = …` at file scope, first in the file | `assignment_expression` | `variable` (`x`, no parent) |
| `extends`, `implements`, `use Trait;` | `base_clause`, `class_interface_clause`, `use_declaration` | `extends`, `implements` |
| `use A\B;` | `namespace_use_declaration` | one `imports` per clause, named after the imported class (an alias is not used), with its namespace as evidence |
| single-quoted, double-quoted, heredoc and nowdoc strings | `string`, `encapsed_string`, `heredoc_body`, `nowdoc_body` (`string_content`, `nowdoc_string`, `escape_sequence`) | literals for exact-text search, one per run of fixed text between `$x`, `$a->b`, `$a[i]` and `{…}` interpolations; escape nodes resolved, other backslashes kept |
| `require`/`include` with a literal path | `binary_expression`, function call | `imports` (path and stem) |
| `f()`, `$o->m()`, `A::m()`, `new X()` | `function_call_expression`, `member_call_expression`, `scoped_call_expression`, `object_creation_expression` | `calls` (static calls qualified by their class and namespace) |
| a call to a listed global core function: `\strlen()`, or a bare `strlen()` in a file with no namespace and no `use function` of it | `function_call_expression` | `calls`, external, assuming core functions are enabled. The list (`src/builtins.rs`) excludes optional extensions, including Filter and, on PHP 7, Hash and JSON. PHP 8's `disable_functions` can remove a core function and allow its redefinition; runtime configuration is not known to the parser. A bare call inside a namespace or a name declared in the same file is not marked external. |
| type hints, `catch`, `instanceof`, `X::class`, `X::CONST` | `named_type`, `binary_expression`, `class_constant_access_expression`, `scoped_property_access_expression` | `references` to the class |
| `X::CONST`, `Status::Case`, `X::$prop`, `LIMIT`, `\App\LIMIT` | `class_constant_access_expression`, `scoped_property_access_expression`, `name`, `qualified_name` | `references` to the constant, case or static property |
| Laravel routes, `view()`, `withRouting()` | `scoped_call_expression`, `function_call_expression` | `calls` to controller methods, `imports` of `*.blade.php` and route files (see [library support](../../01-architecture/library-support.md#laravel)) |
| `*.blade.php` | Blade directive and `<x-…>` scan | `imports` / `references` of templates and classes |
| `#[Attribute]` | `attribute` | `references` |

#### Why the gaps exist

| Gap | Cause | Detail |
|---|---|---|
| `define()` constants | By design | `define()` stays a call by the explicit [PHP decision](../../../crates/mct-lang-php/src/lib.rs#L68) |
| Anonymous classes (`new class {}`) | Partly | `anonymous_class` gives only the `extends`/`implements` relations, no symbols; the one exception is an anonymous Laravel `Migration`, whose `up`/`down` methods are indexed under the migration file's module |
| `namespace` as a symbol | By design | explicit file-module-only [PHP decision](../../../crates/mct-lang-php/src/lib.rs#L28) |
| Trait as `trait`, `use Trait` as `implements` | By design | explicit [PHP mappings](../../../crates/mct-lang-php/src/lib.rs#L9), using the closest existing kinds |
| Class imports target the declaring file | By design | a class `use` names the file `Module` that declares the class in the imported namespace; `use function` / `use const` target that function or constant instead |
| Composer autoload map, `composer.lock` | Not needed / not read | `composer.json` `require`/`require-dev` are listed as dependencies; classes resolve through their declared namespace, so `autoload.psr-4` is not consulted and `composer.lock` is not read |
| PHP secret files | Not implemented | `wp-config.php` and `config/database.php` are not excluded (`internal/checklist.md` open decision 2) |

### Lua

#### Syntax it recognizes

| Source | Grammar node | Indexed as |
|---|---|---|
| `function f()`, `local function f()` | `function_declaration` | `function` |
| `function M.f()`, `function M:f()` | `function_declaration` with `dot_index_expression`/`method_index_expression` | `method`, parent `M` |
| `local f = function() end` | `assignment_statement` + `function_definition` | `function` |
| `local M = {}` | `assignment_statement` + `table_constructor` | `module` |
| `T.__index = T`, `local D = setmetatable({}, { __index = B })`, `W.D = setmetatable({}, { __index = W.B })` at file level | `assignment_statement`, `function_call` | the table becomes `class` (`D` of `W` for a nested target); `extends B`, pinned to this file when `B` is a class this file declares in `W` |
| `Vec.__add = function(a, b)` | `assignment_statement` + `function_definition` | `method`, parent `Vec` |
| file-level `x = 1`, `local x = 1`, `local x <const> = 1`, `M.x = 1` | `assignment_statement` | `variable`, `constant`, `field` of `M` |
| `self.x = …` in `function T:m()` (and closures inside it) | `assignment_statement` + `dot_index_expression` on `self` | `field` of `T` at its first assignment, unless `T` already declares `x`; an explicit `self` parameter or a plain function gives none, since `self`'s table is unknown there |
| `setmetatable({ k = v }, T)`, `local o = setmetatable({}, T)` then `o.x = …` (`{ __index = T }` too) | `function_call` + `table_constructor`, `assignment_statement` | `field` `k` / `x` of `T` at its first declaration, when `T` is a class of this file and `setmetatable` the global (or `local setmetatable = setmetatable`); `o:m()` is qualified by `T`, and `o.f()` / `self.f()` too when `T` declares `f` here. A local rebound to anything else stops being an instance |
| `local x` inside a function, loop variables | `variable_declaration`, `for_numeric_clause` | `variable`, parent the function |
| quoted and long (`[[…]]`, `[==[…]==]`) strings | `string` (`string_content`, its `escape_sequence` inside) | literals for exact-text search, escapes resolved in a quoted string, a long string kept as written |
| `require("x")` | `function_call` | `imports` |
| `f()`, `M.f()`, `o:m()` | `function_call` | `calls` |
| `self:m()` in `function T:x()`, `o:m()` | `function_call` + `method_index_expression` | `calls` qualified by `T`; any other receiver is a member call (type unknown) |

#### Why the gaps exist

| Gap | Cause | Detail |
|---|---|---|
| A class used as a call's qualifier in a file that reaches it through `require` (`local A = require("animal"); A.new()`) gets no reference | Model limit | which table the required file returns is known only in that file, and the parser sees one file; the `require` already imports the module, and the call to `new` still resolves |
| Fields assigned through an explicit `self` parameter or another parameter | Not implemented | a parameter's table is unknown; only a colon method's implicit `self` and a local built by `setmetatable({…}, T)` have one |
| Dead code skips table/module methods | By design | methods are excluded by [the shared allowlist decision](../../../crates/mct-index/src/dead_code.rs#L7); free global/local functions remain candidates |

### Bash

#### Syntax it recognizes

| Source | Grammar node | Indexed as |
|---|---|---|
| `f() {}`, `function f {}` | `function_definition` | `function`, parent the file |
| top-level `X=1`, `export`, `readonly`, `declare` | `variable_assignment`, `declaration_command` | `variable` |
| `"…"`, `'…'`, `$'…'` strings | `string` (`string_content`), `raw_string`, `ansi_c_string` | literals for exact-text search, one per run of fixed text between `$x`, `${…}`, `$(…)` and `$((…))` expansions; in `"…"` only `\"`, `\\`, `` \` ``, `\$` and a backslash-newline are escapes, `'…'` has none, `$'…'` resolves C escapes |
| `source x`, `. x` | `command` | `imports` (path and stem) |
| any literal command | `command`, `command_name` | `calls` |

#### Why the gaps exist

| Gap | Cause | Detail |
|---|---|---|
| Variables inside functions (`local`) | By design | explicit noise/scope decision in [crate docs](../../../crates/mct-lang-bash/src/lib.rs#L20) |
| Commands through a variable (`$CMD arg`) | By design | explicit static-name decision in [crate docs](../../../crates/mct-lang-bash/src/lib.rs#L24) |
| `coproc NAME { … }` | Grammar | tree-sitter-bash 0.25 reads it as one plain command that closes the enclosing function. The parser reparses with `coproc [NAME]` blanked, so the body is a brace group of that function (issue #79); the coprocess name is not recorded |
| Valid syntax the grammar rejects | Partial | The parser [repairs](../../../crates/mct-lang-bash/src/grammar_gaps.rs) `;` inside `${name:+…}`, `${name:$offset:$length}`, `[[ $a = -* && … ]]`, a here-string after a compound command and a redirect alone after an assignment on its own line, preserving original text and locations. Still rejected: other operand forms (`${name:$1:$2}`), an assignment redirect sharing its line (`f() { x=1 >f; }`) or repeated (`x=1 >f >g`). `${name:$offset:$}` is also rejected: `bash -n` accepts it, but running it always fails. Only a script that a [separate syntax check](../../../crates/mct-lang-bash/src/syntax.rs) finds valid is repaired. That check differs from `bash -n` on purpose in two ways: Windows line endings and extended globs are accepted |
| Heredoc text, exact-text search | Grammar | the grammar leaves a heredoc's text before its first expansion outside any node, and a quoted heredoc (`<<'EOT'`) has no children, so heredoc bodies give no literals |

### PowerShell

#### Syntax it recognizes

| Source | Grammar node | Indexed as |
|---|---|---|
| `function Verb-Noun {}` | `function_statement` | `function`, parent the file |
| top-level `$x = …`, `$script:x = …` | `assignment_expression` | `variable` (scope prefix stripped); not inside a `class` body, and not for `$x.Name = …` or `$x[0] = …` |
| `class Dog : Animal, IComparable { … }` | `class_statement` | `class`, parent the file; the first base `extends` (a `class` target) unless named like `IFoo`, the rest `implements` (an `interface` target) |
| `[string] $Name` in a class | `class_property_definition` | `field` of the class; calls in its value belong to the class |
| `[string] Speak() { … }`, `Animal() { … }` | `class_method_definition` | `method` of the class (a constructor is named after it); it owns its body's calls |
| `enum Color { Red; Green = 2 }` | `enum_statement`, `enum_member` | `enum`, parent the file; each member a `field` of it |
| `"…"`, `@"…"@`, `'…'`, `@'…'@` strings | `expandable_string_literal`, `expandable_here_string_literal`, `verbatim_string_characters`, `verbatim_here_string_characters` | literals for exact-text search, one per run of fixed text between interpolations (`$x`, `$(…)`, `${…}`); backtick escapes resolved, a doubled quote is one, a backslash is text. The grammar gives an expandable string no fragment nodes, so its text is read between the interpolation children |
| `. .\lib.ps1`, `Import-Module X` | `command` | `imports` (path and stem) |
| any literal command or cmdlet | `command`, `command_name`, `command_name_expr` | `calls`; only a `function` can be its target, never a method of the same name |
| `[Location]::new(…)`, `New-Object Location` | `invokation_expression`, `type_literal`; `command` | `calls Location`, whose target must be a `class`; none for a dotted or generic type, another static member or `New-Object -ComObject` |
| any other `[T]` (`[StorageZone]::Frozen`, `[Location] $x`, `[OutputType([CycleCount])]`) | `type_literal` | `references T` when this file declares one class or enum `T` (any case), pinned to this file and that kind; none otherwise |
| bare words in comma lists (`Write-Output alpha, beta`) | `command_elements`, `generic_token` | read by the [patched grammar](../../../crates/mct-lang-powershell/grammar/README.md) |

#### Why the gaps exist

| Gap | Cause | Detail |
|---|---|---|
| `[T]` of a class from another file | Not implemented | a script class is visible elsewhere only through `using module`, which the parser does not read; `[string]` and other .NET types give no relation |
| `$a?.b`, a word that starts with a string (`F "$a"/b`), `-p:X="$(…)"` | Grammar | still rejected; `: base(…)`, `??` and the ternary are read by the patched grammar |
| Computed import paths other than `$PSScriptRoot/…` | By design | [crate docs](../../../crates/mct-lang-powershell/src/lib.rs#L16) |

### GDScript

GDScript has no scored checklist on this page yet. Its canonical
checklist is the GDScript section of
[`checklists/by-language.md`](checklists/by-language.md), and its gaps are in
[language gaps](language-gaps.md). Every applicable feature is done; the
index-level checks are in `tests/showcase.rs` and
`mct-mcp-server/tests/gdscript_showcase.rs`. Known limits:
a connection to or from a node of an instanced scene, and a script named by
`uid://` (its uid is in a `.gd.uid` file), are not linked; a member reached through an autoload, or through
`extends "x.gd"`, of a script that declares another `class_name` stays
unresolved; a call through an untyped value stays ambiguous.

## Markup and style languages

These parsers do not model functions, classes or variables. Here is what
they index instead:

| Language | Symbols | Relations | Not indexed |
|---|---|---|---|
| HTML | file `module`; `element` for each element with an `id`, nested under the nearest identified ancestor | `imports` for `<link rel="stylesheet">`, `<script src>` and the module files an inline script imports (path and stem); `references` to `#id` and to each `.class` of any element; `calls` to each JavaScript function an inline `<script>` or event handler (`onclick`) calls and the page does not declare | elements with only a `class`, and what an inline `<script>`/`<style>` declares; an `id` built by a template tag keeps the tag in its name (see `internal/checklist.md`, open decision 4) |
| CSS | file `module`; `rule` for each full selector and for each atom in it (`#header > .main` → `#header > .main`, `#header`, `.main`); nested rules resolved against their parent (`.parent .child`); rules inside `@media` | `imports` for `@import` (path and stem) | declarations and values; custom properties (`--brand`); `@keyframes`; pseudo-classes as atoms (`div.card:hover` → `div`, `.card`) |
| XML | file `module`; `element` for each element with `id`, `name` or `Name` (in that order, exact case) | none, [by design](../../../crates/mct-lang-xml/src/lib.rs#L6) | unnamed elements, attributes, text |
| XAML | file `module`; `element` for `x:Name` or `Name` | `references` from an event attribute (`Click="SaveBtn_Click"`) to the C# code-behind handler; `imports` for a relative `ResourceDictionary Source="Styles/Colors.xaml"`, pinned to the [target file](../../../crates/mct-lang-xaml/src/lib.rs#L330) | `{Binding …}` values; absolute, `pack:` and `;component` dictionary URIs; other attributes |
| Markdown | note `module`; `element` for each heading, nested by level, with its section range and `level` | `references` for `[[WikiLink]]`, its `#anchor`, `#tags`, frontmatter `title`/`aliases`/`tags`; `imports` for `![[embed]]` | code spans and fenced code (deliberately); links inside tables (table text is still collected as literals) |

## Features by language

The tools share one implementation for every language and work on what
the parser indexed. A tool cannot find what the tables above mark ❌. For
example, `find_references` on a Python module variable returns nothing,
because the variable is not a symbol.

Four features have their own per-language code, so they cover fewer
languages:

| Feature | Languages | Where it is decided |
|---|---|---|
| Repeated code (`mct-cli duplicates`) | Rust, Python, Lua, JS/TS, Go, Java, Kotlin, C#, C, C++, Objective-C, Swift, PHP, Bash, PowerShell, GDScript, Ruby, Dart, Solidity, R | `build_token_sources` in `crates/mct-languages/src/lib.rs`; every other language is reported under `unsupported_languages` |
| String literals for `hybrid_search` `"quoted"` queries | Rust, Python, JS/TS, Java, Kotlin, C#, C++, Go, PHP, Lua, Bash, PowerShell, Markdown, GDScript | Every language parser here fills `ParsedFile::literals`; all but Rust, PowerShell, Markdown and GDScript share `mct_tree_sitter::collect_literals` |
| Brace-based body elision in `get_file_skeleton` | Rust, Go, Java, C++, C#, JS/TS, PHP, Kotlin | `BRACE_LANGUAGES` in `crates/mct-mcp-server/src/format.rs`; other languages show declaration lines. A GDScript file shows its script class's members as file declarations (`LanguageParser::file_is_class`, [ADR-051](../../01-architecture/adrs/051-language-parser-hooks.md)) |
| Declared dependencies in `get_indexing_status` | Rust, JS/TS, Python, Go, PHP, Lua, C#, GDScript (`project.godot` editor plugins) | `manifest_language` in `crates/mct-index/src/manifests.rs` |

Dead code (`find_dead_code`, `mct-cli dead-code`) uses the same rules for
every language (`crates/mct-index/src/dead_code.rs`). The rules decide most
of the per-language results below:

- **What can be reported:** only `function`, `class`, `struct`, `interface`,
  `enum`, `trait` and `type_alias`. Methods are never reported, because
  interface implementations are called through dynamic dispatch.
- **Never reported:** fields, constants, variables, HTML elements, CSS
  rules and Markdown headings.
- **"Used" means** at least one indexed relation names the symbol,
  anywhere in the project, matched by name only.
- **Always kept:** a symbol named `main`, and anything that looks like a
  test, judged by its path (`tests/`, `*_test.*`, `*Test.*`, `*.spec.*`…)
  or its name (`test`, `test_*`).

Features that do not depend on the language, so they are not in the
table:

- `get_file_tree`, `get_project_overview`, `get_indexing_status`;
- `batch`, `discover_tool_categories`, `get_tool_schema`, `select_tools`;
- the semantic half of `hybrid_search` and `semantic_search`. These embed
  each indexed symbol (its signature, doc comment and callees, see
  `crates/mct-index/src/semantic.rs`) in every language. They need a build
  with the `semantic` feature, which was not tested here. Without it,
  `hybrid_search` falls back to lexical search and says so.

### Markup and style language features

| Feature | HTML | CSS | XML | XAML | Markdown |
|---|:-:|:-:|:-:|:-:|:-:|
| Find a definition | ✅ | ✅ | ✅ | ✅ | ✅ |
| `find_references` | ✅ | ✅ | — | ✅ | ✅ |
| Dead code | ❌ | ❌ | ❌ | ❌ | ❌ |
| Repeated code | ❌ | ❌ | ❌ | ❌ | ❌ |
| Import graph | ⚠️ | ⚠️ | — | ✅ | ⚠️ |
| File outline | ⚠️ | ⚠️ | ⚠️ | ⚠️ | ⚠️ |
| Exact text in strings | ❌ | ❌ | ❌ | ❌ | ✅ |

- **HTML, find a definition:** by `id`.
- **CSS, find a definition:** by selector (`.nav`, `#header`).
- **Markdown, find a definition:** notes and headings.
- **HTML, `find_references`:** query `#header`/`.nav`; the bare id `header` finds nothing.
- **CSS, `find_references`:** references come from HTML.
- **XML, `find_references`:** no relations.
- **XAML, `find_references`:** event handler names.
- **Markdown, `find_references`:** wiki links and anchors.
- **HTML, dead code:** elements are not candidates. A script function called only from an inline handler (`onclick="save()"`) or an inline `<script>` is used, when HTML and JS/TS are indexed together (`crates/mct-lang-html/tests/unused/`).
- **CSS, dead code:** an unused rule (`.orphan`) is never reported.
- **Markdown, dead code:** an unlinked note or heading is never reported.
- **HTML, import graph:** `<link>`/`<script src>` edges; the resolved path is also listed as external.
- **CSS, import graph:** the checked local `@import` resolves an edge, but its path also appears as an external import.
- **XML, import graph:** no imports.
- **XAML, import graph:** relative `ResourceDictionary Source` paths resolve to dictionary-file edges; absolute, assembly (`pack:`/`;component`) and computed URIs are skipped.
- **Markdown, import graph:** only `![[embeds]]` are edges; `[[links]]` are references, so linked notes are not in the graph.
- **HTML/XML/XAML/CSS, file outline:** declaration-line fallback with `# ...`; the placeholder is not syntax for these languages and one-line bodies remain visible.
- **Markdown, file outline:** top-level headings only.
- **Markdown, exact text in strings:** paragraph and pipe-table text are collected (subject to the shared prose filter).

## Checklist by language

`[x]` indexed or working, `[~]` partial, `[ ]` not indexed or not working,
`[?]` not tested. Each item says what kind it gets, or what is missing. Constructs the language
does not have are left out. The score summary above is the single source for
percentages and denominators; these checklists provide the scored evidence.

### Rust checklist (`rust`)

**Functions and methods**

- [x] Top-level function: `function`
- [x] Nested function (named, inside a function): `function` owned by the enclosing function
- [x] Lambda / closure assigned to a name: `let f = |x| …` is a `function` owned by the enclosing function; other assignment forms are not indexed
- [x] Method: `method`, parent is the impl type (generic arguments kept: `Circle<T>`)
- [x] Destructor / finalizer: `Drop::drop` as a `method`
- [x] Operator overload: `impl Add` → `add` method
- [x] Abstract / pure virtual method: trait method without body

**Types and object-oriented programming**

- [x] Struct: `struct`, unit structs too
- [x] Union: `union` is a `struct`, with its fields
- [x] Interface members: trait methods as `method`, default bodies too
- [x] Trait / mixin: `trait`
- [x] Enum: `enum`
- [x] Enum members: variants are `constant` symbols owned by the enum
- [x] Type alias: `type_alias`; associated types too, parented to the impl type
- [x] Module / namespace / package: file `module` plus `mod` blocks

**Fields, constants and variables**

- [x] Field / instance attribute: struct fields are `field` symbols; tuple fields are `0`, `1`
- [x] Constant (module or global): `const` → `constant`
- [x] Global / module-level variable: `static` and `static mut` → `variable`
- [x] Local variable: `variable` owned by its function (`let`, `for`, `if let`, `while let`, `match` arms)
- [x] Parameter: `variable` owned by its function or method, each binding of a tuple pattern too
- [x] Macro: `macro_rules!` is a `function`

**Relations**

- [x] Calls
- [x] Imports
- [~] Implements interface / trait: `impl Trait for T` → `implements` owned by `T` when the file declares it; an `impl` of a type from another file stays owned by the file module
- [x] Interface extends interface / supertrait: `trait B: A` → `extends`
- [x] Decorator / annotation / attribute: `#[derive(Clone)]` → `references` to `Clone`

**Features: Search and lookup**

- [x] Find a definition: `find_symbol`, `list_symbols`, `search_symbols`
- [x] Who calls / what is called: `find_callers`, `find_calls`, including macro invocations and imported functions called inside a macro; a same-file `f` inside a macro is a `references`
- [~] Every use: `find_references`: constants, statics, imported values and trait bounds are `references`; a constant in a format string (`"{MAX}"`) or a `thread_local!` static is not
- [~] Blast radius and context: `impact_analysis`, `build_context_pack`: same gap as callers (macros)
- [x] Exact text in strings: `hybrid_search` with a `"quoted"` query: string literals collected and listed as `path:line`

**Features: Code quality**

- [x] Dead code: `find_dead_code`, `mct-cli dead-code`: functions and types; fields, macros and associated types of trait impls are not false positives
- [x] Repeated code: `mct-cli duplicates`: functions and methods

**Features: Structure**

- [x] Import graph: `get_dependency_graph`
- [x] File outline: `get_file_skeleton`
- [x] Declared dependencies in `get_indexing_status`: `Cargo.toml`

### Python checklist (`python`)

**Functions and methods**

- [x] Top-level function: `function`, `async def` too
- [x] Nested function (named, inside a function): `function` owned by the enclosing function or method
- [x] Lambda / closure assigned to a name: `f = lambda …` is a `function`, or a `method` in a class body, with the binding up to the body as signature
- [x] Method: `method`, parent is the class
- [x] Constructor: `__init__` as `method`
- [x] Destructor / finalizer: `__del__` as `method`
- [x] Property accessors (get/set): one `field`, as in C# and Kotlin: the `@property` getter declares it, and `@x.setter` / `@x.deleter` add to its range and calls
- [x] Operator overload: `__add__` as `method`
- [x] Abstract / pure virtual method: `@abstractmethod` method

**Types and object-oriented programming**

- [x] Class: `class`
- [x] Abstract class: `class` (abstract flag not stored)
- [x] Enum: a subclass of a standard `enum` base (`Enum`, `IntEnum`, `StrEnum`, `Flag`, `IntFlag`, imported from `enum` or reached through `enum.`) is an `enum`; a base named `Enum` from anywhere else stays a `class`
- [x] Enum members: each assignment in the enum's body is a `field` of it, as in TS, Java and Kotlin
- [x] Record / data class: `@dataclass` is a `class`; its annotated fields are `field`
- [x] Nested / inner class: parent is the outer class
- [x] Type alias: PEP 695 `type X = …`
- [x] Module / namespace / package: file `module`

**Fields, constants and variables**

- [~] Field / instance attribute: class-body assignments, annotations and `self.x = …` in a method are `field`; `__slots__` has no symbol
- [x] Constant (module or global): `X: Final = 1` is `constant`; an unannotated `UPPER = 1` is `variable`, since Python has no constant syntax
- [x] Global / module-level variable: module assignments are `variable`, and so is a name only a function binds through `global`; a module-level `for` or `with` target has no symbol
- [x] Local variable: `variable` of its function or method: assignment, `for`, `with … as`, `except … as`, walrus, starred and `match` capture targets; a comprehension's own variable is none
- [x] Parameter: `variable` of its function or method, a property setter's too; not `self`/`cls`, nor one of a lambda

**Relations**

- [x] Calls
- [x] Builtins: an unbound `open()`/`len()`/`Exception` is `external`
- [x] Constructor call (`new X()` / `X()`): `calls X`
- [x] Super / base constructor call: `super().__init__()` → `calls super` and `calls __init__`
- [x] Imports: module and each imported name
- [x] Class extends class: one `extends` per base, generic (`Base[int]`) or not; `metaclass=` and type arguments are `references`
- [x] Decorator / annotation / attribute: `references` to the decorator
- [x] Value use: a class or function of the file, or a `from` import, read by name in any expression (`Color.RED`, `raise Failure`, `case Point():`, a default value) is a `references`, when the name's scope reaches the definition (a nested one only from its function or class body); not through a module (`models.Order`)

**Features: Search and lookup**

- [x] Find a definition: `find_symbol`, `list_symbols`, `search_symbols`
- [x] Who calls / what is called: `find_callers`, `find_calls`
- [x] Every use: `find_references`
- [x] Blast radius and context: `impact_analysis`, `build_context_pack`
- [x] Exact text in strings: `hybrid_search` with a `"quoted"` query: each fixed fragment of a string (between f-string holes) that the prose filter keeps, listed as `path:line`; a docstring or a string statement is skipped

**Features: Code quality**

- [x] Dead code: `find_dead_code`, `mct-cli dead-code`: functions and classes
- [x] Repeated code: `mct-cli duplicates`: functions and methods

**Features: Structure**

- [x] Import graph: `get_dependency_graph`
- [~] File outline: `get_file_skeleton`: declaration-line fallback, as for Lua/Bash/PowerShell; a one-line body remains visible
- [x] Declared dependencies in `get_indexing_status`: `requirements.txt`, `pyproject.toml` and `Pipfile`; not `setup.py`/`setup.cfg`

### JS/TS checklist (`javascript_typescript`)

**Functions and methods**

- [x] Top-level function: `function`, also `module.exports.x = function`
- [x] Nested function (named, inside a function): `function` owned by the enclosing function or method
- [x] Lambda / closure assigned to a name: arrow and function expressions become `function`; a class-field arrow becomes `method`
- [~] Function assigned to a member: `X.prototype.f = function`, `this.f = …`, and outside functions `obj.f = …` and `{ f: function }` become `method`; inside a function the last two stay part of it
- [~] Test declared by a call: `test("adds", () => {})` and `it("adds", () => {})` become a `function` `test adds`, with their modifiers (`it.only`, `test.each(…)`); not a callback passed by name or built by a wrapper, nor `Deno.test`, `QUnit.test` or `suite.test`
- [x] Method: `method`
- [x] Constructor: `constructor` as `method`
- [x] Property accessors (get/set): one `field` of the class, as in C#, Kotlin and Python: the first accessor declares it, the other adds to its range and calls
- [x] Abstract / pure virtual method: `abstract m(): T;` → `method` of the class, with its signature
- [~] Overloads kept apart: only the implementation signature is a row; with no implementation (`declare function`, a `.d.ts` file), only the first signature is

**Types and object-oriented programming**

- [x] Class: `class`
- [x] Abstract class: `class`
- [x] Interface / protocol: `interface`
- [x] Interface members: a method signature is a `method` and a property signature a `field` of the interface, with its signature; overloads give the first one only
- [~] Trait / mixin: a mixin factory becomes `function`; the returned class's methods have no parent
- [x] Enum: `enum`
- [x] Enum members: `field` of the enum
- [?] Nested / inner class: No nested-class form valid in JS/TS was independently verified
- [~] Anonymous class: class expression: methods have no parent
- [x] Type alias: `type_alias`
- [x] Module / namespace / package: file `module` plus `namespace`

**Fields, constants and variables**

- [x] Field / instance attribute: `field`, `#private` and `static` too
- [x] Constructor-promoted field: `constructor(private x)` / `readonly x` → `field`
- [x] Constant (module or global): module-level `const X = 1` → `constant`, `declare const` too; in a `namespace` it is a `field`
- [x] Global / module-level variable: module-level `let`/`var` → `variable`, `declare global { var x }` too
- [x] Local variable: `variable` of its function or method; not a `catch` parameter
- [~] Parameter: `variable` of its function or method; not a destructured one, nor one of a callback without a symbol

**Relations**

- [x] Calls
- [x] Standard globals: an unbound `Math.max()`/`JSON.parse()`/`parseInt()`/`new Map()` is `external`
- [x] Constructor call (`new X()` / `X()`): `calls X`
- [x] Super / base constructor call: `super(…)` gives `calls Base` for the base a class declaration names; none for a mixin call or inside a class expression
- [x] Imports
- [x] Class extends class
- [x] Implements interface / trait
- [x] Interface extends interface / supertrait: `extends`
- [x] Decorator / annotation / attribute: `@f`, `@x.f` and `@f(…)` give `calls f` from the decorated class, field or method (a parameter's from its method)

**Features: Search and lookup**

- [x] Find a definition: `find_symbol`, `list_symbols`, `search_symbols`
- [x] Who calls / what is called: `find_callers`, `find_calls`
- [x] Every use: `find_references`
- [x] Blast radius and context: `impact_analysis`, `build_context_pack`
- [x] Exact text in strings: `hybrid_search` with a `"quoted"` query: each run of fixed text of a string or template literal (between `${…}` holes) that the prose filter keeps, listed as `path:line`; a directive or other string statement and a JSX `className` / `class` list are skipped

**Features: Code quality**

- [x] Dead code: `find_dead_code`, `mct-cli dead-code`: functions and classes
- [x] Repeated code: `mct-cli duplicates`: JS/TS token source, listed under `supported_languages`; every function and method the parser indexes (declarations, class and object methods, `const f = () => …`, arrow-valued class fields, CommonJS exports, bodyless TS signatures) has a callable span matching its symbol (`crates/mct-lang-js-ts/tests/duplicates.rs`)

**Features: Structure**

- [x] Import graph: `get_dependency_graph`
- [x] File outline: `get_file_skeleton`
- [x] Declared dependencies in `get_indexing_status`: `package.json`

### Java checklist (`java`)

**Functions and methods**

- [ ] Lambda / closure assigned to a name: no symbol
- [x] Method: `method`
- [x] Constructor: `method` named after the class; overloads are separate rows
- [x] Abstract / pure virtual method: `method`
- [x] Overloads kept apart: one row per overload, same name and parent

**Types and object-oriented programming**

- [x] Class: `class`
- [x] Abstract class: `class`
- [x] Interface / protocol: `interface`; `@interface` annotations too
- [x] Interface members: `method`, default and static methods too
- [x] Enum: `enum`
- [x] Enum members: `field`
- [x] Record / data class: `record` is a `class`; each component is its implicit accessor `method`
- [x] Nested / inner class: static and inner
- [~] Anonymous class: in a method or a field initializer, its methods attach to the enclosing class
- [x] Module / namespace / package: file `module` plus a `module` named by the `package` clause, spanning the file

**Fields, constants and variables**

- [x] Field / instance attribute: `field`
- [x] Constant (module or global): a `static final` field and an interface field are `constant`s of their type; a `final` instance field stays a `field`
- [ ] Local variable
- [ ] Parameter

**Relations**

- [x] Calls: a method invocation only resolves to a `method`, never to a same-named field
- [x] Constructor call (`new X()` / `X()`): `calls X`
- [x] Super / base constructor call: `this(…)` and `super(…)` give `calls` restricted to a constructor declared in the enclosing class or its superclass; `super()` without `extends` (`Object`) or on a JDK-imported superclass is external
- [x] Imports: repeated target names can carry distinct file/type resolution evidence; repetition alone is not a parser defect
- [x] Class extends class
- [x] Implements interface / trait
- [x] Interface extends interface / supertrait: `interface B extends A` → `extends`, to an `interface` only
- [x] Decorator / annotation / attribute: `@Entity` → `references Entity`, to an annotation type only

**Features: Search and lookup**

- [x] Find a definition: `find_symbol`, `list_symbols`, `search_symbols`
- [x] Who calls / what is called: `find_callers`, `find_calls`
- [x] Every use: `find_references`
- [x] Blast radius and context: `impact_analysis`, `build_context_pack`
- [x] Exact text in strings: `hybrid_search` with a `"quoted"` query: each string literal or text block that the prose filter keeps, listed as `path:line`

**Features: Code quality**

- [~] Dead code: `find_dead_code`, `mct-cli dead-code`: only classes, interfaces and enums: every method is skipped; the class holding `main` is reported
- [x] Repeated code: `mct-cli duplicates`: Java token source, listed under `supported_languages`; every function and method the parser indexes has a callable span matching its symbol (`crates/mct-lang-java/tests/duplicates.rs`). A record component is indexed as its accessor over the component, a one-line candidate that never groups

**Features: Structure**

- [x] Import graph: `get_dependency_graph`
- [x] File outline: `get_file_skeleton`
- [ ] Declared dependencies in `get_indexing_status`

### Kotlin checklist (`kotlin`)

**Functions and methods**

- [x] Top-level function: `function`
- [~] Nested function (named, inside a function): `function` with no parent
- [x] Lambda / closure assigned to a name: `val f = { x: Int -> … }` and `val f = fun(…) { … }` are a `function`, top-level or owned by the enclosing function in a body, with the binding up to the body as signature; a class property holding a lambda stays a `field`
- [x] Method: `method`; extension functions are also `method` with receiver type as parent
- [ ] Constructor: primary and secondary constructors have no symbol
- [x] Property accessors (get/set): one `field`, custom `get()`/`set()` included in its range
- [x] Operator overload: `operator fun plus` as `method`
- [x] Abstract / pure virtual method: `method`
- [x] Overloads kept apart: one row per overload

**Types and object-oriented programming**

- [x] Class: `class`
- [x] Abstract class: `class`
- [x] Interface / protocol: `interface`
- [x] Interface members: `method`, default bodies too
- [x] Enum: `enum class` is an `enum`, with or without a body
- [x] Enum members: `field`
- [x] Record / data class: `data class` is a `class`; `val`/`var` parameters are `field`
- [~] Singleton / companion object: `object` is a `class`; `companion object` has no symbol and its members get the outer class as parent
- [x] Nested / inner class: `inner`, sealed subclasses
- [~] Anonymous class: `object : A { … }` inside a function has no class symbol; its named functions become parentless `function` rows
- [x] Type alias: `typealias` is a `type_alias`
- [x] Module / namespace / package: file `module` plus one for the `package`

**Fields, constants and variables**

- [x] Field / instance attribute: `field`, `lateinit` too
- [x] Constructor-promoted field: `val`/`var` parameter → `field`
- [~] Constant (module or global): top-level `const val` is a `constant`; inside a companion or object it is a `field`
- [x] Global / module-level variable: top-level `val`/`var` is a `variable`, each name of `val (a, b) = …` too; an extension property `val T.p` is a `field` of `T`
- [ ] Local variable
- [ ] Parameter

**Relations**

- [x] Calls
- [x] Constructor call (`new X()` / `X()`): `calls X`
- [~] Super / base constructor call: `: Base(4)` in a class or object header, and `constructor(…) : super(…)` when the header names one supertype without `()`, give `calls Base` from the class (a constructor is no symbol), restricted to a class; `super()` with no supertype is external (`Any`). None for `this(…)` (the class calling itself) or for `super(…)` with several supertypes
- [~] Imports: aliases use the alias name; some imports emit duplicate target names and a false external graph entry
- [x] Class extends class: when the supertype has `()`
- [x] Implements interface / trait: supertype without `()`
- [x] Interface extends interface / supertrait: `interface B : A` → `extends`, to an `interface` only
- [x] Decorator / annotation / attribute: `@Marker` → `references Marker`, to a class only

**Features: Search and lookup**

- [x] Find a definition: `find_symbol`, `list_symbols`, `search_symbols`
- [x] Who calls / what is called: `find_callers`, `find_calls`
- [x] Every use: `find_references`
- [x] Blast radius and context: `impact_analysis`, `build_context_pack`
- [x] Exact text in strings: `hybrid_search` with a `"quoted"` query: each run of fixed text of a string or raw string (between `$x` / `${…}` templates) that the prose filter keeps, listed as `path:line`

**Features: Code quality**

- [x] Dead code: `find_dead_code`, `mct-cli dead-code`: top-level functions and classes; methods skipped
- [x] Repeated code: `mct-cli duplicates`: Kotlin token source, listed under `supported_languages`; every function and method the parser indexes has a callable span matching its symbol (`crates/mct-lang-kotlin/tests/duplicates.rs`). Secondary constructors are no symbol, so they are no candidate

**Features: Structure**

- [~] Import graph: `get_dependency_graph`: edges correct; an import emitted twice adds a false `external` entry
- [x] File outline: `get_file_skeleton`
- [ ] Declared dependencies in `get_indexing_status`

### C# checklist (`csharp`)

**Functions and methods**

- [x] Nested function (named, inside a function): local function as `function`, its parent the enclosing method or local function
- [x] Lambda / closure assigned to a name: `Func<int, int> f = x => …;` and `Action f = delegate { … };` in a body are a `function`, no parent, with the declaration up to the body as signature; a field holding a lambda stays a `field`
- [x] Method: `method`
- [x] Constructor: `method` named after the class, static constructor too
- [x] Destructor / finalizer: `~Name` as `method`
- [x] Property accessors (get/set): one `field` (auto and custom accessors, `init`, expression-bodied)
- [x] Operator overload: `method` named `operator +`
- [x] Abstract / pure virtual method: `method`
- [x] Overloads kept apart: one row per overload

**Types and object-oriented programming**

- [x] Class: `class`
- [x] Abstract class: `class`
- [x] Struct: `struct`
- [x] Interface / protocol: `interface`
- [x] Interface members: methods as `method`, properties as `field`
- [x] Enum: `enum`
- [x] Enum members: `constant`
- [x] Record / data class: `record` is a `class`; positional parameters and body properties are `field`s
- [x] Nested / inner class: parent is the outer class
- [x] Partial class (several declarations): one `class` row per declaration, members keep the class as parent
- [x] Type alias: `delegate` becomes `type_alias`; a non-global `using Alias = System.String` is a `type_alias` symbol only its own file can name (`ParsedFile::file_scoped`, #446). It emits the namespace import only, and a use of the alias in its file (`new Alias()`, `Alias.M()`) is a use of the target. A `global using` alias is no symbol
- [x] Module / namespace / package: file `module` plus block and file-scoped `namespace`; types get `Ns::` in their parent

**Fields, constants and variables**

- [x] Field / instance attribute: fields, properties, events and indexers all become `field`
- [x] Constructor-promoted field: a record's positional parameter is a `field`, unless the body redeclares it
- [x] Constant (module or global): a `const` member is a `constant` of its type; `static readonly` and `readonly` stay `field`s
- [ ] Local variable
- [ ] Parameter

**Relations**

- [x] Calls
- [x] Constructor call (`new X()` / `X()`): `calls X`
- [x] Super / base constructor call: `: this(…)` and `: base(…)` give `calls` restricted to a constructor declared in the enclosing type or in the base list's first entry; `: base()` with no base list (`object`) is external
- [x] Imports: a plain `using System;` emits repeated target names; an alias import emits its target path only, never the alias name, and a tuple target nothing
- [~] Class extends class: heuristic: the first base is `extends` unless it is named like `IFoo`; the rest are `implements`
- [~] Implements interface / trait: heuristic, as above
- [x] Interface extends interface / supertrait: `extends`
- [x] Decorator / annotation / attribute: `references XAttribute`

**Features: Search and lookup**

- [x] Find a definition: `find_symbol`, `list_symbols`, `search_symbols`
- [x] Who calls / what is called: `find_callers`, `find_calls`
- [x] Every use: `find_references`: a static class used only as a qualifier (`Helpers.HelperFn()`) is referenced; a struct qualifier's reference stays unresolved
- [~] Blast radius and context: `impact_analysis`, `build_context_pack`: same gaps as references
- [x] Exact text in strings: `hybrid_search` with a `"quoted"` query: each run of fixed text of a plain, verbatim, raw or interpolated string (between `{…}` holes) that the prose filter keeps, listed as `path:line`

**Features: Code quality**

- [~] Dead code: `find_dead_code`, `mct-cli dead-code`: types and local `function` rows are candidates; methods are skipped. `Program` and a static class used only as `Helpers.X()` can be reported
- [x] Repeated code: `mct-cli duplicates`: C# token source, listed under `supported_languages`; every function and method the parser indexes has a callable span matching its symbol (`crates/mct-lang-csharp/tests/duplicates.rs`)

**Features: Structure**

- [x] Import graph: `get_dependency_graph`
- [x] File outline: `get_file_skeleton`
- [x] Declared dependencies in `get_indexing_status`: `.csproj` `PackageReference` (attribute or `<Version>` element); `Directory.Packages.props` and `packages.config` are not read

### C++ checklist (`cpp`)

**Functions and methods**

- [x] Top-level function: `function`, templates as plain functions
- [x] Lambda / closure assigned to a name: `auto f = [](int x) { … };` is a `function` of the namespace, or owned by the enclosing function in a body, with the binding up to the body as signature; a data member holding a lambda stays a `field`
- [x] Method: `method`, out-of-line `A::m` gets parent `A`
- [x] Constructor: `method` named after the class
- [x] Destructor / finalizer: `~Name` as `method`, virtual and defaulted too
- [x] Operator overload: `method` named `operator+`, `friend` operators too
- [x] Abstract / pure virtual method: `= 0` method
- [x] Overloads kept apart: one row per overload

**Types and object-oriented programming**

- [x] Class: `class`
- [x] Abstract class: `class`
- [x] Struct: `struct`
- [~] Union: indexed as `struct`
- [x] Enum: `enum` and `enum class`
- [x] Enum members: `constant`
- [x] Nested / inner class: nested `struct`/`class`
- [x] Type alias: `using` and `typedef`
- [x] Module / namespace / package: file `module` plus `namespace`

**Fields, constants and variables**

- [x] Field / instance attribute: `field`, union members too
- [x] Constant (module or global): namespace-scope `const`/`constexpr` (and `T* const`) → `constant`; a pointer to const, a reference and `constinit` → `variable`; `static const` member → `field`
- [x] Global / module-level variable: `variable`, in namespaces too
- [ ] Local variable
- [ ] Parameter
- [x] Macro: `#define MAX 4` is a `constant` and `#define SQ(x) …` a `function`, with no parent; an include guard is no symbol

**Relations**

- [x] Calls
- [x] Constructor call (`new X()` / `X()`): `X()` and `new X()` → `calls X`
- [~] Super / base constructor call: a mem-initializer that names a base of the class (`B() : A(1)`) gives `calls A`, and one that names the class itself (a delegating constructor) gives `calls B`, restricted to a constructor declared in that class; `std::` bases are external. The bases come from the class definition in the same file, so an out-of-line `B::B() : A(1)` in a `.cpp` whose class is in a header gives none
- [x] Imports: quoted and angle-bracket `#include`
- [x] Class extends class: every base, any access, as `extends`

**Features: Search and lookup**

- [x] Find a definition: `find_symbol`, `list_symbols`, `search_symbols`
- [x] Who calls / what is called: `find_callers`, `find_calls`
- [~] Every use: `find_references`: a type named in a declaration (`Widget w;`, a field, a parameter, a return type) is referenced when the same file declares it, and an external reference when written through `std::`; a type declared only in another file (the header) gets no reference (#440)
- [~] Blast radius and context: `impact_analysis`, `build_context_pack`: same gaps as references
- [x] Exact text in strings: `hybrid_search` with a `"quoted"` query: each string or raw string that the prose filter keeps, listed as `path:line`

**Features: Code quality**

- [~] Dead code: `find_dead_code`, `mct-cli dead-code`: a class declared in a header and used only in another file's declaration (`Widget w;`) is reported (#440). A function stored in a function pointer (`int (*handler)(int) = on_event;`) is used, and the pointer is a variable, not a function (`crates/mct-lang-cpp/tests/unused/`)
- [x] Repeated code: `mct-cli duplicates`: C++ token source, listed under `supported_languages`; every function and method the parser indexes has a callable span matching its symbol (`crates/mct-lang-cpp/tests/duplicates.rs`)

**Features: Structure**

- [~] Import graph: `get_dependency_graph`: edges correct; the resolved `#include "util.h"` is also listed as external
- [x] File outline: `get_file_skeleton`
- [ ] Declared dependencies in `get_indexing_status`

### Go checklist (`go`)

**Functions and methods**

- [x] Top-level function: `function`, parent is the package
- [~] Lambda / closure assigned to a name: a package-level `var f = func(…) {…}` is a `function`; `f := func() {}` inside a function has no symbol
- [x] Method: receiver methods, pointer and value receivers share the parent

**Types and object-oriented programming**

- [x] Struct: `struct`
- [x] Interface / protocol: `interface`
- [x] Interface members: `method` with the interface as parent
- [x] Type alias: both `type A = B` and `type A int`
- [~] Module / namespace / package: file `module` plus a package `module`; both rows share the name when the file is named after the package

**Fields, constants and variables**

- [x] Field / instance attribute: named struct fields are `field` symbols of the struct
- [x] Constant (module or global): package-level `const`, grouped or not
- [x] Global / module-level variable: package-level `var`, grouped or not
- [ ] Local variable
- [ ] Parameter

**Relations**

- [x] Calls
- [x] Imports
- [ ] Implements interface / trait: structural, deliberately not inferred
- [x] Interface extends interface / supertrait: an embedded interface → `extends`, to an `interface` only
- [x] Struct embedding: an embedded field → `extends` its type

**Features: Search and lookup**

- [x] Find a definition: `find_symbol`, `list_symbols`, `search_symbols`
- [x] Who calls / what is called: `find_callers`, `find_calls`
- [x] Every use: `find_references`: a composite literal (`util.Widget{}`) and a declared type (`var w Widget`, a parameter, result or field type, through `*T`, `[]T`, `map[K]V`, `chan T` and generic arguments) reference their type, through an aliased import (`db.Conn`) one under the import path's last directory
- [~] Blast radius and context: `impact_analysis`, `build_context_pack`: same gaps as references
- [x] Exact text in strings: `hybrid_search` with a `"quoted"` query: each interpreted or raw string that the prose filter keeps, listed as `path:line`; a struct field tag is skipped

**Features: Code quality**

- [x] Dead code: `find_dead_code`, `mct-cli dead-code`: a struct used only as a declared type through an aliased import (`var c db.Conn`) is referenced, so not reported
- [x] Repeated code: `mct-cli duplicates`: Go token source, listed under `supported_languages`; functions, methods and interface methods have callable spans matching their symbols (`crates/mct-lang-go/tests/duplicates.rs`). A `var f = func…` function is indexed with its name only, so it is a one-token candidate that never groups

**Features: Structure**

- [~] Import graph: `get_dependency_graph`: edges correct; the module import path is also listed as external
- [x] File outline: `get_file_skeleton`
- [x] Declared dependencies in `get_indexing_status`: `go.mod`

### PHP checklist (`php`)

**Functions and methods**

- [x] Top-level function: `function`
- [~] Nested function (named, inside a function): emitted as `function`, with no parent
- [x] Lambda / closure assigned to a name: `$f = function …` / `fn` becomes `function` (no parent inside a method)
- [x] Method: `method`
- [x] Constructor: `__construct` as `method`
- [x] Destructor / finalizer: `__destruct` as `method`
- [x] Abstract / pure virtual method: `method`

**Types and object-oriented programming**

- [x] Class: `class`
- [x] Abstract class: `class`
- [x] Interface / protocol: `interface`
- [x] Interface members: `method`
- [x] Trait / mixin: `trait`, its properties and methods too
- [x] Enum: `enum`
- [x] Enum members: `case` as `field`
- [~] Anonymous class: `new class {}` gives no class or member symbols, except an anonymous Laravel `Migration` (`up`/`down` as methods of the file module)
- [~] Module / namespace / package: file `module`; `namespace` is deliberately not a symbol

**Fields, constants and variables**

- [x] Field / instance attribute: `field`, `readonly` and trait properties too
- [x] Constructor-promoted field: promoted parameter → `field`
- [x] Constant (module or global): `const` top-level and in classes → `constant`; `define()` is only a `calls` relation
- [x] Global / module-level variable: the first `$x = …` at file scope (in a namespace or a top-level block too) is a `variable` named without `$`; a superglobal, `$$x`, a property, an element or a destructuring pattern declares none
- [ ] Local variable
- [ ] Parameter

**Relations**

- [x] Calls
- [x] Constructor call (`new X()` / `X()`): `calls Foo`; `new static` gives nothing
- [x] Super / base constructor call: `parent::__construct()` → `calls __construct`
- [x] Imports: checked type `use` declarations emit repeated target names with distinct file/type evidence; `use function` / `use const` do not add a type-file import
- [x] Class extends class
- [x] Implements interface / trait: `use Trait;` also → `implements`
- [x] Interface extends interface / supertrait: `extends`
- [x] Decorator / annotation / attribute: `#[Entity]` → `references`

**Features: Search and lookup**

- [x] Find a definition: `find_symbol`, `list_symbols`, `search_symbols`
- [x] Who calls / what is called: `find_callers`, `find_calls`
- [x] Every use: `find_references`
- [x] Blast radius and context: `impact_analysis`, `build_context_pack`
- [x] Exact text in strings: `hybrid_search` with a `"quoted"` query: each run of fixed text of a single-quoted, double-quoted, heredoc or nowdoc string (between `$x` / `{$…}` interpolations) that the prose filter keeps, listed as `path:line`

**Features: Code quality**

- [x] Dead code: `find_dead_code`, `mct-cli dead-code`: functions and classes
- [x] Repeated code: `mct-cli duplicates`: PHP token source, listed under `supported_languages`; every function and method the parser indexes has a callable span matching its symbol (`crates/mct-lang-php/tests/duplicates.rs`)

**Features: Structure**

- [~] Import graph: `get_dependency_graph`: edges correct; the resolved `require_once` path is also listed as external
- [x] File outline: `get_file_skeleton`
- [x] Declared dependencies in `get_indexing_status`: `composer.json` `require`/`require-dev`; the `php` platform entry is skipped

### Lua checklist (`lua`)

**Functions and methods**

- [x] Top-level function: `function` and `local function`
- [x] Nested function (named, inside a function): `function` whose parent is the innermost enclosing named function
- [x] Lambda / closure assigned to a name: `local f = function() end` becomes `function`
- [x] Method: `M.f` and `M:f` become `method` of `M`
- [x] Operator overload: `Vec.__add = function(a, b)` → `method` of `Vec`

**Types and object-oriented programming**

- [x] Class: a file-level table becomes `class` once `T.__index = T` or `setmetatable({}, { __index = Base })` wires it, and a nested table once `W.Widget.__index = W.Widget` or `W.Dog = setmetatable({}, { __index = W.Animal })` does
- [x] Module / namespace / package: file `module`; table literals too

**Fields, constants and variables**

- [x] Field / instance attribute: a file-level `M.x = …`, the first `self.x = …` in a colon method `T:m()`, and the keys and assignments of an instance built by `setmetatable({…}, T)` → `field` of `M` / `T`
- [x] Global / module-level variable: globals and top-level `local` → `variable`, `<const>` → `constant`
- [x] Local variable: `local x` and loop variables → `variable` owned by the function
- [ ] Parameter

**Relations**

- [x] Calls
- [x] Imports: `require`
- [x] Class extends class: `setmetatable({}, { __index = Base })` → `extends Base`; `setmetatable(Cat, { __index = Animal })` → `extends Animal`

**Features: Search and lookup**

- [x] Find a definition: `find_symbol`, `list_symbols`, `search_symbols`
- [x] Who calls / what is called: `find_callers`, `find_calls`
- [~] Every use: `find_references`: a class used as a call's qualifier (`Animal.new()`, `W.Widget.make()`) is referenced when the same file declares it; in a file that reaches it through `require` it gets no reference, and only the call to `make` resolves
- [~] Blast radius and context: `impact_analysis`, `build_context_pack`: same gaps as references
- [x] Exact text in strings: `hybrid_search` with a `"quoted"` query: each quoted or long (`[[…]]`) string that the prose filter keeps, listed as `path:line`

**Features: Code quality**

- [~] Dead code: `find_dead_code`, `mct-cli dead-code`: free global/local functions are candidates; table/module methods (`function M.f`) are skipped. A class table used only as a value (`setmetatable(o, Account)`, `M.Account = Account`) is used (`crates/mct-lang-lua/tests/unused/`)
- [x] Repeated code: `mct-cli duplicates`: Lua token source, listed under `supported_languages` (`crates/mct-lang-lua/tests/duplicates.rs`)

**Features: Structure**

- [x] Import graph: `get_dependency_graph`
- [~] File outline: `get_file_skeleton`: declaration line only; a one-line function is shown whole, then a placeholder
- [x] Declared dependencies in `get_indexing_status`: LuaRocks `.rockspec` `dependencies`; the `lua` interpreter entry is skipped

### Bash checklist (`bash`)

**Functions and methods**

- [x] Top-level function: both `f() {}` and `function f {}`
- [x] Nested function (named, inside a function): `function` with the outer function as parent

**Types and object-oriented programming**

- [x] Module / namespace / package: file `module`

**Fields, constants and variables**

- [x] Constant (module or global): `readonly X=…` and `declare -r X=…` → `constant`
- [x] Global / module-level variable: `variable`, `export`/`readonly`/`declare` too
- [ ] Local variable: `local x` is deliberately not indexed

**Relations**

- [x] Calls: every literal command, local or external
- [x] Imports: `source`/`.`; path and stem

**Features: Search and lookup**

- [x] Find a definition: `find_symbol`, `list_symbols`, `search_symbols`
- [x] Who calls / what is called: `find_callers`, `find_calls`
- [x] Every use: `find_references`
- [x] Blast radius and context: `impact_analysis`, `build_context_pack`
- [x] Exact text in strings: `hybrid_search` with a `"quoted"` query: each run of fixed text of a `"…"` string (between expansions) and each `'…'` or `$'…'` string that the prose filter keeps, listed as `path:line`; a heredoc body is not read

**Features: Code quality**

- [x] Dead code: `find_dead_code`, `mct-cli dead-code`: functions; a function run by `trap` is used (`crates/mct-lang-bash/tests/unused/`)
- [x] Repeated code: `mct-cli duplicates`: Bash token source, listed under `supported_languages`; every function and method the parser indexes has a callable span matching its symbol (`crates/mct-lang-bash/tests/duplicates.rs`)

**Features: Structure**

- [~] Import graph: `get_dependency_graph`: edges correct; the resolved `source` path is also listed as external
- [~] File outline: `get_file_skeleton`: declaration line only; a one-line function is shown whole, then a placeholder
- [ ] Declared dependencies in `get_indexing_status`

### PowerShell checklist (`powershell`)

**Functions and methods**

- [x] Top-level function: `function`
- [x] Nested function (named, inside a function): `function` with the outer function as parent
- [~] Lambda / closure assigned to a name: a top-level `$f = { … }` is indexed as `variable`, not `function`
- [x] Method: `method`, parent is the class
- [x] Constructor: `method` named after the class

**Types and object-oriented programming**

- [x] Class: `class`
- [x] Enum: `enum`
- [x] Enum members: `field` of the enum
- [x] Module / namespace / package: file `module`

**Fields, constants and variables**

- [x] Field / instance attribute: a class property is a `field`, `static` too
- [x] Global / module-level variable: `variable`; scope prefixes (`$script:`) stripped
- [ ] Local variable
- [ ] Parameter

**Relations**

- [x] Calls: every literal command or cmdlet
- [x] Imports: dot-sourcing and `Import-Module`
- [x] Constructor call (`new X()` / `X()`): `[X]::new(…)` and `New-Object X` give `calls X`, restricted to a class
- [~] Class extends class: heuristic, as in C#: the first base is `extends` unless it is named like `IFoo`
- [~] Implements interface / trait: heuristic, as above; the rest of the bases are `implements`

**Features: Search and lookup**

- [x] Find a definition: `find_symbol`, `list_symbols`, `search_symbols`
- [x] Who calls / what is called: `find_callers`, `find_calls`
- [~] Every use: `find_references`: a type literal (`[StorageZone]::Frozen`, `[Location] $x`) references a class or enum of its own file; one of another file (through `using module`) gets no reference
- [~] Blast radius and context: `impact_analysis`, `build_context_pack`: same gap as references
- [x] Exact text in strings: `hybrid_search` with a `"quoted"` query: each run of fixed text of an expandable string or here-string (between interpolations) and each verbatim string or here-string that the prose filter keeps, listed as `path:line`

**Features: Code quality**

- [x] Dead code: `find_dead_code`, `mct-cli dead-code`: functions and classes; a function run with the call operator (`& Invoke-Thing`) or exported with `Export-ModuleMember -Function` is used (`crates/mct-lang-powershell/tests/unused/`)
- [x] Repeated code: `mct-cli duplicates`: PowerShell token source, listed under `supported_languages`; every function and method the parser indexes has a callable span matching its symbol (`crates/mct-lang-powershell/tests/duplicates.rs`)

**Features: Structure**

- [~] Import graph: `get_dependency_graph`: edges correct; the resolved dot-sourced path is also listed as external
- [~] File outline: `get_file_skeleton`: declaration line only; a one-line function is shown whole, then a placeholder
- [ ] Declared dependencies in `get_indexing_status`

## Findings from this check

Each item is something the probes showed that no other record documented,
or that another record now gets wrong. Nothing was changed in code or in
the other documents.

**Observed parser and tool behavior (omissions, decisions and bugs):**

1. **PowerShell:** inside a `class` method or constructor, `$this.Radius = $r`
   is indexed as a top-level `variable` named `this`, once per assignment.
   The class has no symbol; these spurious variables are incorrect output.
   Other recursively visited expressions can still emit relations. (Fixed:
   no assignment inside a class body is a script variable.)
2. **Java:** `interface B extends A` gave no relation, while
   `class X implements A` and `class X extends Y` did. Kotlin, C#, PHP and
   TypeScript all record interface inheritance. (Fixed: it gives `extends`
   to an `interface`.)
3. **TypeScript:** an `abstract m(): T;` method and every member of an
   `interface` have no symbol (the abstract method now has one; interface
   members still do not). Java, Kotlin, C#, Go and PHP index interface
   members.
4. **Rust:** `impl Trait for T` records `implements Trait` from the file
   module, not from `T`. Asking what implements the trait gives the file,
   not the type.
5. **Java and PHP:** the checked `import`/`use` lines emit duplicate target names (PHP no longer does: one `imports` per `use` clause).
   They are not necessarily identical relations: their `RelationTarget` evidence
   can distinguish file imports from symbol imports. In the Kotlin fixture
   an additional import stays unresolved and
   `get_dependency_graph` lists it as a false external import.
6. **Rust:** a call inside a macro's arguments, such as `println!("{}", f(x))`
   or `vec![f()]`, gives no relation when `f` is imported. When `f` is in the
   same file, it gives `references`, not `calls`. `find_callers` misses
   these calls. The imported helper is **not** reported as dead code, because
   the import counts as a use. A qualified `util::helper_fn()` inside a macro,
   with only `mod util;` and no helper import, **is** a false positive.
7. **C++ and Go:** a C++ type used only to declare a variable (`Widget w;`)
   in another file than its declaration gives no relation, so the type is
   reported as dead code even though it is used (#440); a declaration in the
   type's own file references it. A Go declared type (`var w Widget`) and
   composite literal (`util.Widget{}`) reference their type, except through
   an aliased import (`db.Conn`).
8. **C#:** a struct used only as a qualifier (`Sku.Parse()`) gets an
   unresolved reference. The struct is reported as dead code. A static
   class used that way (`Helpers.HelperFn()`) is referenced.
9. **Dead code in Java, C# and Lua:** methods are never candidates. Java has no free functions, so its candidates are types.
   C# also has local functions indexed as `function`, which are candidates.
   Lua table/module functions (`function M.f`) are methods and are skipped;
   unused free global/local functions are reported. The class holding `main` (`Main`, `Program`) is reported,
   because only the name `main` is an entry point.
10. **`get_dependency_graph`:** in C++, Go, PHP, Bash, PowerShell and HTML,
    the checked local file imports can produce a path and a stem relation. One
    resolves, and the other is listed as an external import, so the
    resolved file also appears under "external imports". The edges are
    correct.
11. **Markdown:** `[[links]]` are `references`, not `imports`, so the
    dependency graph shows only `![[embeds]]`. Linked notes are not edges.

**Valid code the grammar rejects:**

1. **Kotlin** (`tree-sitter-kotlin-ng`): these one-line member forms
   without an explicit separator are syntax errors in the grammar:
   `class A { fun f() {} }`, `class A { val x = 1 }`, `object O { fun f() {} }`.
   The [official Kotlin grammar](https://kotlinlang.org/grammar/#classMemberDeclarations) permits an optional separator after a class member.
   The parser works around it. When a parse has an error, it puts a `;` in the space or tab before each closing `}` token that ends a member on its line, and reparses incrementally. The offsets stay the same, and a template's `${ … }` is never touched. It keeps the result only if it is clean. Error recovery can hide the rest of the file after the first missing separator, so it repeats this up to 16 times. A file with a real syntax error is still rejected. Before the workaround such a file contributed no symbols.
   Tests: `crates/mct-lang-kotlin/tests/one_line_bodies.rs`.
   A body with no blank before `}` (`class A {fun f()=1}`) is still rejected, because the patch has no byte to use.
2. **PowerShell** (`tree-sitter-powershell`): a constructor that chains to
   the base class, `B([int]$x) : base($x) {}`, is a syntax error in the
   tree-sitter grammar. This is valid [PowerShell constructor syntax](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_classes_constructors#constructors-for-derived-classes).

**Records that are now out of date** (reported, not edited):

1. `internal/corpus-progress.md`, C/C++ row: says namespace functions are
   indexed as methods and locals (`auto x = f()`, `T x(args)`) as symbols.
   Neither happens now: namespace functions are `function` with the
   namespace as parent, and locals have no symbol.
2. `internal/corpus-progress.md`, C# row: says file-scoped namespaces,
   `record`, `enum`, `delegate`, events, operators, indexers, destructors
   and local functions have no symbol, and attributes no relation. All of
   them are indexed now.
3. `internal/corpus-progress.md`, PHP row: said `new Foo()` and `#[…]`
   attributes have no relation. They give `calls Foo` and `references`; the row
   was corrected with the namespace-aware PHP extraction.
4. `internal/checklist.md`, Kotlin row: says no integration test or fuzz
   harness was added. [`lang-crate-base.md`](../../06-templates/lang-crate-base.md)
   says every crate has a fuzz harness now. The status note at the top of
   that file already warns that rows are historical; this is history, not a
   claim that the current harness is absent.

Additional checks found that C++ `new X()` and base-constructor initializers
emit no constructor-call relation; C# base initializers also emit no call to
the base constructor (calls in their arguments are still visited). These are
missing extraction, not incorrect output. Kotlin extension functions are
`method`, not `function`. Python `Enum` subclasses are `class` rows with no
member symbols. None of these observations changes parser code.

## Re-checking a cell

`mct-cli probe <file>` reports only counts. To see what a parser emits for a
construct:

1. Write a small file with the construct in an empty folder outside the
   repository, for example `/tmp/probe/sample.kt`.
2. Confirm it parses: `mct-cli probe /tmp/probe/sample.kt`. A failure
   alone does not establish a grammar bug: first establish that the input
   is valid and inspect the diagnostic (syntax, budget, grammar loading, etc.).
   Record a confirmed grammar limitation separately from missing extraction.
3. Index the folder: `mct-cli --root /tmp/probe init`.
4. List the symbols, with kind and lines:
   `mct-cli call --root /tmp/probe --tool list_symbols --args '{"path":"sample.kt","format":"toon"}'`
5. Check the parent of one symbol (duplicate names can yield several hits):
   `mct-cli call --root /tmp/probe --tool find_symbol --args '{"name":"area","format":"toon"}'`
6. Check relations: `find_calls`/`find_callers` take `function`, while
   `find_references`/`impact_analysis` take `symbol`. A graph query alone
   cannot distinguish a missing parser relation from unresolved evidence;
   inspect the walker or a disposable registry-level parser probe as needed.

To check a feature, use a folder with at least two files: one that defines
the symbols and one that imports and uses them. Run the tool on it:

- `mct-cli call --root /tmp/probe --tool find_dead_code --args '{"format":"toon"}'`
- `mct-cli call --root /tmp/probe --tool get_dependency_graph --args '{"module":"main.kt","format":"toon"}'`
- `mct-cli call --root /tmp/probe --tool hybrid_search --args '{"query":"\"some exact text\"","format":"toon"}'`
- `mct-cli --root /tmp/probe duplicates --no-excerpts`. The default
  thresholds are 6 lines and 40 tokens; a short copy is not a group. Lower
  them with `--min-lines` and `--min-tokens` to test small examples.

For a lasting check, add an assertion to the crate's `tests/parse.rs` or
`tests/corpus.rs` instead. A ❌ that is a known, accepted limit should be
an assertion labeled `Known limit:`, as the
[library module template](../../06-templates/library-module-template.md) asks.

The [PHP parser note](mct-lang-php.md) documents its security exception.

## Keeping this page current

- **New language:** add implementation/verification inventory rows, syntax
  and gap tables, and a checklist for a programming language; extend the markup
  tables for a markup/style language. Omit inapplicable checklist constructs.
- **Parser change:** update affected syntax/gap tables and checklist items,
  then recalculate overall and area scores in the same PR.
- **Implementation change:** update the inventory rows and affected syntax
  and gap tables. A gap that is fixed leaves
  the table; a new decision moves a gap to "By design" with its source.
- **Tool change:** a tool that gains or loses a language (a new token
  source for `duplicates`, literals collected by another parser, a language
  added to `BRACE_LANGUAGES`, a new manifest format) updates the feature
  support table, affected checklists or markup rows, and feature/area scores.
- **Model change** (a new kind, relation or column): update
  [What the index can hold](#what-the-index-can-hold), then the cells that
  now become possible.
