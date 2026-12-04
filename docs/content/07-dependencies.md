---
title: Explore the dependency graph
description: See which files import which in the mini-consumes-tokens dashboard, find import cycles and files nobody imports, and switch between graph, tree and table views.
---

# Dependencies

**Dependencies** draws the import connections between your project's files and modules. Use it to answer:

- What does this module depend on, and what depends on it?
- Are there import cycles?
- Which files does nothing import?

## Views

| View | Best for |
| --- | --- |
| Graph | Seeing clusters and cycles at a glance |
| Tree | Following outgoing imports from one node. Cycles are cut when a node repeats. |
| Table | Sorting nodes by imports and importers |

## Controls

- **Level:** Modules (folders) or Files.
- **Group by:** how many folder levels form one module.
- **Show:** everything, **Only cycles**, or **Only unused (nobody imports them)**.
- **Depth:** how many hops to show around a focused node.

On a large project the graph shows the most connected nodes first, with *Showing N of M nodes*. Click **Show all** to see the rest.

## Focus on one node

Click a node, then:

- **Focus:** show only its surroundings. **Clear focus** returns to the whole graph.
- **Expand neighbors:** add the next ring of imports.
- **Open file** or **View symbols:** jump to the code.

The side panel lists **Dependencies (N)** and **Dependents (N)**.

## Legend

| Mark | Meaning |
| --- | --- |
| Selected | The focused node |
| No incoming imports | An entry point, or a file nothing imports |
| Internal dependency | A normal imported file |
| Unused | Nothing imports it |
| Cycle detected | Part of an import cycle |

When the project has cycles, the page says *There are N import cycles in the project*. Click **Show the N cycles** to see only those.

## External packages

**Declared external packages** lists the dependencies from your manifests (such as `Cargo.toml` or `package.json`). They are listed, not drawn in the graph.

## Limits

Only import edges are drawn. Calls and references between symbols are not shown here, because they are not verified at file level. Your AI assistant gets the call graph through the MCP server (`find_callers`, `impact_analysis`).

From the command line or your assistant, `get_dependency_graph` gives the same answer and can export it as Mermaid or DOT. See [docs/USAGE.md](../USAGE.md#module-dependency-graph).

Next: [Obsidian notes](08-obsidian-notes.md).
