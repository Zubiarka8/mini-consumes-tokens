---
title: Read the generated Obsidian notes
description: Browse the code atlas that mini-consumes-tokens writes as an Obsidian vault, with its notes, tags, backlinks, graph and links to code, right in the local dashboard.
---

# Obsidian notes

Every indexing run writes a compact code atlas to `.mct-index/obsidian/`: a root `index.md`, directory maps, and one note per indexed file that lists its imports and symbols with line ranges. Your source text is not copied into the vault.

**Obsidian notes** reads that vault in the dashboard. You do not need Obsidian installed.

## Views

| View | What it shows |
| --- | --- |
| Notes | The note list and a reader |
| Graph | All notes and their links |
| Tags | Notes grouped by tag |
| Backlinks | Which notes link to which |
| Related code | Notes linked to indexed source files |

## Filters

Folder, tags, type (files, folders, other notes), relation (linked to a source file, with backlinks, with duplicate code, with unused code) and modification date.

## The reader

Notes render with callouts, wikilinks, embeds, tags, footnotes and highlighted code. Hover a wikilink to preview it. The side panel shows the frontmatter, internal links, backlinks, and **Related code** with the file's findings: *N duplicates, M dead-code candidates*.

- **Copy link** copies a Markdown link to the note.
- **Show in the graph** focuses the note in the graph.

The vault is read-only in the dashboard. Editing and *Open in Obsidian* are not available.

## The graph

Edges are verified Markdown links between notes. Use **Orphan notes** to show all notes, connected ones only, or orphans only.

Vaults with more than 250 notes are drawn in one WebGL graph coloured by community, with sliders:

- **Display:** node size, link thickness, text fade threshold.
- **Forces:** center force, repel force.

## Open it in Obsidian too

In Obsidian, choose **Open folder as vault** on `.mct-index/obsidian/`. Your own notes and `.obsidian/` settings survive regeneration.

To start the dashboard without regenerating the vault, use `mct-cli --root . web --no-obsidian`. If the vault is empty, start the dashboard without `--no-obsidian`.

Next: [Statistics and settings](09-statistics-settings.md).
