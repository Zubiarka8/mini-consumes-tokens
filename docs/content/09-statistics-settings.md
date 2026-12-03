---
title: Statistics and settings
description: Check the real measurements of the mini-consumes-tokens dashboard and set theme, language, background use, MCP idle time and local browser data.
---

# Statistics and settings

## Statistics

**Statistics** shows only real measurements from this server. What is not measured is marked as such.

| Measurement | What it is |
| --- | --- |
| Snapshot load | Time from opening the index to having duplicates and unused code analyzed, measured once at startup |
| Duplicate analysis | Duration of the duplicate analysis |
| Dead-code analysis | Duration of the unused-code analysis |
| Database size | Size of `index.sqlite3` |
| Search latency (median) | Server time per search in this session |
| Local API latency | p50 and p95 per API route, up to 500 samples each, without network or rendering time |
| Index distribution | Functions, classes, variables, imports, types, modules and macros |

Token usage, MCP response size, memory and incremental indexing are marked *Not measured* with the reason. No performance gain or token saving is claimed here without a reproducible benchmark.

Click **Refresh** to measure again, and **Export measurements** to download the data.

## Settings

### Appearance

- **Theme:** Light, Dark or System.
- **Language:** English or Español.

Both are saved in this browser and shared with your other projects' dashboards.

### Background use

| Setting | Default | What it does |
| --- | --- | --- |
| Close the server after no use | 30 minutes | Stops the dashboard after that time without your input. 5 to 180 minutes, a custom value, or never. |
| Pause live updates after no input | 5 minutes | Stops the page's checks for a new index until you touch it |
| Close MCP servers after no use | Off | Each assistant's `mct-mcp-server` exits after that long without an index query. The assistant does not restart it, so the next query fails until you restart the assistant. |

These preferences are also saved in `.mct-index/web-settings.json`, so they survive clearing your browser data, using another browser, or restarting the server.

### Local server

The snapshot, the last indexing run, the address (`127.0.0.1:<port>`), the reviews file and the Obsidian vault.

### Backend capabilities

A table of what this dashboard can and cannot do. What is not available is not simulated:

| Available | Not available |
| --- | --- |
| Indexed symbols, duplicate detection, unused code, reviews with history, import graph, import cycles, keyword search, literal search, reading notes | Findings history, call graph (it is in the MCP server), semantic search, editing notes, open in Obsidian, reindex from the panel, token measurement, similarity percentage, finding confidence, severity, assigned reviewers |

### Local browser data

Remembered filters, saved filters, and recent and saved searches. **Reset** erases them from this browser. Review decisions are not touched.

### Keyboard shortcuts

| Keys | Action |
| --- | --- |
| Ctrl K / ⌘ K | Open the global search |
| `/` | Focus the search |
| Arrow keys | Move through lists and tables |
| Esc | Close or clear |

Every page works with the keyboard only.

Next: [Workflows](10-workflows.md).
