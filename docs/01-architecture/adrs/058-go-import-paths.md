# ADR-058: Go packages are identified by import path

## Status
Proposed (2026-12-29). Needs the owner's sign-off before it is published: it gives `RelationTarget::package` a second use and lets `get_dependency_graph` return directories for Go.

## Context
- The Go parser sees one file. It could name an imported package only by the last element of its path, which unrelated packages share: `third.party/yaml` resolved to a local `internal/yaml`, and `time` to any `time.go`.
- A package of several files had several candidates, so `get_dependency_graph` dropped the import without saying so.
- On two projects (543 and 2,513 files) the graph had 36 of 405 and 95 of 1,649 package imports, and 35 and 282 false edges.

## Decision
- The parser states the import path in `RelationTarget::package`, next to the evidence it already gave.
- `mct-index` (`go_packages.rs`) finds the nearest `go.mod` above a file, inside the project, when the file is parsed. The package's import path becomes the `parent` and an alias of its `module` symbol. A relation that names an imported package, or this package, carries that path as its `module`. The existing candidate rules then match it exactly.
- `package app_test` has the path `<path>_test`, as in the Go toolchain. A vendored package has the path it is imported with.
- `get_dependency_graph` reaches a package of several files as its directory, and goes on from that package's own files, not from the directories below.
- Every run first compares the stored paths with the ones the `go.mod` files give and parses again the files that differ. A reported change to a `go.mod` runs a full reindex.
- No table, view, migration, `LanguageParser` method or tool parameter changes.

## Consequences
- A name imported from outside the project is unresolved, or external for the standard library, instead of a guess.
- `find_symbol` shows the import path as the parent of a Go package's `module` symbol, and finds the symbol by that path.
- `get_project_overview` no longer lists that `module` symbol for a Go file, because it now has a parent.
- Without a `go.mod` inside the project root, the evidence is the last path element, as before. This includes indexing a subdirectory of a module.
- `replace` directives that point one module path at another are not followed.
- `Index::direct_file_imports` (dashboard) still lists only imports with one target file.

## Alternatives
- A `go_packages` table and a new candidate rule: a migration for what `parent` and `module` already express.
- An edge to every file of the package: exact, but a large package alone would fill the node limit.
