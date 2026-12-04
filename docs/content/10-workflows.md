---
title: Dashboard workflows
description: Step-by-step routines with the mini-consumes-tokens dashboard, covering a first cleanup session, a duplicate-merge pass, safe dead-code removal, a pre-refactor check and a team review.
---

# Workflows

## Your first 15 minutes

1. `mct-cli --root . web` and open the address.
2. On **Overview**, note the number of duplicate groups and unused candidates, and check **Project health** for syntax errors.
3. Open **Duplicate code**, keep the **Pending** filter, sort by **Most lines**, and open the first group.
4. Click **Compare side by side** and read the **Differences**.
5. Decide: **Confirm duplicate**, **Not a duplicate**, or **Dismiss…** with a reason.
6. Do the same for three candidates in **Unused code**.

You now have a reviewed sample, and the counters on **Overview** show your progress.

## Merge duplicates

1. **Duplicate code** → **More filters** → *Verdict: Clean match*. These are the safest groups.
2. Sort by **Most lines** or **Most fragments** to start where merging saves the most.
3. Open a group, compare, then **Copy duplicate for AI** and paste it into your assistant to get a refactor proposal.
4. Merge the code in your editor and run your tests.
5. Back in the dashboard, **Mark resolved**. After the next reindex, the group disappears. If it is still detected, it shows *Resolved, but still detected*.

For copies that are intentional, such as generated code or a fixed API surface, choose **Not a duplicate** so they stop coming back.

## Remove dead code safely

1. **Unused code** → filter *Confidence: High*. Start with private symbols: the detail shows each candidate's visibility, and a public one may be used outside the repository.
2. Open a candidate, read **Why it was detected** and **Limits of the analysis**, and check for a *Possible framework entry point*.
3. Search the name with Ctrl K to look for uses in notes, literals or config.
4. If you are unsure, ask your assistant with **Copy unused code for AI**. It can check callers through the MCP server.
5. Delete in your editor, run the tests, then **Mark resolved**. If something uses it, mark **It is used** instead.

## Before a refactor

1. **Dependencies** → focus the module you will change. Note its **Dependents (N)**.
2. **Show → Only cycles**. A cycle through your module makes the refactor riskier.
3. **Files** → open the main file → the **Findings** tab, to clean duplicates there first.
4. Ask your assistant for `impact_analysis` on the symbols you will change.

## Review as a team

Each person runs the dashboard locally, so decisions are saved in each person's `.mct-index/`. To work as a team:

- Agree on the meaning of each state, for example: *Dismissed* means "accepted debt", and needs a reason.
- Share a view by sending its URL: filters live in the URL, and the same project gives the same view.
- Use the command line in scripts and CI: `mct-cli --root . duplicates --reviewed hide` and `mct-cli --root . dead-code --reviewed hide` report only what still needs a decision.
- Track progress with the **Pending review** counter on **Overview**.

## Keep the index clean

If the lists are full of findings in vendored or generated code, exclude it:

1. **Files** → **View and edit .mctignore**.
2. Add the folders, or click **Import .gitignore**.
3. **Save .mctignore**. The dashboard reindexes by itself, and the findings in those folders disappear.
