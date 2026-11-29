# Capability: library support

Status: Draft, not reviewed yet (2026-11-29). Describes `main` on that date.

Requirements for any change that makes the index understand a library or a
package ecosystem better. Framework conventions (entry points, routes,
templates) add the requirements in [framework-support.md](framework-support.md).

## Objective

An agent asking about application code that uses a library gets relations
that reflect the library's real behavior where the source proves it, and an
explicit "not modeled" where it does not. A supported language never implies
complete library support.

## Three independent responsibilities

From [library support](../../../docs/01-architecture/library-support.md):

| Responsibility | Feature | Where it lives |
|---|---|---|
| Detect declared packages | `LB01` | `crates/mct-index/src/manifests/` format modules; routing and deduplication in `manifests.rs` |
| Index application source | the language's feature set | The language parser |
| Capture relationships a library or framework introduces | `LB02`–`LB05` | The language parser, and `crates/mct-lang-<language>/src/libraries/<name>/` for library-specific code |

A change spec names which of the three it changes. Most changes touch one.

## Kinds of library module on `main`

| Kind | Examples | What it means |
|---|---|---|
| Test-only pin (`#[cfg(test)]`) | React, Django, Flask, Bootstrap, Tailwind, most Python libraries | The shared parser already handles the pattern; the module pins it with tests. No production code |
| Production extraction | Laravel, Vue, Angular, jQuery, cffi | Code called explicitly by the language parser, with tests next to it |
| Namespace object | Lodash, Underscore, GSAP, Modernizr (`libraries/namespaces.rs`) | A member call on the library's global object is external when the file imports, requires or never binds it |

A folder's existence does not mean production support. The module doc states
the real scope.

## Requirements

| ID | Requirement | Source | Verify |
|---|---|---|---|
| LIB-01 | The change spec names the responsibility it changes and the kind of module it adds or edits. | [library support](../../../docs/01-architecture/library-support.md#extending-support-safely) step 1 | Review |
| LIB-02 | A new dependency file goes into a private format module under `crates/mct-index/src/manifests/`. The module returns `ManifestDependency` values and does not access SQLite; `manifests.rs` keeps routing and deduplication. | [library support](../../../docs/01-architecture/library-support.md#implementation-map) | Manifest unit tests; `crates/mct-index/tests/manifests.rs` |
| LIB-03 | Language parsers do not read manifests or install packages. A rule that depends on a declared package is stored as a `PackageRequirement` and evaluated at read time against `dependencies`. | [library support](../../../docs/01-architecture/library-support.md), [ADR-027](../../../docs/01-architecture/adrs/027-possible-entry-points.md) | `crates/mct-index/tests/entry_points.rs` (manifest-only edit) |
| LIB-04 | Library-specific extraction and focused regressions go under `crates/mct-lang-<language>/src/libraries/<name>/mod.rs`, with English, lowercase, established package names. The module doc states the scope first. | AGENTS.md libraries and frameworks | Review |
| LIB-05 | A test-only module uses `#[cfg(test)]`. Shared grammar and traversal stay outside library directories. No empty adapters, no duplicated language behavior. | AGENTS.md; [library support](../../../docs/01-architecture/library-support.md#library-directory-layout) | Review |
| LIB-06 | Library source is never indexed and nothing is installed. `node_modules/` and `vendor/` are built-in exclusions. | [library support](../../../docs/01-architecture/library-support.md#coverage-and-scope) | Review |
| LIB-07 | A library call proven external does not land on a same-named project symbol. A name the same file adds to the library (`_.mixin({…})`) stays the project's. | CONTRIBUTING framework table (Lodash row) | Parser tests for the external and the project case |
| LIB-08 | Every claim has a scope: the versions checked, how (official documentation with the date it was read, a real application, a documentation-derived fixture), and the patterns pinned. A pinning test is not production support. | [library support](../../../docs/01-architecture/library-support.md#laravel), [library module template](../../../docs/06-templates/library-module-template.md) | The change spec's examples and decisions |
| LIB-09 | The change spec lists what the library does that the index does not model. The same list goes into the coverage record. | CONTRIBUTING framework table ("Not modeled") | Review |
| LIB-10 | Tests sit at the right levels: a focused regression in the library module; a corpus scenario under `tests/corpus/project/<scenario>/` with every external dependency named with an exact version; an index integration test when the relation crosses files. Multi-file fixtures stay in `tests/` and keep their paths. | AGENTS.md; CONTRIBUTING language corpus; [library module template](../../../docs/06-templates/library-module-template.md#4-choose-tests-at-the-right-levels) | `scripts/unix/corpus-report.sh <lang>` (runs `--test corpus` and `--lib libraries`) |
| LIB-11 | Behavior-preserving refactors keep the corpus snapshots unchanged. A behavior change explains every `expected.snap` change. | [library support](../../../docs/01-architecture/library-support.md#extending-support-safely) step 4 | `expected.snap` diff in the PR |
| LIB-12 | Records move in the same PR: the [CONTRIBUTING framework table](../../../CONTRIBUTING.md#frameworklibrary-coverage-beyond-the-language-table), [library support](../../../docs/01-architecture/library-support.md) (map row or library section), the [by-library checklist](../../../docs/02-crates/parsers/checklists/by-library.md) (`LB01`–`LB05`), and `internal/corpus-progress.md` when the corpus changes. | AGENTS.md; CONTRIBUTING | `python3 scripts/check-parser-checklists.py` |
| LIB-13 | A generic relation the model does not have (a dedicated "component renders component") is a change to the symbol model and schema: issue first. | CONTRIBUTING, after the framework table | Issue link |

## What a change spec adds

A folder in `specs/changes/library-support/` holds, for one library:

- the library, its package name in each manifest, and the versions in scope;
- the evidence the claims rest on, with dates;
- an examples table: application code, the relations expected, the relations
  that must not appear;
- the not-modeled list;
- the dead-code consequences ([DC spec](../code-analysis/dead-code/spec.md));
- decisions, risks and tasks.

## Commands

```sh
scripts/unix/check.sh -p mct-index
scripts/unix/check.sh -p mct-lang-<language>
scripts/unix/corpus-report.sh <language>
python3 scripts/check-parser-checklists.py
```
