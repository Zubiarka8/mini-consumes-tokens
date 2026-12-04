---
title: The local dashboard
description: See duplicate code, unused code, dependencies and notes for your project in a browser on localhost. Free, local, nothing leaves your machine.
---

# The local dashboard

`mct-cli web` opens a dashboard for your project in your browser, on `localhost`. It reads the index that mini-consumes-tokens already built and lets you:

- find **duplicate code**, compare the copies side by side and decide what to do with each group;
- find **unused code**, see why each candidate was flagged and record whether it is really unused;
- follow **dependencies** between files and spot import cycles;
- browse every **indexed file and symbol**, with its findings, references and notes;
- read the generated **Obsidian notes** and their graph;
- keep a **review history** that the command line reads too.

It is free, like the rest of mini-consumes-tokens: no account, no paid plan, no telemetry. The server listens only on `127.0.0.1`, and your code stays on your machine.

## Start in two minutes

```sh
cd /path/to/your/project
mct-cli --root . init     # once, if the project is not indexed yet
mct-cli --root . web      # prints http://localhost:<port>/
```

Open the address it prints. Then go to **Duplicate code** or **Unused code** in the side menu. Full steps are in [Getting started](01-getting-started.md).

## Guides

| Guide | Read it to |
| --- | --- |
| [Getting started](01-getting-started.md) | Start, stop and bookmark the dashboard, and choose a port |
| [Overview page](02-overview.md) | Read the project health, pending reviews and notices |
| [Duplicate code](03-duplicate-code.md) | Find, compare and review duplicate groups and repeated blocks |
| [Unused code](04-unused-code.md) | Check dead-code candidates without deleting the wrong thing |
| [Reviews](05-reviews.md) | Use review states, notes and history, and share them with the CLI |
| [Files, code and search](06-files-code-search.md) | Browse files and symbols, search, and edit `.mctignore` |
| [Dependencies](07-dependencies.md) | Explore the import graph, cycles and unused files |
| [Obsidian notes](08-obsidian-notes.md) | Read the generated vault and its graph |
| [Statistics and settings](09-statistics-settings.md) | Check measurements, theme, language and background use |
| [Workflows](10-workflows.md) | Follow step-by-step routines for cleanups, refactors and team reviews |
| [FAQ and troubleshooting](11-faq.md) | Solve common problems |

## What the dashboard never does

- It never edits or deletes your source code. It writes only review decisions, `.mctignore` and `.gitignore`, and only when you save them.
- It never invents a number. Anything the index does not record (similarity percentage, severity, token savings, history of earlier analyses) is shown as **Not available**.
- It never sends data anywhere. There are no remote scripts, fonts or images.
