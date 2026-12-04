---
title: Dashboard FAQ and troubleshooting
description: Answers about the mini-consumes-tokens dashboard covering cost, privacy, accuracy of duplicate and dead-code findings, ports, stale data and read-only reviews.
---

# FAQ and troubleshooting

## Questions

**Does it cost anything?** No. The dashboard is part of mini-consumes-tokens, which is free and open source under the Apache License 2.0. There is no paid plan, account or usage limit.

**Does my code leave my machine?** No. The server listens only on `127.0.0.1` and loads no remote scripts, fonts or images. There is no telemetry.

**Can it delete or change my code?** No. It writes only review decisions, `.mctignore` and `.gitignore`, and only when you save them.

**Do I need an AI assistant?** No. The dashboard works on its own. The **Copy for AI** buttons are there if you use one.

**How accurate are the duplicates?** A group is an exact match after normalization, so the copies really are the same token sequence. Whether merging them is a good idea is your call; the **Verdict** and **Differences** help you decide.

**How accurate is the unused code?** It is a heuristic: no indexed reference by name. It misses uses through reflection, dynamic dispatch, macros, other languages, runtime configuration and code outside the repository. Treat every candidate as a question, not an answer.

**Why is there no similarity percentage or severity?** The analysis does not compute them, and the dashboard does not invent numbers.

**Can my team share decisions?** Decisions are local to each project checkout. The command line reads them with `--reviewed`. See [Workflows](10-workflows.md#review-as-a-team).

**Can I use it in Spanish?** Yes. Choose **Español** in the header or under **Settings**.

## Problems

**"port N on 127.0.0.1 is unavailable"**
You passed `--port` with a busy port. Choose another, use `--port 0` for any free port, or leave out `--port` to let the dashboard pick one.

**The dashboard stopped by itself.**
It closes after 30 minutes without use. Run `mct-cli --root . web` again, or change the time under **Settings → Background use** or with `--idle-timeout`.

**The header says "Out of date".**
Files changed after the last index. Run `mct-cli --root . reindex`; the dashboard picks up the new index on the next request.

**A finding I dismissed came back as "Review again".**
Its code changed. Old decisions never hide changed code. Check it again.

**"Reviews are read-only".**
A review file could not be read. See [Reviews](05-reviews.md#if-reviews-are-read-only).

**The Obsidian page is empty.**
The vault was not generated. Start the dashboard without `--no-obsidian`, or run `mct-cli --root . obsidian`.

**Some files show syntax errors.**
The parser stopped at an error and indexed only part of the file. **Overview → Project health → Syntax errors** lists each file and line.

**The lists are full of vendored or generated code.**
Exclude it with `.mctignore`. See [Workflows](10-workflows.md#keep-the-index-clean).

More help: [docs/INSTALL.md troubleshooting](../INSTALL.md#troubleshooting) and [GitHub issues](https://github.com/Zubiarka8/mini-consumes-tokens/issues).
