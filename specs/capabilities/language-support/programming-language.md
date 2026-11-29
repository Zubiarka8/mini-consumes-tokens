# Category: programming language

Status: Draft, not reviewed yet (2026-11-29). Applies with the
[common requirements](spec.md) `LS-01`–`LS-17`.

A programming language is a language whose files declare callable code and
types: Rust, Python, JS/TS, Java, Kotlin, C#, C++, Go, PHP, Lua, GDScript, Bash
and PowerShell on `main`. Scripting languages belong here too; they mark more
features not applicable.

## Feature set

The features are defined once, in
[features.md](../../../docs/02-crates/parsers/features.md#code-languages). A
change spec cites them by ID and gives each one a status.

| Group | IDs | What tools depend on it |
|---|---|---|
| Functions and methods | `FN01`–`FN10` | Every tool that lists or resolves callables |
| Types | `TY01`–`TY16` | Parents for methods and fields; `find_symbol`, `list_symbols`, skeletons |
| Fields, constants, variables | `DA01`–`DA07` | Symbol lookup |
| Relations | `RE01`–`RE10` | Callers, references, impact analysis, dependency graph, dead code |
| Search and lookup | `SE01`–`SE05` | End-to-end MCP checks |
| Code quality | `QU01`, `QU02` | `find_dead_code`, `mct-cli duplicates` |
| Structure | `ST01`–`ST03` | `get_dependency_graph`, `get_file_skeleton`, `get_indexing_status` |

## Requirements

| ID | Requirement | Source | Verify |
|---|---|---|---|
| LSP-01 | Every feature of the set has a status for the language: done, partial with the forms that work, not done, or not applicable with the reason. Not applicable rows are left out of the totals. | [by-language checklist](../../../docs/02-crates/parsers/checklists/by-language.md) | `python3 scripts/check-parser-checklists.py` |
| LSP-02 | A method is indexed as `method` with its owner (class, struct, impl, table or script) as parent. A nested declaration keeps its outer declaration as parent. | `FN02`, `FN04`, `TY11` | Parser test per form |
| LSP-03 | `tests/parse.rs` has at least a function-and-call extraction test, one test of the language's distinctive syntax (generics, templates, decorators or the equivalent), and a syntax-error test. | CONTRIBUTING step 5 | `scripts/unix/new-language-check.sh <name>` checks the file and the syntax-error assertion; review checks the other two |
| LSP-04 | A call or import carries the evidence the parser can read (qualifier, module, pinned path), so resolution does not depend on the name alone. A call to the standard library or a third-party package is external when the parser can prove it. | [ADR-002](../../../docs/01-architecture/adrs/002-qualified-relation-resolution.md); JS/TS namespace libraries in [library support](../../../docs/01-architecture/library-support.md#library-directory-layout) | Corpus `relation(...)` assertions; `build_context_pack` lists external names |
| LSP-05 | A literal import path resolves to the project file. An import the parser cannot resolve does not become a false external entry in the dependency graph. | `RE04`, `ST01` | Index integration test |
| LSP-06 | When a whole file is one class (GDScript), the parser sets `file_is_class()` so the skeleton lists the members. Otherwise the skeleton lists top-level declarations with bodies collapsed. | [ADR-051](../../../docs/01-architecture/adrs/051-language-parser-hooks.md), `ST02` | MCP skeleton test |
| LSP-07 | Paths relative to a project marker (`res://` from the directory holding `project.godot`) use `rooted_paths()`, not a language branch in the indexer. | [ADR-051](../../../docs/01-architecture/adrs/051-language-parser-hooks.md) | `crates/mct-index/tests/parser_hooks.rs` |
| LSP-08 | If the language has HTTP clients or route declarations that ADR-038 covers, a literal endpoint becomes a join point; a computed path or an ambiguous handler gives none. | `RE10`, [ADR-038](../../../docs/01-architecture/adrs/038-declared-join-points.md) | Join-point tests |
| LSP-09 | The manifest of the language's ecosystem, if any, follows the [library support spec](../library-support/spec.md) and is recorded as `ST03`. | [library support](../../../docs/01-architecture/library-support.md) | `crates/mct-index/tests/manifests.rs` |

## Examples a change spec must give

The change's `examples.md` has one row per construct it maps. A minimum set
for a programming language:

- a free function and a call to it from another function;
- a method in a type, with the type as parent;
- an import of another project file;
- the distinctive syntax of LSP-03;
- an unresolvable call that stays ambiguous;
- a malformed file that returns `ParseError::Syntax`.

## Known variation between languages

Do not assume one language's behavior holds for another. On `main`, for
example, dead code checks only types in Java and skips methods in C#
(`QU01`), and GDScript top-level functions are methods because the file is a
class (`FN01` not applicable). The checklist row is the record.
