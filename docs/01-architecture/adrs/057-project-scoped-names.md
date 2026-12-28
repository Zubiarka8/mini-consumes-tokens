# ADR-057: Names resolve inside their project

## Status
Proposed (2026-12-28).

## Context
- A repository can hold many Godot projects. Autoloads and `class_name` globals exist only inside one, but candidates were matched by name across the repository.
- On a collection of 140 projects, 723 of 20,211 relations with candidates had one in another project, and 191 had only those. They read as ambiguous, or as resolved to the wrong file.

## Decision
- `files.project` (migration 45) holds the directory of the nearest `RootedPaths::marker` above the file ([ADR-051](051-language-parser-hooks.md)), or `NULL`. The indexer sets it at the end of every run, before the candidates are refreshed, so a marker that comes or goes also moves files the run did not read.
- `relation_candidates_view` offers no symbol of another project. The rule also bounds the inheritance walk and the check that an own member hides an inherited one: otherwise a class of another project could hide the right target.
- Two cases stay open on purpose. A relation that pins its target's file is exact already. A file under no marker (a shared addon beside its demo projects) is visible from every project.
- A language without `rooted_paths` has `NULL` everywhere, so its candidates do not change.

## Consequences
- The stored table and the view of [ADR-056](056-stored-relation-candidates.md) get the same rule; the oracle test covers it.
- Migration 45 queues GDScript files, failed ones included, for one reparse. Other files are not read again.
- `res://` paths are rooted when a file is parsed. After a `project.godot` is added, moved or deleted, unchanged files keep the old root until `reindex --force`.

## Verification
- `mct-index/src/candidates.rs` `a_name_reaches_no_symbol_of_another_project`.
- `mct-mcp-server/tests/gdscript.rs` `names_resolve_inside_their_godot_project`.
- The same collection after the change: no relation has a candidate in another project, and relations with several candidates fell from 889 to 331.
- This repository indexed before and after: the candidates of the other 23 languages are identical.
