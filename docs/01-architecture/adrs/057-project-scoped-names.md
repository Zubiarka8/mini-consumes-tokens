# ADR-057: Names resolve inside their project

## Status
Accepted (2026-12-29). Approved by the owner; the decision is recorded in issue [#809](https://github.com/Zubiarka8/mini-consumes-tokens/issues/809): migration 45, `RootedPaths::marker` also bounding names, and files under no marker staying visible to every project.

## Context
- A repository can hold many Godot projects. Autoloads and `class_name` globals exist only inside one, but candidates were matched by name across the repository.
- On a collection of 140 projects, 723 of 20,211 relations with candidates had one in another project, and 191 had only those. They read as ambiguous, or as resolved to the wrong file.

## Decision
- `files.project` (migration 45) holds the directory of the nearest `RootedPaths::marker` above the file ([ADR-051](051-language-parser-hooks.md)), or `NULL`. The indexer sets it at the end of every run, before the candidates are refreshed, so a marker that comes or goes also moves files the run did not read. Relations that name a symbol of a moved file, by its name or by an alias such as a scene's `uid://`, are resolved again.
- `relation_candidates_view` offers no symbol of another project. The rule also bounds the inheritance walk and the check that an own member hides an inherited one: otherwise a class of another project could hide the right target.
- Two cases stay open on purpose. A relation that pins its target's file is exact already. A file under no marker (a shared addon beside its demo projects) is visible from every project.
- A language without `rooted_paths` has `NULL` everywhere, so its candidates do not change.

## Consequences
- The stored table and the view of [ADR-056](056-stored-relation-candidates.md) get the same rule; the oracle test covers it.
- Migration 45 queues GDScript files, failed ones included, for one reparse. Other files are not read again.
- `res://` paths are rooted when a file is parsed. After a `project.godot` is added, moved or deleted, unchanged files keep the old root until `reindex --force`.
- A `project.godot` hidden by an ignore file still roots `res://` paths, which are read from disk, but bounds no names, which are read from the index.

## Upgrade and rollback
- Upgrade: open the index with the new binary and run a plain `reindex`. Migration 45 adds a nullable column, replaces a view and clears the hashes of GDScript files. It deletes no rows, and review decisions stay.
- An older binary refuses the migrated index, and there is no in-place downgrade. To go back, stop every MCP server and dashboard that uses the index, then run, with the old binary:

  ```sh
  mct-cli --root <project> clean --yes --all
  mct-cli --root <project> init
  ```

  - Kept: review decisions (`review-decisions.toon`) and finding numbers, which cannot be rebuilt. Do not add `--include-reviews`, and do not delete `.mct-index/` by hand: both lose them.
  - Rebuilt by `init`: the index and the Obsidian vault.
  - Lost: the dashboard settings, its remembered port and the local error log.
  - `clean --yes` without `--all` only compacts the database, so the old binary still refuses it.

## Verification
- `mct-index/src/candidates.rs` `a_name_reaches_no_symbol_of_another_project`.
- `mct-mcp-server/tests/gdscript.rs` `names_resolve_inside_their_godot_project`, and `a_uid_link_follows_a_project_marker_like_a_fresh_index`, which adds and removes a marker through both reindex paths and compares each state with a fresh index.
- The same collection after the change: no relation has a candidate in another project, and relations with several candidates fell from 889 to 331.
- This repository indexed before and after: the candidates of the other 23 languages are identical.
