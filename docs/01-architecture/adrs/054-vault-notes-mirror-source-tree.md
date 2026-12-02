# ADR-054: Vault notes mirror the source tree

## Status
Proposed (2026-12-02). Supersedes the "Names and links" part of [ADR-013](013-obsidian-vault-location.md); location, ownership, bounds and the manifest format are unchanged. Publication stays as in [ADR-031](031-vault-publication-by-note.md).

## Context
ADR-013 wrote every note as a flat file under `files/` or `directories/`, named by an 80-character ASCII label plus the full 64-character SHA-256 of the source path, for example `files/crates_mct-obsidian_src_lib.rs_<64 hex>.md`. On this repository that put 1,005 notes in one `files/` folder. Obsidian's file explorer and quick switcher showed one long, hash-suffixed list with no relation to the project layout.

## Decision
- **Mirror the tree.** The file `src/a/lib.rs` becomes `files/src/a/lib.rs.md`; the directory `src/a` becomes `directories/src/a.md`. Each path component gets the same sanitizing as before (ASCII, no reserved device names, no forbidden characters), capped at 60 characters.
- **Bounded depth.** At most 12 source directories become folders; deeper ones are joined with `_` into the twelfth (`d12_d13_d14`). The dashboard's notes reader walks 16 folders deep, so a deeper mirror would hide notes from it, and the cap also bounds path length.
- **Visible folders.** Leading dots are dropped, so `.github/` becomes `github/`. Obsidian hides dot-folders.
- **Digest only on a clash.** A note gets `_<16 hex of the SHA-256 of its source path>` before `.md` when its path, compared case-insensitively, equals another note's path or a folder in the same tree, or when its name ends in `-page-<n>` like a map page. Case-only, normalization and sanitized collisions stay distinct.
- **No empty folders.** When a removed note leaves its folder empty, the publication removes that folder and every empty one above it, up to the vault root. A folder that still holds anything, including a user file, is kept.

## Consequences
- The file explorer shows the project layout; most notes keep their source file name.
- Upgrading moves every generated note once: the manifest lists the old flat paths, so they are removed and the mirrored ones written. User files and `.obsidian/` stay untouched, but bookmarks to old note paths break.
- A note's path can change when another file starts or stops clashing with it. Generated links are rewritten on the same publication.
- Paths are longer for deep trees. Each component and the folder depth are bounded, and Rust's standard library uses long-path forms on Windows.
- Checked against the consumers: on this repository the dashboard lists all 2,299 notes, resolves every one of their 7,322 links, and maps every file note back to its source file.
- No schema, MCP tool or dependency change. Rollback: revert; the next publication moves the notes back to flat names.
