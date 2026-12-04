---
title: Getting started with the dashboard
description: Start the mini-consumes-tokens dashboard with mct-cli web, open it on localhost, pick a port, stop it and keep it from running forgotten.
---

# Getting started

## Before you start

You need `mct-cli` installed and an index for your project. If you have not built one yet:

```sh
cd /path/to/your/project
mct-cli --root . init
mct-cli --root . status   # shows how many files and symbols were indexed
```

Installation is described in [docs/INSTALL.md](../INSTALL.md).

## Start it

```sh
mct-cli --root . web
```

The command prints an address such as `http://localhost:8787/`. Open it in your browser. No browser opens by itself. Keep the command running while you use the dashboard, and press Ctrl-C to stop it.

The address has no key in it, so you can bookmark it.

## Options

| Option | What it does |
| --- | --- |
| `--port <port>` | Use exactly this port. It is not remembered, and a busy port is an error. `--port 0` takes any free port. |
| `--no-obsidian` | Do not regenerate the Obsidian vault at startup. |
| `--idle-timeout <minutes>` | Close the server after this many minutes without use. `0` means never. |

```sh
mct-cli --root . web --port 9000
mct-cli --root . web --idle-timeout 0
```

### How the port is chosen

- First run: `8787` if it is free, otherwise a free port.
- Later runs: the same port as last time, if it is free. It is stored in `.mct-index/web-port`.
- Each project remembers its own port, so you can run dashboards for several projects at once.

## It closes itself when you stop using it

By default the server stops after 30 minutes without use, so a forgotten dashboard does not keep its port and file watcher. Only your own input counts as use: keys, clicks, scrolling and moving between pages. The page's automatic checks do not keep it alive. After 5 minutes without input, the page also stops checking for a new index until you touch it again.

Change both times under **Settings → Background use**, or pass `--idle-timeout` for one run. To start again, run `mct-cli --root . web`.

## It follows your changes

While the dashboard runs, it picks up a new index after a reindex and reloads its data on the next request. If you edit `.mctignore` from the dashboard, it reindexes by itself within a few seconds.

The header shows the index state:

| State | Meaning |
| --- | --- |
| Ready | The index matches the files on disk |
| Out of date | Files changed after the last indexing run; run `mct-cli --root . reindex` |
| Indexing | A reindex is running |
| Paused | Live checks are paused after a while without input |
| Failed | The last indexing run failed |

## Is it safe?

- The server listens only on `127.0.0.1`. Other machines cannot reach it.
- Requests from other websites are refused: the server checks `Host`, `Origin` and `Sec-Fetch-Site`, and every change needs a per-session CSRF token.
- A strict content policy blocks remote scripts, fonts and styles.
- Other programs on the **same machine** can reach `127.0.0.1:<port>`. Use the dashboard on a machine you trust. On a shared machine, start it with an explicit `--port` when you need it and stop it afterwards.

## The layout

- **Side menu:** Overview, Indexed code, Duplicate code, Unused code, Search, Dependencies, Reviews, Statistics, Obsidian notes, Settings, and **Files** (the unified workspace).
- **Header:** the active repository, the index state, notifications, theme, language and **Refresh data**.
- **Global search:** press Ctrl K (⌘ K on a Mac) from any page. See [Files, code and search](06-files-code-search.md).

Next: [the Overview page](02-overview.md).
