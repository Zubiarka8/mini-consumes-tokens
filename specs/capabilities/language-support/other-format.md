# Category: other format

Status: Draft, not reviewed yet (2026-11-29). Which
[common requirements](spec.md) apply depends on the component that reads the
file:

| Component | Common requirements | Input it cannot read |
|---|---|---|
| A `LanguageParser` that claims the extension | All of them | `ParseError::Syntax` (LS-17) |
| A manifest format module in `mct-index` | `LS-03`, `LS-04`, `LS-10`, `LS-12` | No dependencies, never a panic and never `ParseError::Syntax` (LSO-03) |
| A query-time reader (LuaRocks) | `LS-03`, `LS-04`, `LS-10`, `LS-12` | An unknown or incomplete answer (LSO-03) |

`LS-04`, no panic, holds for all three.

An other format is a file that is neither source code nor markup but that the
index reads: dependency manifests and lockfiles, project and engine files, and
data resources. It has no feature set of its own. What it yields decides the
features that apply: declared dependencies (`LB01`, `ST03`), symbols (the
feature set of the parser that claims it), or evidence used to resolve other
files' relations.

## The routes on `main`

| Route | Examples | Where the code lives | Spec that also applies |
|---|---|---|---|
| Manifest module, routed by file name | `package.json`, `composer.json`, `*.csproj`, `requirements.txt`, `pyproject.toml`, `Pipfile`, `Cargo.toml`, `go.mod`, `*.rockspec`, `project.godot` (editor plugins) | `crates/mct-index/src/manifests.rs` and its private format modules; the result goes to the existing `dependencies` table | [library support](../library-support/spec.md) |
| A `LanguageParser` claims the extension | `project.godot` autoloads, `.tscn` scenes and `.tres` resources (GDScript parser) | The language crate | The claiming parser's category |
| Project configuration stored as resolution evidence | `tsconfig` paths and Cargo package names ([ADR-043](../../../docs/01-architecture/adrs/043-project-config-module-evidence.md)), ASP.NET web roots from the `.csproj` SDK ([ADR-044](../../../docs/01-architecture/adrs/044-framework-web-root.md)), `package.json` `imports` ([ADR-045](../../../docs/01-architecture/adrs/045-package-json-imports.md)), Cargo dependency renames ([ADR-046](../../../docs/01-architecture/adrs/046-cargo-dependency-renames.md)), CMake include directories ([ADR-047](../../../docs/01-architecture/adrs/047-cmake-include-directories.md)), npm workspaces ([ADR-048](../../../docs/01-architecture/adrs/048-npm-workspace-imports.md)), the Vite or webpack `@` alias ([ADR-050](../../../docs/01-architecture/adrs/050-vite-at-alias.md)) | `mct-index`; each of these added a table or column, so one ADR and one schema migration each (see LSO-08) | The ADR |
| A project marker located through a parser hook | `res://` paths relative to the directory holding `project.godot` (`rooted_paths()`, [ADR-051](../../../docs/01-architecture/adrs/051-language-parser-hooks.md)) | The language crate declares the hook; `mct-index` rewrites the paths after parsing | ADR-051 |
| Read at query time, never stored as symbols | Installed LuaRocks trees and `luarocks.lock` | `crates/mct-index/src/luarocks.rs` | [library support](../../../docs/01-architecture/library-support.md) |

The authoritative list of manifest files is the routing in `manifests.rs`
(`manifest_language`); the
[library support](../../../docs/01-architecture/library-support.md) map
names each format module.

## Requirements

| ID | Requirement | Source | Verify |
|---|---|---|---|
| LSO-01 | The change spec names its route from the table above. Dependencies go to a manifest module; symbols go to a parser that claims the extension; resolution evidence goes to `mct-index`, and LSO-08 says when that is a schema change. | [library support](../../../docs/01-architecture/library-support.md), ADR-043 to ADR-051 | Review |
| LSO-02 | Reading never runs, installs or fetches anything. A file that is code in another language (a rockspec is Lua) is read as data: exact constants are folded and anything else stops the reader. | [library support](../../../docs/01-architecture/library-support.md) | Manifest unit tests with a non-constant expression |
| LSO-03 | What unreadable input yields depends on the reader. A rockspec section the reader cannot fold is marked `incomplete`, and a LuaRocks source read at query time that cannot be read makes the answer unknown or incomplete, never absent. Observed on `main` for the formats with tests (`Cargo.toml`, `package.json`, `.csproj`): a file that does not parse yields no dependencies and replaces the stored list, while a file that cannot be read (over the size cap) keeps the last good list and is reported as a read failure. Because a requirement is checked against `dependencies` at read time, a malformed manifest hides the `possible_entry_point` notes that need it (ADR-027, DC-06). | [library support](../../../docs/01-architecture/library-support.md), issue #267; ADR-027 | `malformed_manifest_returns_empty_not_panic` and `malformed_csproj_returns_empty_not_panic` (`crates/mct-index/src/manifests.rs`); `oversized_manifest_keeps_last_good_dependencies_and_reports_failure` (`crates/mct-mcp-server/tests/audit_regressions.rs`); rockspec unit tests |
| LSO-04 | Declared versions are stored as written. A lockfile never replaces the declared version, and nothing predicts the installed version; `luarocks.lock` is read at query time only to report the pin (LSO-05). `composer.lock` is not a manifest. | [library support](../../../docs/01-architecture/library-support.md) | `crates/mct-index/tests/manifests.rs` |
| LSO-05 | Files read at query time go through the exclusion rules, root containment and size caps. | [library support](../../../docs/01-architecture/library-support.md) (LuaRocks) | Tests of the query-time reader |
| LSO-06 | A format module returns `ManifestDependency` values and does not touch SQLite. Routing and deduplication stay in `manifests.rs`. The indexer does not learn an ecosystem's syntax. | [library support](../../../docs/01-architecture/library-support.md#extending-support-safely) | Review; manifest unit tests |
| LSO-07 | A file that is a manifest and a source at the same time follows LSX-06. | [ADR-051](../../../docs/01-architecture/adrs/051-language-parser-hooks.md) | `crates/mct-index/tests/parser_hooks.rs` |
| LSO-08 | Project configuration that the index has to store in a new table or column changes the SQLite schema, a cross-cutting change: issue first. **[Rec]** Record it in an ADR with the migration and the files it reparses, as ADR-043 to ADR-048 and ADR-050 did. Information that fits existing storage needs no migration: a manifest format writes to `dependencies` (the `.csproj` reader added none), a convention rule stores a `PackageRequirement` that is evaluated at read time (ADR-027), an existing `rooted_paths()` hook locates a project marker (ADR-051), and LuaRocks trees are read at query time. The change spec says which case applies. | AGENTS.md cross-cutting changes (rule); ADR-043 to ADR-048 and ADR-050 (migrations 26 to 32); ADR-027; ADR-051; commit `64179f13` (`.csproj` reader, no schema change) | Issue link when the schema changes; otherwise the change spec names the existing table or hook |
| LSO-09 | The implementation map in [library support](../../../docs/01-architecture/library-support.md) gets a row for a new format module, and the `LB01` or `ST03` status moves in the checklists. | [library support](../../../docs/01-architecture/library-support.md#coverage-and-scope) | `check-parser-checklists.py` |

## Examples a change spec must give

- a complete file and the dependencies or symbols it yields;
- each section or table the format can hold, read or skipped;
- a value the reader cannot fold, and the `incomplete` or unknown answer;
- a malformed file, and what the index keeps from the last good version
  (LSO-03);
- when an entry-point rule's requirement names the manifest file, a
  manifest-only edit and the `possible_entry_point` note it shows or hides
  (ADR-027).
