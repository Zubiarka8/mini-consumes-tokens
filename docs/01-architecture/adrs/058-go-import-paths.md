# ADR-058: Go packages are identified by import path

## Status
Accepted (2026-12-29). The owner chose this approach, with the limits listed under *Consequences*; the decision is recorded in issue [#811](https://github.com/Zubiarka8/mini-consumes-tokens/issues/811). It gives `RelationTarget::package` and `target_module` a second use and lets `get_dependency_graph` return directories for Go.

## Context
- The Go parser sees one file. It could name an imported package only by the last element of its path, which unrelated packages share: `third.party/yaml` resolved to a local `internal/yaml`, and `time` to any `time.go`.
- A package of several files had several candidates, so `get_dependency_graph` dropped the import without saying so.
- On two projects (543 and 2,513 files) the graph had 36 of 405 and 95 of 1,649 package imports, and 35 and 282 false edges.

## Decision
- The parser states the import path in `RelationTarget::package`, next to the evidence it already gave. When several imports of the file may bind the name, it states the name and all their paths: `name=path path…`.
- `mct-index` (`go_packages.rs`) finds the nearest `go.mod` above a file, inside the project, when the file is parsed. The package's identity, `go:<import path>`, becomes the `parent` of its `module` symbol, and the path an alias of it. A relation that names an imported package, or this package, carries the same identity as its `module`. The candidate rules also accept a file whose path contains the `module`; the `go:` tag occurs in no file path, so only the equal identity matches.
- `package main` has the identity `go:<path>:main`, which no import can state except the command's own `main_test`. A generator (`//go:build ignore`) beside a package is therefore not part of it.
- The parser binds an import whose last element is no identifier to its usual name (`yaml` for `yaml.v3` and `go-yaml`, `jsonpatch` for `json-patch`), unless another import ends in that very name or the file declares that name at package level (variable, constant, type or function). A name that such an element only contains, `-` and `.` left out (`yaml` in `goyaml.v2`, `gostore` in `go-store`), is taken for that import when nothing else in the file gives it a meaning. A last element `v2` or higher may be the major version of the element before it or the package's own name (`api/v2`), so both names are taken for that import. A name that several imports have an equal claim to goes to the one whose package, in any module of the project, has that name in its `package` clause. When none has it the call is unresolved. An ignored file (`//go:build ignore`) can give a directory a second name, so when several have it and only one of their directories has no other package name, it is that one. Otherwise Go rejects the file, or ignored files leave the answer open, and every package of that name stays a candidate, also one the file does not import. An alias always wins over such a guess. The parser also reads `assert := assert.New(t)` as a call into the package.
- The name the parser binds is a guess, so the relation states it as its `qualifier` next to the package's identity. An import without an alias binds the name in the imported package's `package` clause; the index therefore accepts only a package with that path and that name, and a wrong guess reaches nothing instead of a function of the wrong package.
- Which of several claimed imports has the name depends on other files, so the claim is stored in `relations.package` as `go:<module of the file> name=path path…`, and is settled from the stored identities before a run computes the candidates. The import paths that claims name are kept in `relation_candidates_state` (key `go_claimed_paths`). A run that touches none of those packages settles only the relations it wrote itself; any other run, or the first one on an index without the key, reads the whole relations table once. No npm package name contains a `:`, so the npm rules that read the column never match a claim. A single import path is not stored there.
- A call with explicit type arguments (`pkg.Map[int](x)`), which the grammar reads as a conversion to a generic type, has the evidence of the call without them.
- A method expression (`T.Load(x)`) of a type the file declares has that type as its qualifier.
- A method call on a value declared with an imported type keeps the type's package. It is external for the standard library. For a type of another module, the import path goes in `target_module`. For a type of the same module only the type's name is evidence, because a promoted method may be in another package.
- `package app_test` has the path `<path>_test`, as in the Go toolchain. A vendored package has the path it is imported with.
- `get_dependency_graph` reaches a package of several files as its directory, and goes on from that package's own files, not from the directories below.
- A run over the whole project first compares the stored identities with the ones the `go.mod` files give, and parses again the files that differ. An update limited to reported files does not compare them, unless one of the files is a `go.mod`: then it becomes a run over the whole project.
- No table, view, migration, `LanguageParser` method or tool parameter changes.

## Consequences
- `pkg.Name` through an import from outside the project is unresolved, or external for the standard library, when the parser knows the name the import binds. It does not when the last path element is an identifier other than the package's name (`package yaml` in `goyaml`), or does not contain that name: such a call can still resolve by name to an unrelated symbol.
- The parser sees one file. When a file imports `go-store` (or `goyaml.v2`) and another file of its package declares a variable, constant or type `store` (or `yaml`, or `v2` beside `api/v2`), the name is taken for the import. If the import is outside the project, or its package has another name, `store.Load()` is unresolved, and it never resolves to a function of the import. The use of `store` there is not recorded.
- A dotless import path whose first element is a standard directory (`image/shop/store` in a module `image/shop`) is not read as a repository package, because the parser cannot tell it from the standard library. Its import edge is exact, but a call through it is matched by the function's name alone: several matches are ambiguous, and a single one is taken, right or wrong.
- A method call whose receiver type the syntax does not state (`x := f()`, a call chain) still resolves by name when one method has that name, right or wrong.
- `f[T]()` and `f[T](a, b)` with one type argument that is a plain name may also index a table of functions. They are recorded as a reference to `f`, in the right package, not as a call.
- `find_symbol` shows the identity as the parent of a Go package's `module` symbol. It does not find the symbol by import path.
- `get_project_overview` no longer lists that `module` symbol for a Go file, because it now has a parent.
- Without a `go.mod` inside the project root, the evidence is the last path element, as before. This includes indexing a subdirectory of a module.
- Only `package main` and `_test` packages are told apart from the package of their directory. An ignored file with any other package name counts as part of it, because the index does not read build constraints. Two imports that may bind the same name stay ambiguous when ignored files give both directories a second name.
- `replace` directives that point one module path at another are not followed.
- `Index::direct_file_imports` (dashboard) still lists only imports with one target file.

## Alternatives
- A `go_packages` table and a new candidate rule: a migration for what `parent` and `module` already express.
- An edge to every file of the package: exact, but a large package alone would fill the node limit.
