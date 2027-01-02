# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Upgrading from 0.4.0

- **Back up before running any command of the new version.** The first one that opens the index migrates it, `status` included, and no backup is made. Stop every MCP server and dashboard that uses the index, then copy `.mct-index/index.sqlite3` to a place outside `.mct-index/`. To go back, follow [ADR-063](docs/01-architecture/adrs/063-markdown-reparse-migration.md#upgrade-and-rollback).
- The index advances to schema migrations 41 to 59. Update every binary sharing an index before reopening it; older binaries cannot open the migrated database. The first reindex after the upgrade fills the stored relation candidates (11 s on a 130-crate project, median of 3 after indexing with 0.4.0); until then every relation reports no candidates.
- The index database is larger and a first `init` slower than 0.4.0 because candidates are now stored (see Changed).

### Changed

- Relation candidates are stored, as one set per distinct list of candidate symbols, and kept in step with each reindex, instead of being derived by a view on every read. On a 130-crate project (355,000 relations) `find_calls`, `find_path`, `build_context_pack`, `find_tests` and `impact_analysis` on common names such as `new` and `map` go from over a minute (or never finishing) to 0.01-2 s; the 1-file reindex is 0.5 s. Costs: `init` takes about 2.8x as long (24.5 s against 8.9 s), the index file is 13% larger, and a reindex of a file defining a very common name recomputes every relation to that name (6 s). The old view stays as `relation_candidates_view`, the oracle the stored data is tested against ([ADR-056](docs/01-architecture/adrs/056-stored-relation-candidates.md)).
- Relation queries, the dead-code check, import lookups and the duplicate-code tokenizer do less work on large indexes: candidates are read once per relation, the start filter is skipped when it cannot drop a relation, the planner statistics are refreshed once per index, connections keep a 64 MB page cache, and duplicate-code files are tokenized on every core.
- A reindex after a small change does less work on every language: the candidate refresh reads only the names the change reaches, and the Obsidian vault looks up each distinct import target once. The index on relation kinds holds only imports and inheritance, which makes a new index smaller (6% on this repository).

### Fixed

- Solidity: calls with options (`v.f{value: x}()`), uses of types, state variables, constants, enum values, and functions and errors as values, the names of `import {A as B}`, `using … for` and `override(A)` are recorded, and so are named return values and the variables of an `assembly` block, so find_callers, find_references and impact_analysis list them and a struct, enum or free function used only that way is no longer reported as dead code. A name reaches the contract, library or base the file proves, and `abi.encode` is external. A `library` is now a `class` instead of a `module`, and `get_file_skeleton` and `get_project_overview` still list its functions. The next reindex after the upgrade parses Solidity files again (migration 61, ADR-073).
- Rust: uses of constants and statics, imported functions used as values, and the traits and types in generic bounds and `where` clauses are recorded, so find_references and impact_analysis list them. A name behind `use m::T as U` reaches `T`, `use m::*` and `use m::{self}` import the module, `<T as Tr>::f()` reaches the trait's `f`, and an item declared in a function belongs to it. Files with `safe fn` in an `extern` block, `S { q, .. } = w`, a turbofish in a struct pattern or an attribute on one of its fields are no longer rejected. The next reindex after the upgrade parses Rust files again (migration 60, ADR-072).
- Ruby: a call without receiver, arguments or parentheses (`run`), calls in default values, `map(&:name)`, every constant use, aliases, members and methods of `X = Struct.new(…) do`, and fields and constants set by `||=` or multiple assignment are recorded, so find_callers and find_references list them and a function or class used only that way is no longer reported as dead code. A call on `self` reaches the method its class defines. The next reindex after the upgrade parses Ruby files again (migration 59).
- R: calls in default values and assignment targets (`x[[f(i)]] <- v`; `f(x) <- v` calls `f<-`) are recorded, and a function or class of the file named without a call, or a function given to `lapply`, `do.call` and the like, is a reference, so find_references lists it and it is no longer reported as dead code. A call reaches the nested function, function of the file or `self$` method its scope proves, and `stats::f` is external. The next reindex after the upgrade parses R files again (migration 58).
- R: `setMethod`, `setClass`, `setGeneric` and `R6Class` are read with named arguments too; `setReplaceMethod`, `setClassUnion`, S7 (`new_class`, `new_generic`, `method(g, A) <-`) and generators of another name (`.A <- setClass("A")`) are found. An unnamed `representation("Base")` entry is a parent and not a field, and a data.table column (`:=`) is no variable.
- Python: a bare call such as `open(path)` no longer resolves to a method of the same name in the file (`Store.open`); only code directly in a class body reaches a method by its bare name, and a nested function or class is found only from the scopes that reach it. The next reindex after the upgrade parses Python files again (migration 57).
- Python: a class or function read by name in any expression (`Color.RED`, `Repo.load()`, `raise Failure`, `x is Color`, a default value, `case Point():`) is a reference, so find_references and impact_analysis list it and it is no longer reported as dead code. Generic bases (`Repo(Base[Row])`) are in the type hierarchy, and `metaclass=` and the types of a `type` alias are references. A property setter's parameters, `match` captures, starred and `with … as (a, b)` targets, and names only a `global` statement binds are found by name.
- PowerShell files are no longer rejected for valid syntax the grammar cannot read: an empty `{ }` argument, `$PSScriptRoot/x.ps1` and other paths that start with a variable, bare words in argument lists, dotted or generic base classes, `: base(…)`, attributes on enums and values, `OutputType([T], ParameterSetName = …)`, `1MB`, `.Where(…)`, `.ForEach(…)`, `-bor` in method arguments, `??`, `? :` and more. An `else` on the line after `$x = if (…) {…}` is no longer recorded as a call.
- PowerShell: `. $PSScriptRoot/x.ps1`, `Import-Module "$PSScriptRoot/x.psm1"` and `using module ./x.psm1` import that file, and `${Name}` is found as `Name`. The next reindex after the upgrade parses PowerShell files again (migration 56).
- Indexing no longer slows down out of proportion on projects with minified or bundled JavaScript, or with many imports through a path alias (`@/`, `#`). Storing the relation candidates tested every same-named symbol of a file for each candidate, and every JS/TS file for each alias import. Editing a PHP file without a namespace no longer recomputes every relation to the global namespace. The stored candidates are the same.
- TypeScript: files are no longer rejected for valid syntax the grammar cannot read: an import type inside another type (`import('x').T[]`), `export type *`, `export … with {}`, `<const T>`, `<in out T>`, `accessor` fields, type keywords used as names (`abstract: string`, `i < unique.length`) and a bare `&` in JSX text. A real syntax error is still reported.
- TypeScript: `declare function`, `declare const`, the methods of a `declare class`, and what `declare module` and `declare global` declare are found by name, so `.d.ts` files are no longer nearly empty. The variables of a `namespace` are its fields, and the types in an abstract method's signature are references from that method. An overload signature no longer counts as a use of its function, which hid unused overloaded functions from the dead-code check. The next reindex after the upgrade parses JS/TS files again (migration 55).
- CSS files are no longer rejected for valid syntax the grammar cannot read: unquoted URLs, `!important` with a space, a named or ranged `@container` or `@media`, `.theme &`, fractional keyframes, `{}` or empty custom property values, `@page :first`, non-ASCII class names, IE hacks, Tailwind 4 directives and more. An unclosed block, bracket, string or comment is still a syntax error.
- CSS: the classes, ids and elements inside `:is()`, `:where()`, `:not()`, `:has()`, `:host()` and `::slotted()` are found by name. `@property --x` defines `--x`, a quoted animation name is the same as a bare one, and `::highlight(x)` no longer records an element `highlight`. A comment in a selector list is no longer recorded as a rule. The next reindex after the upgrade parses CSS files again, the rejected ones included (migration 54).
- PHP: a call on a typed property of the same class (`$this->repo->save()`, `self::$repo->save()`) or on a typed closure parameter reaches the method of that class instead of every method of that name.
- PHP: reading a constant, a class constant, an enum case or a static property is a reference to it. Before, `Status::Paid` referenced only `Status`, and `LIMIT` nothing. The next reindex after the upgrade parses PHP files again (migration 53).
- Objective-C headers are indexed. A `.h` file with an Objective-C directive (`@interface`) or an unconditional import of Foundation, UIKit, AppKit or Cocoa goes to the Objective-C parser instead of being rejected by the C++ one. A header with any other `#import`, which C and C++ accept too, does so only when the C++ parser cannot read it.
- Objective-C files are no longer rejected for annotation macros (`NS_ASSUME_NONNULL_BEGIN`, `NS_SWIFT_NAME(x)`, a project's own `X_DEPRECATED`), `NS_ERROR_ENUM` and similar enum macros, or an `#if` that splits a statement. When only one branch of each `#if` can be read, the others are not indexed.
- Objective-C instance variables of an `@implementation`, members inside `#if`, `@import`, and protocols adopted by a category or class extension are indexed. `@selector(…)`, `self.property`, and the types in method signatures and properties are references, and `#import "x.h"` depends on that file. A type parameter (`Box<T>`) is no longer an adopted protocol, and `id<P>` and `@protocol(P)` are references to `P`.
- In C and Objective-C, a function or global named behind `&`, a cast or `? :`, and in Objective-C also as a message argument or in a collection literal, is a reference, so `find_dead_code` no longer reports it.
- A call to an Objective-C method declared in a header and defined in a `.m` resolves to the definition, so `find_calls`, `find_callers` and `impact_analysis` with `depth` go on through it. A class method (`+`) is not the definition of an instance method (`-`) with the same selector, and a declaration without its own definition stays listed beside the other one.
- A `static` function or variable of a `.m` file is no longer the target of a call or reference in another file. When a C or C++ source file also defines the function a header declares, the Objective-C declaration and definition stay ambiguous.
- Upgrading Objective-C, C and C++ projects: the next reindex parses `.m`, `.c` and `.h` files again, the rejected ones included (migration 52).
- Markdown files are no longer rejected for a place the grammar cannot read, such as a heading on a last line without a newline or a table delimiter row right after table rows. Only a NUL byte is a syntax error.
- Standard Markdown links and link reference definitions to a local `.md` file are references to that note, and `[text](#part)` is a reference to that heading of the same note, numbered as GitHub does when headings repeat (`#added-1`). A repeated heading is told apart by its parent heading; two with the same text and parent stay ambiguous. The anchor of a link to another note, HTML `id` anchors, and links to other file types are not resolved.
- Markdown heading names no longer include the closing `##`. Frontmatter is read after a byte order mark, and its comments, blank lines and quoted commas no longer end up in, or cut short, titles, aliases and tags.
- Upgrading Markdown projects: the next reindex parses the Markdown files again, the rejected ones included (migration 51).
- HTML files with template tags the grammar cannot read (`{% if a > b %}`, `{% if a == b %}` inside a tag, `{# a -> b #}`) or loose text (`a > b`, `a & b`) are indexed instead of rejected. Broken markup is still a syntax error.
- The classes of an HTML element without an `id` are references of the nearest element that has one, or of the file. Template tags inside a `class` value are no longer recorded as class names.
- Functions called from an inline `<script>`, or as `window.name()`, have the page as a caller, so `find_dead_code` no longer reports them. A name the page declares itself, or imports from a package or a URL, is not linked to a function of another file, and an imported name is linked to the file it is imported from. The same holds for modules loaded with `import()` and for functions called through a module (`m.save()`). Module files an inline script imports or loads are in the import graph.
- `<link rel="preload stylesheet">` is an import.
- Upgrading HTML projects: the next reindex parses the HTML files again, the rejected ones included (migration 46). Pages record more relations: on the test pages, 1,210 instead of 703.
- Go files that use `new(expr)` (Go 1.26) are indexed instead of rejected.
- Go imports and `pkg.Name` uses resolve by full import path when the project has a `go.mod`. A call into a third-party or standard package no longer resolves to a local package with the same last path element, a method of an imported type from another module no longer resolves to a local type of the same name, a `package main` generator is not part of the package beside it, and packages that share a name (`v1`, `store` and `store/v2`) are told apart. `get_dependency_graph` lists every imported package of the repository, and shows one of several files as its directory. On two projects of 543 and 2,513 files it went from 36 of 405 and 95 of 1,649 package imports to all of them, and from 35 and 282 false edges to none.
- Go calls with explicit type arguments (`pkg.Map[int](x)`) resolve through the import or the file's own package, as calls without them do. With one plain type argument and no or several arguments (`pkg.Map[int]()`) they are listed as references, not calls.
- Go constants, variables, functions used as values, and types named in interface methods, closures, type declarations and expressions are references. `find_dead_code` no longer reports them, nor `init`.
- Known limits for Go: a package variable, constant or type that another file declares, with a name that an import of the file may bind (`store` beside `go-store`, `yaml` beside `goyaml.v2`, `v2` beside `api/v2`), has no recorded uses in that file and calls through it are unresolved; an imported package whose name differs from its path in an unusual way (`package yaml` in `goyaml`), and a method on a value whose type the syntax does not state, can still resolve by name to an unrelated local symbol.
- `get_project_overview` no longer lists the package's `module` row of a Go file beside the file's own.
- Upgrading Go projects: the next reindex of the whole project parses the Go files again when the project has a `go.mod`. Without one, run `mct-cli init --force`.
- Godot projects in one repository no longer resolve names into each other. Autoloads, `class_name` globals and members are looked up inside the nearest `project.godot`; files under no `project.godot` stay visible to every project. On a collection of 140 projects, relations with a candidate in another project went from 723 to 0, and relations with several candidates from 889 to 331. Other languages keep their candidates. Migration 45 records each file's project and makes the next reindex parse GDScript files again, the rejected ones included. After adding, moving or deleting a `project.godot`, run `reindex --force` to root the `res://` paths of unchanged files again (ADR-057).
- GDScript files that use `$%Name`, or identifiers with non-ASCII letters (`año`, `имя`, `名前`), are indexed instead of rejected. Accents written as separate characters work for U+0300 to U+036F. An identifier with a combining mark that Unicode does not class as alphabetic, such as a virama, a nukta or a Thai tone mark, still rejects the whole file. `uid://` paths in `preload`, `load`, autoloads and the main scene link to the scene or resource that declares the uid; the uid of a script does not resolve. `project.godot` imports its main scene, and its skeleton lists the autoloads.
- `find_symbol`, `list_symbols` and `build_context_pack` say when an empty answer may be incomplete because files failed to parse.
- Indexing no longer slows down with the square of the files that share a name when relations name their target's file, such as links between `README` notes. With 2,000 of them, `init` takes 1.1 s instead of 3.9 s and a one-file reindex 0.3 s instead of 3.0 s. The candidates are the same in every language.
- Storing the candidates of relations is faster in every language: locals of other files are no longer tested, and like relations of different files share one evaluation. `init` executes 2% to 43% fewer instructions on 16 projects, with the same candidates.
- Dart calls with type arguments (`f<T>()`, `x.f<T>()`, `T<A>.name()`), delegating constructors and the calls of top-level variable initializers are recorded. Types, annotations, tear-offs, constants, and members read as `name`, `T.name` or `this.name` are references, so `find_references` lists them and `find_dead_code` no longer reports what they use. A call or a supertype is qualified by its type, import prefix or SDK import when the file proves it, so about three times as many calls resolve to one definition on a large codebase. An import prefix (`ui.Paint()`) is no longer taken for the type.
- A Dart named constructor is indexed as the member `name` of its type instead of a symbol called `Type.name`. `find_symbol`, `find_callers`, `find_calls`, `find_references`, `find_path`, `find_tests`, `impact_analysis` and `build_context_pack` accept `Type.member`, in every language, when no symbol is named so as written. Migration 44 makes the next reindex parse Dart files again; the index of a Dart project grows by about 50% to 90%. Its first `init` takes about 10% to 25% longer, or less time than before in a large project that mixes languages; a reindex after editing a large file can take about twice as long.
- C# files that use C# 13 to 15 syntax or `#if` directives inside a declaration or an expression are no longer dropped: on dotnet/aspnetcore, 181 of the 184 files that failed are indexed. Code in every `#if`, `#elif` and `#else` branch is indexed, and overloads that share one body are each a symbol; a file with a branch that cannot be read is reported as failing. `extension` blocks and `union` types are indexed. The type arguments of `new` (`Row` in `new List<Row>()`) are references, and the name of a tuple element no longer is. Run `mct-cli init --force` once: files that have not changed keep the symbols and references of the earlier version.
- C and C++ files are also no longer dropped for Clang thread-safety annotations (`GUARDED_BY`, `LOCKS_EXCLUDED` and the rest), `LIFETIMEBOUND`, `*_API` and `*_EXPORT` macros, Boost.Test suite markers or `WITH_LOCK(m, return x)`. A type, variable, function or call that only shares a macro's name keeps its symbol and relations. A class behind an export or `LOCKABLE` macro is no longer read as a function without its name. Run `mct-cli init --force` to parse files already recorded as failing.
- C and C++ files are no longer dropped from the index because of annotation macros (`UNUSED`, `NORETURN`, `__cdecl`) `for_each_x(...)` loop macros or `struct` type arguments (`container_of`, `list_entry`). The next reindex retries the files an earlier version rejected. `find_callers`, `find_calls`, `find_references` and `impact_analysis` now say when files that failed to parse may make their answer incomplete.
- Swift files with a line starting with a binary `*` or `%` parse again. A leading `===` is still reported as a syntax error.
- Java files with qualified record patterns, decimals with leading zeros or raw NULs are indexed instead of rejected.
- Same-named Java types of different packages are told apart by the import, the qualified name or the file's own package. Types used only as a qualifier, in a record pattern, a bound, a type argument or an annotation are no longer reported by `find_dead_code`.
- Upgrading Java projects: the next reindex parses the Java files again, the rejected ones included (migration 47).
- JavaScript and TypeScript imports of same-named files in different directories (`./lib.js` in two packages) resolve to the imported file instead of being ambiguous, in the dependency graph too. An import from a URL is external and no longer resolves to a local file.
- Names bound by `require` resolve to the required module, as `import` ones do. A name that the required file only re-exports is now unresolved.
- Functions assigned to a prototype, to `this`, or, outside functions, to an object or a property of an object literal are methods with their own calls. Before, their calls belonged to the file.
- `find_tests` and `impact_analysis` find tests written as `test("…", () => {})` or `it("…", () => {})`; each is a function named after its title. A callback passed by name (`test("…", check)`) is not read as a test.
- Upgrading JavaScript and TypeScript projects: the next reindex parses their files again (migration 48).
- Kotlin files with syntax the grammar cannot read are indexed instead of rejected: soft keywords used as names (`!final`, `open(x)`, `set or bit`), `suspend { }` lambdas, `= []`, `String?::plus`, constructor modifiers on their own line, annotated setters, `$$"…"` strings, `when` guards, context parameters and several `@file:` annotations on a line.
- Kotlin calls after a prefix operator (`!ready(x)`), generic calls with one argument (`load<User>(id)`, `run<Unit> { }`) and infix calls (`a until b`) are recorded. They had no caller before.
- Kotlin objects, enum entries, constants and types used only by name (`Factory.make()`, `Color.RED`, `object : Base() { }`) are references, so `find_dead_code` no longer reports them. A bare call directly in a method (not in a lambda or a nested class) of a method its class declares, with that number of arguments, resolves to it, also when a function of the same name is imported.
- The members of a Kotlin class that delegates an interface (`class A(b: B) : B by b { … }`) are indexed; they were lost. The class implements that interface, and calls in a class header (`: Base(size())`, `: B by make()`) are recorded.
- Upgrading Kotlin projects: the next reindex parses the Kotlin files again, the rejected ones included (migration 49).
- Lua calls resolve to the binding in scope: a local function, a parameter, a cached global (`local type = type`) or a member of a table of the file (`M.f()`), not to every definition with that name in the project.
- Lua functions used by name are references, so `find_dead_code` no longer reports them: `local f = function` values, locals assigned a function later, members (`register(M.f)`, `util.f`), operands (`a or f`), and classes read as tables or named before their `__index` line.
- Lua local functions with the same name in different functions are told apart, also inside `M.f = function` and table functions, which are now the parent of what they declare.
- Lua calls inside `f(a)(b)`, `(f or g)(x)` and assignment targets (`t[f(x)] = v`) are recorded; they were lost. `M["name"]` is the member `name` of `M`.
- Upgrading Lua projects: the next reindex parses the Lua files again (migration 50).
- `find_dead_code` says when files failed to parse, since a candidate may be used there.
- A stale "not yet supported" language issue is cleared once a parser exists for the file.
- `.build/`, `.astro/`, and an untracked `dist/` next to a `package.json` in a git checkout (re-include with `!dist/`) are no longer indexed. Tracked `dist/` files stay indexed.
- Upgrading: a normal reindex drops the newly excluded files and the stale language issue. Files already recorded as failing are parsed again only after `mct-cli init --force` (MCP: `reindex` with `force=true`), which re-parses every file.
- A file with a syntax error is no longer parsed again on every reindex while its content is unchanged (migration 41).

### Removed

- Removed the root `examples/` directory from version control. It remains available for local indexing tests.

## [0.4.0] - 2026-12-10

This release expands and improves core functionality across the file catalog, duplicate review, agent integration and dashboard. It adds searchable classification for 209 file formats, per-file duplicate decisions, skill registration for five coding agents and partial-block search in the dashboard. Parser, dependency resolution and query-cache improvements also make analysis more accurate and results more reliable.

### Known limitations

- PHP 8.5 `final` promoted constructor parameters are rejected by the published PHP grammar. Other promoted parameters remain supported.
- Markdown block quotes nested beyond the scanner state limit now parse with limited stored nesting state instead of reporting a syntax error.

### Upgrading from 0.3.2

- The index advances to schema migration 36. Update every binary sharing an index before reopening it; older binaries cannot open the migrated database. Run `mct-cli --root <project> reindex --force` to refresh it.
- Review decisions use format version 4 once a per-file decision is recorded.

### Added

#### Languages and frameworks

- Language indexing now supports C, Objective-C, Swift, Ruby, Dart, Solidity, R and Godot GDScript (#628).

- Vue single-file components and Astro files are indexed; Astro client scripts and framework convention exports are recognized. Next.js Pages Router and root files are treated as entry points, and Angular component templates and styles are connected to their components (#664, #679, #680, #685).

- JavaScript analysis recognizes jQuery plugins and treats calls to Lodash, Underscore, GSAP and Modernizr as external where applicable (#681–#684).

- Parsers record function parameters as variables of their function and qualified names as symbol aliases. C, Objective-C and Swift also provide token sources for duplicate detection (#704, #707, #708).

#### Library indexing examples

- Added application-owned indexing examples and focused checks for React, Angular, Vue, Astro, Next.js, Nuxt, SvelteKit, Express, Fastify, Django and Flask, plus Handlebars, EJS and Pug templates (#729, #730–#746, #748–#749, #759–#762).

- Added examples for jQuery, Lodash, Underscore, GSAP and Modernizr; Python examples cover Requests, urllib3, boto3, cryptography, cffi, packaging, typing-extensions, certifi, idna, charset-normalizer, PySide6, pygame, Kivy, CustomTkinter and Dear PyGui (#750–#758, #763–#774).

- The example suite checks representative library relations and cross-file imports. Its results describe those cases only: some relations remain unresolved, some tests use mocks or stubs, and the suite does not establish exhaustive library support or test graphical rendering and browser builds. The release recorded observations and limits in `examples/library-indexing/PROGRESS.md`.

#### Analysis and dependencies

- MCP analysis: `type_hierarchy` follows parent and child types, `find_tests` finds tests covering a symbol or path, `find_path` finds the shortest call path between two symbols, and context packs can include multiple symbols. Diff impact analysis maps Git changes to definitions, callers and tests.

- `mct-cli compare-index` compares two indexes by identity rather than database row ID.

- Dependency analysis reads Python `pyproject.toml` and `Pipfile` declarations, as well as Maven, Gradle, vcpkg, Conan and Apple dependency manifests.

- HTTP analysis links supported client requests and other HTTP uses to declared routes, including integrations for Rust, Java, Kotlin, C#, Go, Python, JavaScript, HTML, Bash, Lua and C++ (#561).

- Production files no longer resolve a name into a fixture solely by name. Analysis also explains why affected files are considered tests and why an ambiguous relation remains unresolved.

#### Local dashboard and Obsidian

- Local dashboard: redesigned the interface, findings lists and duplicate comparison, with a first-visit overview, clearer navigation and settings, responsive layouts, improved contrast, touch targets and reduced-motion support (#728, #720–#727). Dependencies are now available from Files.

- Local dashboard: browse and filter findings, review dead code and duplicate groups, copy AI-ready evidence or entire finding lists, and configure page size. Source views and duplicate comparisons show the relevant code; the dashboard also supports editing ignore rules and opening paths in the file explorer.

- Local dashboard: Obsidian notes have a searchable reader and graph, filters by type, folder and relation, and support for deeply nested notes. The graph searches as you type; notes and graph rendering have been improved for larger vaults (#699, #700).

- Local web server: uses a remembered per-project localhost port, follows reindexing without restarting and supports configurable idle timeouts and live updates. Settings are persisted in `.mct-index/web-settings.json`.

- Generated Obsidian notes mirror the source tree, with disambiguation for naming collisions (#698, ADR-054).

#### Indexing, storage and integrations

- Full reindexing parses files on bounded worker threads while keeping a single SQLite writer. `MCT_INDEX_WORKERS` controls the worker count; setting it to `1` uses sequential parsing (#635).

- `mct-cli clean` reports index storage by default. With `--yes`, it checkpoints and compacts the database; optional flags cover generated Obsidian files or the index. Review decisions are retained unless explicitly included.

- A local incident log under `.mct-index/errors/` records indexing failures, failed MCP operations and dashboard conflicts for diagnosis (#579).

- Python: a function decorated with cffi's `@ffi.def_extern()` (the Python side of an `extern "Python"` callback) stays a `find_dead_code` candidate with a `possible entry point (cffi, def-extern-callback)` note, since C code calls it and no Python source names it (ADR-027).

- Path catalog: every file the index walks, source or not, gets a row with its category, format, size and the evidence for its classification. That covers PDF and Office documents, images, audio, video, fonts, 3D and CAD files, archives, binaries, mail and more, across 20 categories and 209 formats. The MCP tool `find_files` and `mct-cli files` list them by `query` words, `path`, `category` and `format` (aliases such as `jpg`, `tgz` normalize), paged in path order, without reading file contents. `get_indexing_status` and `mct-cli status` count files per category. Doubtful suffixes (`.ts`, `.dot`, `.ttc`, `.obj`, `.key`, `.db`, `.tif`, `.fig`) are settled from the parser and at most 4096 bytes of the file. Schema migration 36 adds the empty table; the next ordinary reindex fills it (#629, ADR-052).

- Duplicate groups can be reviewed per member (file): each member resolves its own decision or takes its group's, whichever is later. `find_duplicate_code` and `mct duplicates --reviewed` hide a group only when every member is hidden, and `find_duplicate_code` reports `reviewed_members` and each member's state. `review-decisions.toon` becomes version 4 only once it holds a member decision (#263, ADR-049). The dashboard review panel picks "All files" or one file (A, B …); a state filter finds a group through any member.

- `mct-cli skills-register` installs the bundled `mct-*` skills for each detected coding agent (Claude Code, Codex, Cursor, Copilot, OpenCode), or for those named with `--agent`; `--dry-run` shows the plan and modified templates are kept unless `--force`. `mcp-register --agent` writes each agent's MCP configuration, and the MCP server now offers the skills as prompts (#560).

- Dashboard: the Duplicates page can search for repeated blocks inside functions, the search of `mct-cli duplicates --partial-blocks`. It runs when you ask for it, in the background, and lists each block with its file, line range and function; a location opens the file at those lines. The panel says when the list is partial because a budget ran out or because the index is incomplete.

### Fixed

- Local dashboard and server: keep unsaved review drafts when a revision refreshes, reject reviews of stale findings and avoid displaying source lines from files changed since indexing. Findings load from a consistent index generation (#604).

- Local web server and notes: serve connections concurrently and reload snapshots in the background; reuse unchanged notes and graph layouts, reduce graph payloads and pause graph work while the browser tab is hidden. These changes improve responsiveness for larger vaults.

- Python: `super().m()` in a method calls `m` on the class's base, so it is qualified by that base. With one project base it resolves to the base's method or the nearest ancestor's. With an imported base it has no project candidate, and with no base it is external (`object`). Before, it listed every project method named `m`, the caller's own included (`super().closeEvent(event)` in a Qt window was `ambiguous` with the window's own `closeEvent` as its only candidate). Several bases, `super(C, self)` and a file that binds `super` keep the old name evidence.

- JavaScript/TypeScript: `export default name` and `export { name }` name a binding of the file, never a member, so they resolve to the file's own declaration. Before, a field of the same name in another file's interface (for example the `products` field of a `declare module 'fastify'` augmentation, next to `export default products` in a route plugin) made the row `ambiguous`. `export default ns.name` still sees members.

- JavaScript/TypeScript: a relative spec with a dotted stem and a `.js`/`.mjs`/`.cjs` extension, such as a Svelte 5 rune module (`./cart.svelte.js`), names that file's module. `export { addToCart } from './cart.svelte.js'` now gives a dependency-graph edge; before, only an import with a binding did. A dotted spec without a script extension (`./Card.svelte`, `./data.json`) is still an asset.

- Python: a method of the enclosing class used as a value through `self`, such as a GUI callback (`clicked.connect(self.on_save)`, `command=self.on_go`, `bind(on_press=self.pressed)`), records a `references` relation qualified by the class, the evidence a call `self.on_save()` gets. An inherited method, a plain field and another object's attribute still record nothing.

- Python: a caught exception type is a use of it. `except E:`, `except (A, B) as e:`, `except* E:` and `except A, B:` record a `references` relation from the enclosing function, so an exception class that is only caught is no longer a `find_dead_code` candidate.

- `get_indexing_status` lists file references that match a file only with other letter case. They stay unresolved because they break on Linux (#567). A Bash `source` through a variable (`$LIB_DIR/x.sh`) no longer guesses a repository file.

- An `@/…` import resolves through the `@` alias of the nearest `vite.config.*` or `webpack.config.*` (`resolve.alias`, a literal path or `path.resolve(__dirname, …)`); a tsconfig `paths` entry for `@/*` wins over it (#563, ADR-050). Schema migration 32 reparses those configs.

- A JS/TS import binding from a bare specifier that names a workspace package (`import { Button } from '@acme/ui'` with `"name": "@acme/ui"` in a `package.json`) resolves only inside that package. A destructured CommonJS `const { Button } = require('@acme/ui')` binds the same way. Packages the repository does not hold keep the module-name rule (#563, ADR-048). Schema migration 31 reparses JS/TS files.

- A quoted C/C++ `#include` found only through an include directory a `CMakeLists.txt` declares literally (`include_directories`, `target_include_directories`) resolves there; a header next to the includer still wins (#563, ADR-047). So do `-I`/`-iquote` flags of a `compile_commands.json`, for files in the compiled file's directory. Schema migration 30 reparses C/C++ files.

- A Rust `use alias::…` resolves through a renamed path dependency (`alias = { package = "real", path = "../real" }`) to that crate's files, only inside the declaring package (#563, ADR-046). Schema migration 29.

- A `#…` import resolves through the nearest `package.json` `imports` map (wildcard, exact and condition keys; a `.js` target also finds its `.ts` source) (#563, ADR-045). Schema migration 28 reparses JS/TS files.

- A root-relative HTML link or CSS `@import` (`/site.css`) resolves under the web root its app declares: `static/` next to a `svelte.config.*`, `wwwroot/` for an ASP.NET web SDK `.csproj`, else `public/` as before (#567, ADR-044). Schema migration 27 reparses HTML and CSS files.

- Index: a Rust import of a package whose directory has another name (`use grep_searcher::X` for `crates/searcher/`) now resolves through the package's `Cargo.toml` name (#374). A TypeScript/JavaScript `@/` import resolves through the nearest `tsconfig.json`/`jsconfig.json` `paths`, following relative `extends`. `get_indexing_status` lists each config read and any it could not parse (#563, ADR-043). Schema migration 26 reparses JS/TS files.
- Query cache: a reference reply now lists the hit count and up to three locations, expires after 15 minutes, and is never sent while a page file differs from its indexed revision (saved but not yet reindexed). An explicit `cache:false` after a reference reply is counted as a recovery in the cache stats (#188).

- An HTML link or CSS `@import` whose `../` path climbs above the repository root (`../../other-repo/x.css`) is now `external`, with no path stored, instead of unresolved (#567).

- Bash: `coproc NAME { …; }` and `coproc { …; }` no longer end the enclosing function at the `coproc` line. tree-sitter-bash 0.25 misreads them with no error; the parser now reparses with the `coproc [NAME]` prefix blanked, so the body's calls belong to the function and its closing `}` is no call (#79).

- `mct-cli duplicates` now applies the rules of nested `.gitignore` files that `.mctignore` imports, as the dashboard and the other commands do. A path excluded by such a rule after indexing is no longer reported, and its cached report is not reused.

## [0.3.2] - 2026-11-13

This release is mostly about the dashboard and about large Obsidian vaults. Notes now render the way Obsidian renders them, the notes graph shows every note at once and stays readable, and the dashboard can close itself when you stop using it. A few fixes also make the dead-code and duplicate reports more accurate, and releases now come in more formats.

### Upgrading from 0.3.1

- The index moves from schema version 14 to 17 and reparses indexed files. Update every binary that shares an index before reopening it: older binaries cannot open the migrated database. Run `mct-cli --root <project> reindex --force` to refresh the index.
- `mct-cli web` now closes itself after 30 minutes without use. Pass `--idle-timeout <minutes>` to change that for one run (`0` means never), or set it under Settings in the dashboard. A saved setting applies when you do not pass the flag.
- `format::find_dead_code_toon` was removed from `mct-mcp-server`. Nothing in the repository used it, but it was public, so code that called it directly will stop compiling.

### Added

- Symbol queries can report declaration signatures, parameters, visibility and modifiers when the language parser provides them. Context packs also include declaration details.
- Symbol relations can record override relationships and more precise evidence about imports, receivers, scope and external calls.
- Language parsers index more declarations and relationships, including Go fields and package values, Python module values and instance fields, TypeScript parameter properties and decorators, Kotlin top-level declarations, and C++ constants.
- `mct-mcp-server --exit-idle <VALUE>` (or `MCT_EXIT_IDLE`) makes the process exit after that long without a request that uses the index. It is off by default, because an MCP client does not restart a server that has exited. Dashboard Settings, under Background use, has the same choice ("Close MCP servers after no use"); running servers pick it up within a minute.
- `mct-cli clean` reports the storage of `.mct-index/` entry by entry and changes nothing unless `--yes` is given. With `--yes` it compacts the index database; `--obsidian` also deletes the Obsidian vault, and `--all` deletes the folder except lock files and review decisions (`--include-reviews` deletes those too). It refuses to run while an MCP server or `mct-cli web` keeps the index up to date.
- `scripts/unix/clean-merged-worktrees.sh` runs `cargo clean` in each linked worktree whose branch is merged into `origin/main`, skipping worktrees with a running process in them. `--dry-run` lists what would be cleaned.
- Dashboard: Obsidian notes render with their own syntax: callouts, wikilinks with aliases and sections, embeds, tags, footnotes, task lists, tables and highlighted code. Raw HTML in a note is shown as text, never run.
- Dashboard: the notes graph draws every note at once, even in vaults of thousands of notes. Notes are coloured by community, hubs are labelled, and display and force sliders let you tune the layout.
- Dashboard: selecting a note lights up the notes it connects to and fades the rest. A graph-only view gives it the full width, with the note opening beside it. The graph search finds a note as you type.
- Dashboard: a Settings page section for background use. You choose how long the server stays up without use (5 minutes to 3 hours, a custom value, or never) and how long the page keeps checking for a new index while untouched.
- Dashboard: your theme, language and those two times are remembered. They are saved in the browser, shared between projects, and also written to `.mct-index/web-settings.json` so they survive cleared site data and a restart. The theme defaults to your system setting and the language to English, unless your browser lists Spanish first.
- Dashboard: dead-code candidates can be filtered by the project's own folders, and the list shows the total with a link to clear the filters.
- Dashboard: findings are renumbered when the exclusion rules change, and the project logo is the favicon and header brand.
- Releases ship a native Windows on Arm archive (`windows-arm64`), and `install.ps1` picks it on an Arm machine.
- Releases ship static musl archives for Linux (`linux-x86_64-musl`, `linux-arm64-musl`) that run on Alpine and on distros with an older glibc. `install.sh` picks them on a musl system, and `MCT_LIBC=musl` forces them.
- Releases ship `.deb` and `.rpm` packages for Linux x86_64 and arm64. They install `mct-cli` and `mct-mcp-server` into `/usr/bin` on Debian and Ubuntu, and on Fedora, RHEL and openSUSE.

### Changed

- `mct-cli web` stops by itself when nobody is using it. Only your own input and normal requests count as use. The page's automatic checks do not keep it alive, and the page stops making them while the tab is hidden or untouched.
- The dashboard serves several connections at once and reloads its snapshot in the background, so a slow tab no longer delays the others.
- Large vaults load faster. The Obsidian vault is published note by note, unchanged notes are reused on a rescan, note bodies are searched from the snapshot at any vault size, and the notes graph sends its edges as positions instead of names.
- The graph layout is computed once and reused when you come back to it, and it pauses while the tab is hidden.
- Duplicate groups name their members more clearly and count files across the whole group, not only the members the list previews.

### Fixed

- Dashboard: a graph node no longer draws a label box on each of its neighbours, which buried hubs under overlapping labels.
- Dashboard: tags in a note's body are read the same way as links, so tags inside code are ignored.
- Dashboard: a connection slot is freed even when a request thread panics, and a failure to start a thread is reported.
- Dead code: a function that only calls itself is now reported as a candidate. Rust and JavaScript or TypeScript also record type uses and functions used as values, so code that is used no longer shows up as unused. On this repository the candidates dropped from 206 to 90.
- Duplicates: bindings are told apart from selected names.
- PHP: `$cb()` is recorded as a call to the closure bound to `$cb`.
- Indexing: a relation counts as a file import only when its candidates are in one file. On a 20,001-file project that query went from 5.8 s to 0.3 s with the same results.
- `mct-mcp-server` no longer walks the whole project when it starts watching files. On macOS and Windows that walk, build output included, kept a core at 99% during a build.

### Removed

- `format::find_dead_code_toon` from `mct-mcp-server` (see Upgrading).

## [0.3.1] - 2026-11-07

This release adds framework awareness for PHP and Laravel and Lua variables, makes the dashboard's duplicate and dead-code workflows easier to hand to an AI, and stops several processes from fighting over one index.

### Upgrading from 0.3.0

- The index moves to schema migration 14 and reparses your files. Update every binary that shares an index before you reopen it, because older binaries cannot open a migrated database. Then run `mct-cli --root <project> reindex --force`.
- Possible framework entry points are evidence for review, not proof that a symbol is used. Look at these hints before you remove an unused-code candidate.

### Added

- Only one background maintainer works on an index. Of all the `mct-mcp-server` sessions and `mct-cli web` dashboards on a project, the one that holds `.mct-index/index.sqlite3.maintainer.lock` watches and reconciles. The others follow its updates and take over when it exits (ADR-028).
- `mct-mcp-server --maintenance-idle <VALUE>` (or `MCT_MAINTENANCE_IDLE`) puts maintenance to sleep after that long without a request that uses the index. It is off by default. The next request waits for one reconciliation before it is answered (ADR-029).
- Dashboard: every duplicate group in a symbol's detail has its own "Copy duplicate for AI" button, and every duplicate and unused-code row has a visible "Copy AI template" button that copies the finding's brief.
- Lua indexing covers variables, class annotations and module paths. LuaRocks dependency analysis reads rockspecs without running them and shows declaration details in the status and dependency tools.
- PHP and Laravel indexing covers routes, Blade templates, migrations, listeners and views. The dead-code workspace shows possible framework entry points as evidence.
- Rust indexing includes local bindings and more attribute and type references.
- Cross-platform scripts launch the local dashboard.

### Changed

- A reindex that finds nothing to change, such as a periodic reconciliation or `mct-cli call` on an up-to-date index, no longer writes to the database. The published generation stays the same, so other processes keep their response caches and the dashboard does not reload. `get_indexing_status` and `mct-cli status` report "Last indexed at" as the last run that changed the index. When a later run found nothing to change, they also show a "Last verified unchanged at" line, kept only inside that process.
- The post-reindex hook (the Obsidian vault) runs after a run that changed the index, and once per process. The explicit `reindex` tool still refreshes it every time.
- `mct-cli web` reloads its snapshot when a change is published or the index file is rebuilt, instead of on any change to the database or WAL file metadata.
- `@import-gitignore` also imports nested `.gitignore` files, each applying below its own directory as in git. Nested files are found on every full reindex and when a `.gitignore` changes.
- `.next/` (Next.js build output) is excluded by default. Existing indexes drop its rows on the next full reindex.
- Dashboard: stacked finding rows list their files in a panel on hover and keyboard focus instead of a native tooltip, and no longer carry the ignore button, which stays in the table.
- Dashboard AI briefs separate evidence from assumptions, keep intentional fixtures and language-specific behaviour, and explain review states. Copied finding lists put each file and line range on its own line and leave out the review-key appendix.
- Duplicate findings recover complete member information and provenance. Shared parser, query and test helpers replace repeated logic while keeping language-specific assertions.

### Fixed

- `mct-cli web --help` no longer says the dashboard runs without reindexing. It keeps the index up to date while it runs.
- Dashboard: a duplicate group's file count covers the whole group (`fileCount` in `api/findings`), not the six members the list previews. The review workspace counts files, not fragments.
- Dashboard: pending-review figures come from the server (`findings.pending`, `health.pendingReviews`) with one definition (unreviewed, in review, or needs re-evaluation), instead of two different sums in the page.
- A reference no longer becomes ambiguous just because a file module shadows a declaration with the same name in that file. Imports and genuinely ambiguous targets behave as before.
- The Windows and Unix language checks accept shared syntax-error assertions as well as inline ones.

## [0.3.0] - 2026-10-30

This release turns `mct-cli web` into a full local dashboard, adds review-aware duplicate and dead-code reports, and makes TOON the default output format.

### Upgrading from 0.2.0

- **Breaking:** MCP tools that accept `format` now return TOON by default. Pass `format: text` if your client parses the previous output.
- Schema migration 11 reparses indexed files. Older binaries cannot open a migrated index, so reinstall the current binaries and reindex before using them.
- Review decisions are saved to the shared version 3 store. Older binaries do not see decisions saved there. Avoid switching versions while you review findings.
- The background reindex now waits 15 s after the last file change (it was 1.5 s). Set it with `--reindex-debounce-ms` or `MCT_REINDEX_DEBOUNCE_MS` (flag first, then variable). `0` still turns it off.
- The tools `search_symbols` and `hybrid_search` are now `search_symbols_like` and `hybrid_search_like`. The old names stay as deprecated aliases for one version and will then be removed, which will break clients that pin them. The catalog is about 1,900 tokens larger while both names are listed.
- Rust code that builds `BuildContextPackArgs`, `SearchSymbolsArgs` or `HybridSearchArgs` with a struct literal must add the new `detail` and `max_tokens` fields.
- The first `mct-cli duplicates` run after the upgrade analyzes again, because the report cache is now TOON.

### Added

**Web dashboard**

- `mct-cli web` is now a complete local dashboard. A read-only JSON API sits over a snapshot of the index, with a dependency-free front end that is responsive and keyboard accessible, with a Spanish UI and dark and light themes. It covers the main dashboard, indexed code, duplicates with a side-by-side compare, dead code, search, a dependency graph, reviews, statistics, Obsidian notes and settings. Features the index cannot back (history, semantic search, tokens, confidence) show as unavailable. The server-rendered pages and the form `POST review` are replaced by `POST api/review` (JSON). See `docs/01-architecture/web-dashboard.md`.
- Review a duplicate group in the dashboard: mark it as a false positive or not relevant, hide it, and restore it from Discarded. Decisions survive restarts and bind to member identities and source hashes, not group ranks, so changed source comes back for review. Posts are protected, writes are atomic and a writer lock keeps the previous state if a save fails. See ADR-015.
- Review decisions gain notes and an append-only history.

**Reports and MCP tools**

- `find_duplicate_code` is a new read-only MCP tool. It reads the shared review decisions (ADR-019), so a group marked `false-positive` or `dismissed` is filtered before `limit` and `offset` while its code is unchanged. `include_reviewed` shows it. Output is compact and bounded, and `review_store: degraded` appears when a review file cannot be read. See ADR-022 and `COMMANDS.md`.
- `find_dead_code` applies the shared review decisions before pagination. `include_reviewed` exposes hidden candidates, and responses report review labels, counts, store health and budgeted continuation.
- `mct-cli dead-code --reviewed show|hide|only` and `mct-cli duplicates --reviewed show|hide|only` apply the dashboard's decisions before paging. Without the flag no review file is read and both reports are unchanged.
- `build_context_pack`, `search_symbols_like` and `hybrid_search_like` (and their deprecated aliases) take optional `detail` (`overview`, `summary`, `detailed`) and `max_tokens`. The budget is an estimate over the whole response, not a model limit. Over budget, the least relevant rows lose detail first and are then dropped. A `Budget:` footer, shown only when it says something, reports `complete` or `partial`, what was lowered or dropped, how to continue (`next: offset=N`) and what the higher levels cost. Leave both arguments out and output is unchanged. See ADR-016 and `benchmarks/context-budget.md`.
- `find_references` takes an optional `sort`: `relevance` (default, unchanged) or `execution` (by hop, file and line, a static approximation of execution order).
- `mct-cli duplicates` reports Rust and Python candidate copies with exact callable boundaries. It has opt-in consistent-renaming and exact-token policies, f-string expression comparison, path and language filters, token ranking, pagination and optional excerpts. Coverage diagnostics are separate from analysis status, and analysis opens existing indexes without migrating them. Broad normalization remains the default. See [COMMANDS.md](COMMANDS.md#duplicates--duplicates---min-lines-n---min-tokens-n). The report grew in layers, none of which removes, splits or reorders groups:
  - **Aligned evidence.** Each group lists every member's original identifier and literal texts with lines, classified by syntactic role (member, callee, type, parameter, literal category), plus warnings and an identifier-pattern check. A `context` block compares decorators, outer attributes and enclosing constructs (`class`, `try`, `#[cfg(test)] mod`, and so on) and warns when they differ. `types` evidence counts conflicts between primitive spellings in complete direct annotations. Compatibility stays `unknown`, and aliases, imports and compound types are not resolved. Python `*args` and `**kwargs` parameters are reported as `parameter` differences.
  - **Trivial calls.** A `priority` block marks groups whose bodies are only flat calls, read from syntax and never from callee names. `--trivial-calls demote` (default) ranks them last with the reason and a `demoted_groups` count. `--trivial-calls keep` keeps the ranking order.
  - **Verdicts.** Each group carries an explainable `verdict` (`REAL`, `SUSPICIOUS` or `FALSE_POSITIVE`) with kebab-case reason codes, derived from that evidence by a fixed rule table (ADR-010). The header adds `verdict_scope` and `verdict_counts`. `REAL` requires identical tokens or a renaming limited to the declaration name and the members' own parameters, the same context, and bodies that are not only flat calls. Anything else is `SUSPICIOUS`. No current rule emits `FALSE_POSITIVE`. The `alignment.undeclared_name_positions` count shows renamed references to outside items.
  - **Subgroups.** A `subgroups` block partitions each group's members by the evidence that separates them, with a `split_groups` header count. A consistent renaming never splits a group, and context never separates one. See [ADR-011](docs/01-architecture/adrs/011-duplicate-subgroups.md).
  - **Partial blocks.** `--partial-blocks` (opt-in) also lists repeated token sequences shared by different functions below whole-function level. They are trimmed to whole lines with balanced delimiters, maximal only, and left out when a reported group already covers them. Deterministic budgets bound the search (`--block-max-windows`, `--block-max-comparisons`, `--block-max-blocks`, with sizes from `--block-min-tokens` and `--block-min-lines`), and the header names any exhausted budget. See [ADR-012](docs/01-architecture/adrs/012-repeated-partial-blocks.md).

**Indexing, ignore rules and Obsidian**

- `ignore-init --generated` adds an editable, idempotent preset for virtual environments, caches and `bin`, `obj`, `build` and `dist` output at any depth. Your own overrides keep priority, and ambiguous names such as `bin` stay opt-in. Navigation snapshots filter excluded stale rows and reject unreadable project rules, so file, symbol and import views match the current exclusions.
- Obsidian vault: `init`, `reindex` and the server's background refresh also write `.mct-index/obsidian/`, with a root index, directory maps and one note per source file listing imports and symbols. Source text is not copied. `mct-cli obsidian` rebuilds it by hand, and `--no-obsidian` on `init`, `reindex` and `mct-mcp-server` skips it. A failed write is a warning, not a failed reindex. Notes are capped at 100 symbols and 50 imports, and maps paginate, using stable safe names and relative links. Publishing keeps unmanaged files, checks on-disk hashes and rolls back failed renames. Symlinks and ownership conflicts fail closed. The work lives in the new `mct-obsidian` crate, with a generic post-reindex hook in `mct-index` (`Index::set_post_reindex_hook`), `ReindexReport::warnings`, `Index::indexed_files` and `Index::take_warnings`. See ADR-013.
- Markdown wikilinks resolve by frontmatter alias (issue #135, ADR-005). A bare `[[Alpha]]` or `[[Alpha#Section]]` reaches the note that declares `aliases: [Alpha]`, by exact, case-sensitive text. An alias shared by several notes, or equal to another note's stem, is `ambiguous` and lists every candidate. A `title` is never an alias, and path links ignore aliases. Schema migration 11 adds the `symbol_aliases` table and resets every `content_hash`, so the next normal reindex reparses everything. Run `scripts/unix/reinstall.sh --reindex` if an older binary fails with `CONNECTION_CLOSED` on a migrated index.
- Asset files (`glb gltf png jpg jpeg webp ktx2 hdr exr`) are indexed as `files` rows with language `asset` and one `asset` symbol each (ADR-003 P0b). Images are only stat'ed, and glTF JSON is read under an 8 MiB cap (a `.glb` BIN chunk never). Bad glTF records a `syntax_error` and keeps the asset. New symbol kinds are `asset`, `model_node`, `material`, `animation` and `finding`. `get_indexing_status` takes an optional `dependency` to list the manifests that declare a package, and `build_context_pack` prints no source for an asset. No migration or `reindex --force` is needed, because the next normal reindex adds the assets.

**Server and CLI**

- `mct-mcp-server --reindex-delay <15s|30s|45s|1m|N s/m/ms|off>` updates the index once no relevant file has changed for that long. Every change restarts the wait, bursts collapse into one update, changes during an update run afterwards, and ignore rules apply. `mct-cli mcp-register --reindex-delay <value>` writes it into `.mcp.json` and keeps it on later runs. See [COMMANDS.md](COMMANDS.md#--reindex-delay-value).
- The server's automatic update log (`auto-reindex after file changes settled`) also reports `symbols_added`, `symbols_removed` and the removed names (`removed_symbols`, up to 20, as `kind name (path)`), so a deleted function shows up and not only a deleted file. Tracking is off unless the watcher turns it on (`Index::track_symbol_changes`).
- `mct-cli call --tool <name> [--args <json> | --args-file <path>] [--json] [--timeout <seconds>]` runs one MCP tool in-process and prints the result, so scripts no longer have to spawn `mct-mcp-server` and speak JSON-RPC. `init` and `call` accept several roots (`--roots a,b` or a repeated `--root`) with a labelled result per root, and `init` gained `--force`. `MctServer::call_tool_by_name` is the new public entry point.
- `mct-cli update` (also `-u` or `--update`) installs the latest GitHub release of `mct-cli` and `mct-mcp-server` into the folder `mct-cli` runs from, through the official installer. `mct-cli --version` (`-v`) shows the installed version.
- `scripts/unix/release.sh` (`bump`, `dry-run`, `publish`) automates the scriptable steps of `RELEASING.md`.

**Website, benchmarks and tooling**

- `website/` holds the official landing page and documentation, with the project logo and a light, dark or system theme selector. It is not part of the released binaries (see `website/README.md`).
- A labelled duplicate-report corpus (`benchmarks/token-twins-labels/`, 31 human-labelled Python and Rust groups and 3 partial blocks, with negatives) and a standard-library scorer (`benchmarks/score_duplicate_labels.py`). It reports grouping recall, a verdict confusion matrix, exact subgroup partitions and partial-block precision and recall, and marks absent fields `not-implemented`. See the [token twins evaluation](benchmarks/token-twins.md#labeled-corpus-for-verdicts-subgroups-and-partial-blocks).
- `examples/retrieval_eval.rs` and `tests/retrieval_quality.rs` run labelled retrieval cases (recall, silent misses, calls and estimated tokens per strategy). `examples/token_calibration.rs` optionally compares the estimate with the model's `count_tokens` endpoint.
- `examples/adaptive_eval.rs`, `examples/catalog_report.rs` and `tests/extended_eval.rs` add a 57-case labelled set (Dev/Eval split), an offline simulation of adaptive level selection (not integrated, see `benchmarks/adaptive-detail.md`) and a per-tool catalog size report. `detail` and `max_tokens` add about 523 estimated tokens to the catalog (+3.7%), all in the schema properties of three tools.

### Changed

- **Breaking:** the ten tools with a `format` argument (`list_symbols`, `find_symbol`, `search_symbols`, `hybrid_search`, `find_references`, `find_calls`, `find_callers`, `impact_analysis`, `find_dead_code`, `build_context_pack`) and their `batch` sub-queries default to TOON when `format` is omitted or null. Pass `"format":"text"` for the old labelled text. Invalid values are still rejected.
- `mct-cli web` serves a stable `http://localhost:<port>/` URL with no key. The port is remembered per project in `.mct-index/web-port` and reused while it is free (first run `8787`). A busy remembered port is replaced by a free one. `--port <port>` is exact and never remembered. The Host, Origin, Fetch Metadata and CSRF checks are unchanged, but the URL key no longer keeps out other local processes.
- `mct-cli web` pins navigation, findings, review hashes and reference counts to one index generation while loading, even during an external reindex. It also follows reindexes: when the index file is republished, the next request reloads the snapshot (duplicates, dead code and decisions), so the dashboard needs no restart. The page's CSRF token stays valid.
- Review decisions move to one shared module (`mct_index::reviews`) and a new file, `.mct-index/review-decisions.toon`, the only one written (version 3, Unix milliseconds). Decisions in `duplicate-reviews.toon` (v1 and v2) and in the dashboard draft's `reviews.toon` keep applying, and those files are no longer rewritten, so older binaries keep working on them. The reading is one-way: older binaries do not see decisions saved here, and this version does not see decisions they save later. Default command output is unchanged. See `docs/01-architecture/adrs/019-shared-review-decisions.md`.
  - A decision about code that changed shows as "needs re-evaluation" instead of hiding the finding, and a resolved finding that is still detected shows as such.
  - A save is rejected (409) when another process changed the decision meanwhile. History is append-only and checked before every save, and the previous file is kept as `review-decisions.toon.prev`.
  - An unreadable review file no longer stops `mct-cli web`. It starts read-only and hides nothing.
  - A writer killed mid-save no longer blocks later saves. The operating system releases the lock, and the next save removes the temporary files the killed save left.
- Review decisions load faster and use less memory. A store of 100,000 rows loads in about 41 ms instead of about 52 ms, and one load peaks about 52 MiB above a run with no store instead of about 94 MiB. The store is read one line at a time, and lines and fields are split with `memchr`, already in the tree through the lock file. See `benchmarks/review-decisions.md`.
- `init`, `reindex` and manual Obsidian generation share project-aware `.mctignore` reloads with MCP and the web. Unreadable direct or imported rules fail closed instead of silently dropping exclusions. Regression tests cover matching SQLite and vault paths, re-inclusions and stale-note and import cleanup.
- The new `mct-languages` crate holds the one `build_registry()` that `mct-cli`, `mct-mcp-server` and `mct-eval` index with. Adding a language now takes one dependency and one `register` line there, instead of two copies kept in sync by a parity test. `mct_mcp_server::registry::build_registry` still works as a re-export. The shipped language set is unchanged.
- The reference manual moved from the hand-written `site/index.html` to a Fumadocs site in `website/` (one MDX page per section, built-in search, `llms.txt`), deployed to GitHub Pages by `.github/workflows/docs.yml`.
- Docs: the troubleshooting page is gone, `querying` and `tools` are rewritten in plainer language, and a `development` page is new.

### Fixed

- Duplicate findings in MCP pin detection and review hashes to the same published index generation, even while another process reindexes.
- MCP source retrieval checks the indexed revision before it applies line ranges. Stale snippets and signatures are omitted, and stale skeleton requests ask for a reindex.
- MCP duplicate queries keep a continuation offset for partially returned groups and tell clients to raise the budget. Degraded-store metadata is kept when the metadata exceeds the budget.
- A finding whose stored content hash is empty is treated as unknown content. The literal-search migration clears every hash until the next reindex, and a file that is not reindexed keeps the empty value. A decision saved in that state could hide a finding whose content was unknown. Such a finding is now never hidden and shows as needing review.
- `mct-cli web` no longer serves source lines from a file that changed after it was indexed. `api/source` answers 409 ("this file changed since it was indexed; reindex and restart the dashboard") instead of marking old line numbers on new text, so the dead-code and duplicate views cannot highlight the wrong lines. Other endpoints that embed source omit it for such a file.
- `mct-cli duplicates` stores its report cache as TOON (`.mct-index/duplicates-cache.toon`, the report behind one `cache_key` field) instead of JSON, and deletes a leftover `duplicates-cache.json`. ADR-007 and `COMMANDS.md` now document the cache, `--no-cache` and `--output`.
- Rust: a path in value position (`Arc::new(m::Parser)`, `Severity::Warning`, `.any(char::is_control)`) is now a `references` relation with the same module and type evidence as a call through that path. `find_references`, `impact_analysis` and `find_dead_code` see it. Run `reindex --force` once so unchanged Rust files pick it up.

### Deprecated

- `search_symbols` and `hybrid_search` (see the upgrade notes above).

## [0.2.0] - 2026-10-09

The second release, and the first meant to ship prebuilt binaries: the `v0.1.0` tag never produced a GitHub Release. It has breaking renames (crates, binaries, index directory and Windows installer settings), so read [Upgrading from 0.1.0](#upgrading-from-010) first.

### Upgrading from 0.1.0

Go straight to the final 0.2.0 state. The intermediate `ccm-*` and `.ccm-index` names used during development were never released and need no step of their own.

1. **Install the new binaries.** They are now `mct-cli` and `mct-mcp-server` (they were `ccm-cli` and `ccm-mcp-server`), and the crates are `mct-*`. From source, run `cargo install --locked --path crates/mct-cli` and `cargo install --locked --path crates/mct-mcp-server` in an updated clone. Prebuilt archives come from the 0.2.0 GitHub Release through `install.sh` or `install.ps1`. The crates are not on crates.io (see `RELEASING.md`), so `cargo install mct-cli` from the registry does not work. If you installed the old binaries with cargo, remove them with `cargo uninstall ccm-cli ccm-mcp-server`.
2. **Point your MCP configuration at the new server.** In `.mcp.json` (or your client's equivalent) change `"command"` from `ccm-mcp-server` to `mct-mcp-server`. The server key and `--root` arguments can stay. `mct-cli --root . mcp-register` writes the correct entry and keeps other servers in the file. Edit this file, do not delete it: it is configuration, not index data.
3. **Rebuild the index.** It now lives in `.mct-index/index.sqlite3`. Version 0.1.0 used `.claude-index/`, which 0.2.0 does not read, migrate or index (`.claude-index/` and `.ccm-index/` are both on the built-in exclusion list). Run `mct-cli --root . init`, or start the new server, which indexes at startup. The index comes entirely from your source files, so nothing is lost. Once the new index works, delete `.claude-index/` (or `.ccm-index/`) to reclaim the space, and add `.mct-index/` to `.gitignore` (`mct-cli --root . gitignore-init` does it).
4. **Restart or reconnect your MCP client** (in Claude Code and Codex, `/mcp`) so it launches `mct-mcp-server` and loads the new tool list.
5. **Windows installer.** The install directory override is now `MCT_INSTALL_DIR` (it was `CCM_INSTALL_DIR`), and the default directory is `%LOCALAPPDATA%\mct\bin` (it was `%LOCALAPPDATA%\ccm\bin`). Add the new directory to your `PATH`. The Linux and macOS installer still uses `INSTALL_DIR` (default `$HOME/.local/bin`). No 0.1.0 archives were ever published, so this only affects scripts or notes that set the old variable.

Schema migrations run forward automatically when a newer binary opens an older `.mct-index`. An older binary refuses to open an index migrated by a newer one (`migration number that is too high`). In that case delete `.mct-index/` and run `init` again with the binary you plan to use. If you ran a development build from `main` against a project, run `mct-cli --root . reindex --force` once after upgrading so unchanged Markdown files gain the new literal and note data.

### Added

**New MCP tools** (18 in total, up from 8 in 0.1.0)

- `get_file_skeleton`: one file's top-level declarations with bodies collapsed to `// ...`. Brace-delimited languages get precise body elision, and others fall back to declaration lines. Nested members are not expanded.
- `get_project_overview`: a capped, ranked digest of a file, directory, crate or the whole project (modules, key symbols, top callers).
- `get_file_tree`: a depth-limited directory and file tree without symbol data, pruned of the same noise directories that reindexing skips.
- `search_symbols`: BM25-ranked full-text search over symbol names split at camelCase, snake_case, kebab-case and acronym boundaries. An exact name comes first. It takes `limit`, `offset` and `snippet_lines`.
- `hybrid_search`: `search_symbols` fused with local-embedding similarity by weighted Reciprocal Rank Fusion, with `alpha` picked from the query shape when omitted. The lexical side expands common developer-verb synonyms and resolves `Type::member` and `module.fn` qualifiers. The semantic half needs a `--features semantic` build of `mct-mcp-server`. Without it (the prebuilt release binaries included) the tool returns the lexical ranking and says so on its first line.
- Exact-phrase search: a `"double-quoted"` `hybrid_search` query matches the words consecutively and in order (lexical only, whatever `alpha`), ranks a literal name match first, and lists prose string literals holding the phrase as `path:line`. Literals come from Rust string literals and from Markdown paragraphs and pipe-table rows only. It works without the semantic feature.
- `build_context_pack`: one symbol's definition, doc comment and capped source, plus each caller, callee, dependency and related test listed once. Ambiguous callees are reported separately instead of guessed.
- `batch`: up to 25 read-only queries in one call, each under its own header. A failing sub-query is reported inline and does not fail the rest.
- `find_dead_code`: top-level symbols with zero indexed references. It is a heuristic: dynamic dispatch, reflection, exports used outside the indexed tree and framework conventions are invisible to it, so check a hit with `find_references` or `impact_analysis` before deleting anything. `mct-cli dead-code` writes the same candidates as a CSV report.
- Progressive tool discovery: `discover_tool_categories` (names and one-line purposes, grouped, no schemas) and `get_tool_schema` (one tool's full schema on demand). The standard `tools/list` handshake is unchanged.

**Better existing tools**

- `find_references`, `find_calls`, `find_callers` and `impact_analysis` take `depth` (multi-hop, default 1, clamped to 32, cycle-guarded) and `offset` (pagination). Hits beyond depth 1 are tagged `[depth N]`.
- `find_symbol` takes `match: exact|prefix|fuzzy`.
- An optional `format: toon` gives compact table output on the tabular tools.
- A query cache for `search_symbols` and `hybrid_search`: exact repeats (and, with the semantic build, near-identical queries) reuse a validated earlier ranking, and an unchanged repeated reply collapses to one line. `MCT_CACHE=off` disables it. See `docs/03-performance/query-cache.md`.
- Shorter tool descriptions in the catalog served over `tools/list`.

**Indexing**

- A background watcher in `mct-mcp-server`: debounced file-system events reindex only the changed paths, and fall back to a full rescan when a batch cannot be mapped to paths. The index stays current without manual `reindex` calls.
- `.mctignore`: gitignore-style project exclusions on top of the built-in ones, scaffolded by `mct-cli ignore-init`. `@import-gitignore` (`ignore-init --import-gitignore`) also excludes everything the project's `.gitignore` excludes. `!pattern` lines re-include what an earlier line excluded (last match wins, never inside an excluded directory, never a built-in exclusion). `mct-cli gitignore-init` adds `.mct-index/` to `.gitignore`.
- Markdown notes are first-class graph nodes, including notes with no heading. That covers nested ATX and Setext sections, heading levels, frontmatter metadata, `[[wikilinks]]` (with `#Heading` anchors), Markdown links and `![[embeds]]` resolved by path, and note-aware context and backlinks.
- Relations resolve to qualified symbol identities from parser evidence. Ambiguous or unresolved targets are reported as such and not pinned on an arbitrary homonym.
- Read diagnostics: files that cannot be read, and files above the size limit (16 MiB by default, `MCT_MAX_FILE_BYTES` to change it), are recorded as read failures. Their last indexed data is kept and marked as possibly stale. Ignore-file read or pattern errors go to stderr while the built-in exclusions stay active. (`get_indexing_status` does not list read failures yet, see issue #133.)
- Lua is registered in `mct-cli` and `mct-mcp-server` (in 0.1.0 it was a test-only parser), which brings the indexed languages to 17.

**CLI**

- New subcommands `ignore-init`, `gitignore-init`, `dead-code` and `probe` (parses files without indexing them and reports counts or the first syntax error). `-v` works as an alias for `--version`, and `--help` is fuller, with examples.

**Parsers and tests**

- A long multi-file fixture corpus for each of the 17 language parsers, with malformed-input cases and snapshot checks, plus framework fixtures for CSS and Python. It turned up many parser fixes, among them C++ scope awareness, Python decorator relations and CSS compound and combinator selectors and hex escapes. Framework coverage is still partial (issue #51).
- `mct-eval`: a quality suite for the MCP tools against a fixture set and a checked-in baseline, run in CI.

### Changed

- **Breaking:** every crate, binary and Rust module path is renamed from the `ccm` prefix to `mct` (`ccm-core` to `mct-core`, `ccm-cli` to `mct-cli`, `ccm-mcp-server` to `mct-mcp-server`, every `ccm-lang-*` to `mct-lang-*`, `ccm_core::` to `mct_core::`, `CcmServer` to `MctServer`). MCP tool names are unchanged.
- **Breaking:** the index directory is `.mct-index/` (it was `.claude-index/` in 0.1.0). There is no automatic migration, so follow the upgrade steps above.
- **Breaking:** the Windows installer reads `MCT_INSTALL_DIR` (it was `CCM_INSTALL_DIR`) and defaults to `%LOCALAPPDATA%\mct\bin`.
- License: the project's own code and documentation are Apache-2.0. Third-party components keep their own licenses, listed in `THIRD_PARTY_NOTICES.md`.
- Relation queries page in the database instead of loading every relation, for direct and multi-hop queries alike. Multi-hop results report a lower bound when the total was not computed.
- Embedding refresh (semantic build only) runs in batches without holding the index lock, which lowers peak memory.

### Fixed

- Relation pagination returned wrong or duplicated windows in some cases. `impact_analysis` now filters and deduplicates affected tests by symbol identity before it pages them.
- A renamed directory left stale rows behind.
- `get_file_skeleton` and `get_project_overview` treated file-level containers in some languages as nested symbols.
- An MCP client that probed `discover_tool_categories` first could have its later standard requests rejected.
- `tools/list` served the long descriptions instead of the compact catalog.
- A duplicate dependency in a manifest aborted the whole reindex.
- Installer docs: the custom install directory now applies to the process that runs the installer.

### Security

These close specific crash classes found by fuzzing and review. They do not claim the parsers are free of vulnerabilities (see issue #22).

- Stack exhaustion on deeply nested input: every parser's AST walk and syntax-error traversal is depth-bounded (`mct_core::MAX_TRAVERSAL_DEPTH`) and prunes below the limit instead of recursing.
- Markdown: `tree-sitter-md` 0.5.3 is replaced by a patched copy in `vendor/tree-sitter-md`. It fixes two memory-safety bugs in the block scanner that ordinary Markdown can reach: a `serialize` buffer overflow on deep nesting, and `isdigit` called with full Unicode code points. Upstream has released neither fix, which is why the crates are not published to crates.io.
- Kotlin: inputs that sent tree-sitter's error recovery into a time and memory blowup are now bounded by a parse budget, and an end-of-file scanning hang is fixed.

### Known limitations

- Type resolution is AST-only (tree-sitter). Relations are matched from syntax, not resolved types.
- Release binaries do not include the `semantic` feature.
- Parser limitations tracked upstream or in open issues: Bash `coproc` (#79), some valid C++ rejected by tree-sitter-cpp (#82), tree-sitter-css 0.25 syntax gaps including Tailwind v4 preludes and nesting (#87, #115, #116), and Markdown frontmatter aliases not resolving wikilinks (#135, fixed in 0.3.0).
- Framework-specific structure (React JSX usage, Vue SFCs and so on) is only partly indexed (#51).
- Linux release binaries are built on the `ubuntu-latest` runner and need a glibc at least as new as that image's.

## [0.1.0] - 2026-09-17

The first release. Work happened in the order below, so later languages really did arrive after earlier ones.

### Added

**Engine and index**

- Core engine: a language-agnostic `LanguageParser` trait (`ccm-core`) as the single place to add a language, and a `LanguageRegistry` that wires parsers in without touching the engine.
- Index (`ccm-index`): one SQLite schema with no per-language tables, versioned migrations, WAL and FTS5 over symbols. Reindexing is incremental through `git2::Oid::hash_object` blob hashing, so no real git repository is needed. Secret-shaped paths are excluded by default (`.env`, `*.pem`, `*.key`, `secrets/`, `credentials.json`, `.aws/`, `node_modules/` and more), and paths are validated against traversal (canonicalization plus root containment, with symlinks outside the root rejected).

**MCP server and CLI**

- MCP server (`ccm-mcp-server`, on the official `rmcp` SDK over stdio) with 7 tools, each classified as atomic, composite or index administration, with guidance that separates it from its closest sibling: `find_symbol`, `find_references`, `find_calls`, `find_callers`, `impact_analysis` (composite: `find_callers` plus `find_references` plus a test-name heuristic), `reindex` and `get_indexing_status`.
- `list_symbols(path, kind?, language?, limit?)` lists symbol definitions under a file (exact match) or a directory or crate (prefix match). Until then every other tool needed an exact symbol name. To support it, `end_line` tracking was added to every `SymbolRecord` in all 16 language crates, so results report real `L<start>-L<end>` ranges.
- `ccm-cli` with `init`, `reindex` and `status` subcommands.
- `ccm-cli mcp-register [--name N]` writes (or merges into) `.mcp.json` at the project root with the correct `ccm-mcp-server` entry, as an alternative to `claude mcp add` or editing the JSON by hand. It keeps any other server already in the file and strips Windows' `\\?\` verbatim-path prefix from the written `--root`.
- Prebuilt-binary installers: `install.sh` (Linux and macOS, `curl -sSL .../install.sh | bash`) and `install.ps1` (Windows, `irm .../install.ps1 | iex`). Both download the latest GitHub Release archive for the detected OS and architecture and install `ccm-cli` and `ccm-mcp-server` into a user-writable directory.

**Languages**

- Rust and Python came first. The engine and MCP server were built and proven against them.
- Lua (`ccm-lang-lua`) was added on purpose to test the architecture. As a language outside the original 7-language scope, it confirmed that the `LanguageParser` trait generalizes with zero changes to `ccm-core`, `ccm-index` or `ccm-mcp-server`. It was not wired into the production registries, so it stayed a test-only proof.
- Java and C#, including method overloads (each overload is its own indexed symbol) and, for C#, get and set property pairs modeled as one `Field` symbol instead of two unrelated methods. Fuzzing with `cargo-fuzz` was added for Rust and Python at this point, with fresh setups for Java and C#.
- JavaScript and TypeScript (`ccm-lang-js-ts`): one crate with three tree-sitter grammars chosen by file extension and reported under a single combined `language_id`, because real projects mix `.js` and `.ts` freely. It handles ES module and CommonJS symbols, imports and exports in the same file. JSX and TSX are left unstructured on purpose, and only the logic inside components and handlers is indexed. It was written in this period but committed with the C++ and Go change below.
- C++ (`ccm-lang-cpp`): the central case is a class member declared in a `.h` and defined out of line in a `.cpp`. Both resolve to one logical symbol through shared name and parent, with no new relation kind and no core or index change.
- Go (`ccm-lang-go`): structs, interfaces (with their declared methods indexed), receiver methods (pointer and value receivers normalize to the same parent type), packages, imports and calls. `find_implementations` is deliberately not implemented for Go. Interface satisfaction is structural and the compiler decides it from the method set, so an AST heuristic would not be reliable. That waits for real type resolution.
- The C++ and Go change is also where the finished `ccm-lang-js-ts` crate landed, so the next CI run covered all 8 real language crates in one push.
- Kotlin (`ccm-lang-kotlin`, on `tree-sitter-kotlin-ng`): classes and interfaces (the grammar shares one node kind, told apart by an anonymous `interface` token), `object` declarations indexed as singleton classes, extension functions attached to their receiver type, and primary-constructor `val` and `var` property promotion. `Extends` and `Implements` are told apart by constructor call versus bare type in the supertype list, with no positional heuristic as C# needs.

**Quality**

- Multiplatform CI on GitHub Actions (Linux, macOS, Windows): build, test and clippy (default lint group) on all three, `cargo-audit` on Linux, and short `cargo-fuzz` smoke campaigns on Linux and macOS. Fuzzing is deliberately skipped on Windows, where `cargo fuzz run` fails with `STATUS_DLL_NOT_FOUND` whatever the sanitizer flags (documented in `.github/workflows/ci.yml`). At this point the fuzz matrix covered the 5 real language crates that existed (Rust, Python, Lua, Java, C#).
- `clippy::unwrap_used`, `clippy::expect_used` and `clippy::panic` are resolved across the workspace and enforced in CI (`-D`, alongside the default lint group). One risky `.expect()` was fixed for real (`ccm-index/src/indexer.rs`). The remaining ones in `src/` carry a narrow `#[allow]` with a `// SAFETY:` comment at the exact site (grammar setup in each language crate, two static-pattern glob builds). Every `tests/` and `examples/` file got an explicit file-level `#![allow(...)]` that says why panicking on a broken test precondition is correct there.
- Versioned integration fixtures for all 8 real languages (each a small fixture written for the project under `tests/fixtures/`, never a cloned external repository), plus a polyglot fixture (`ccm-mcp-server/tests/fixtures/polyglot-app/`: a Go backend, a TypeScript frontend and a Python deploy script). A dedicated integration test confirms the index holds and queries symbols from several languages in one project without them bleeding into each other.
- A token-usage benchmark (`ccm-cli/examples/token_benchmark.rs`, results in `benchmarks/token-benchmark.md`) compares MCP tool queries against a Read, Grep and Glob baseline. It showed an 88 to 98% character reduction across three canonical queries, run for each language as it landed (Java, C#, JavaScript and TypeScript, C++, Go).

### Known limitations

These did not block the release and were tracked for 0.2.0 and later.

- Type resolution is AST-only (tree-sitter) for all 8 languages, with no LSP integration yet.
- The secret-exclusion patterns cover Rust, Python, Java, C#, JS and TS, C++ and Go conventions. Ruby, PHP and Swift have no dedicated patterns because there is no language crate for them yet.
- `find_implementations` is not implemented for Go (see above).
- HTML, CSS and JSX are not indexed structurally. Only the script and logic embedded in them is, through the same generic recursion as any unrecognized node.
