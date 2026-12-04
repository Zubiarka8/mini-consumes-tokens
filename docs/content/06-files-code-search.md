---
title: Browse files and symbols, search, and edit exclusions
description: Explore indexed files and symbols in the mini-consumes-tokens dashboard, search code and notes with Ctrl K, and edit .mctignore and .gitignore safely from the browser.
---

# Files, code and search

## Files: the unified workspace

**Files** shows the indexed file tree on the left and a viewer on the right. Pick a file to see:

| Tab | What it shows |
| --- | --- |
| Code | The source with line numbers, plus a summary and an outline of its symbols |
| Findings | The duplicate groups and unused-code candidates in this file |
| References | Import relations: the files it imports and the files that import it |
| Notes | The Obsidian notes linked to this file |

Right-click actions copy the file path, the folder path or its parent folder. Several files can stay open in tabs.

### Edit exclusions from the explorer

- **View and edit .mctignore:** patterns kept out of the index, on top of the built-in exclusions (secrets, `node_modules`, `target`, `.git` and others). They can never re-include those.
  - Add a line `@import-gitignore` to also leave out everything `.gitignore` excludes. **Import .gitignore** adds that line for you.
  - **Use template** starts from a sample file. **Discard changes** reverts.
  - After **Save .mctignore**, the dashboard reindexes by itself within a minute and the page updates. There is nothing to run.
- **View and edit .gitignore:** your project's own git file. Saving it changes your working tree, and git shows it as a change.

If the file changed on disk while you were editing, nothing is saved and the current content is shown.

## Indexed code

**Indexed code** is a table of every symbol in the index:

- Tabs by kind: Functions, Classes, Types, Variables, Modules, Imports, Macros.
- Filters: file or path, language, extension, references (none, 1 or more, 5 or more) and findings (with duplicates, with unused code, none).
- Columns: symbol, kind, language, path, line, references and findings.

Open a symbol to see its code preview, its known references, related symbols, possible duplicates, unused-code signals and linked notes. References are matched by name, so symbols with the same name share a count.

**Tip:** filter *References → No references (0)* to see every symbol with no references, including the ones the unused-code analysis leaves out.

## Search

### Global search: Ctrl K

Press Ctrl K (⌘ K on a Mac) on any page. Type a function name, a path or a word from a note. Results are grouped into files, symbols, notes and findings, and the box also runs commands: go to a page, change the theme, show or hide the side menu, open the workspace. Use the arrow keys and Enter.

Press `/` to focus the search, and Esc to close or clear.

### The Search page

**Search** gives full results with scopes: All, Code, Symbols, Files, Duplicates, Unused code, Obsidian and Dependencies. Sort by relevance, path or name. Recent and saved searches stay in this browser.

Search here is **keyword search** over symbol names, paths, text literals from the code, and notes. Search by meaning is not offered in the dashboard. Your AI assistant gets it through the MCP server built with the optional `semantic` feature.

Next: [Dependencies](07-dependencies.md).
