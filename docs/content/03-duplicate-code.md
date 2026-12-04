---
title: Find and review duplicate code
description: Use the mini-consumes-tokens dashboard to find duplicated functions, compare copies side by side, read the verdict, search repeated blocks and record review decisions.
---

# Duplicate code

**Duplicate code** lists groups of functions and methods whose code is identical or nearly identical. Each group is a lead for you to check, not proof that the copies must be merged.

> Two fragments matching does not prove the duplication is unnecessary. Check the context before deciding.

## How duplicates are found

The detector reads each function as a sequence of tokens, normalizes it and looks for sequences that match exactly. By default it erases identifier names and literal values, so `total = price * qty` and `sum = cost * n` match. It is an exact match after normalization: there is **no similarity percentage**.

The dashboard uses the same analysis and defaults as `mct-cli duplicates`: at least 6 lines and 40 tokens, broad normalization, and trivial calls ranked lower. Detection covers the languages whose parser supports it.

## The list

Each row is a group:

| Column | Meaning |
| --- | --- |
| No. | The group's number, such as *Duplicate #12* |
| Symbols | The names of the first six members, then *(+N)* if there are more |
| Files | How many distinct files the group spans |
| Lines | Size of the duplicated code |
| Verdict | What the detector concluded (see below) |
| State | Your review decision |

### Filters and sorting

- **State:** Pending (the default) or All, plus each review state.
- **Files and Folder:** limit the list to a part of the project.
- **More filters:** scope, verdict, language, symbol kind and review state. Filters combine with OR inside a group and AND between groups.
- **Sort:** Priority, Number, Name, Most fragments, Most lines.
- **Saved filters:** ready-made views such as *Unreviewed duplicates*, *Recent false positives* and *Pending findings*. Click **Save current filters** to keep your own. They are saved in this browser.

Filters live in the URL, so you can bookmark a view or send it to a colleague who runs the same project.

### Scope

| Label | Meaning |
| --- | --- |
| Same file | Every copy is in one file |
| Several files | Several files under the same top folder |
| Several folders | Files under different top folders |

### Verdict

| Verdict | Meaning | What to do |
| --- | --- | --- |
| Clean match | The tokens are identical, or differ only by a consistent renaming | Good candidate to merge |
| Check differences | They match, but something differs: literal values, called functions, types, decorators, documentation | Read the differences before deciding |
| Probable false positive | The match is likely meaningless, for example bodies that only chain calls | Usually mark as *False positive* |

The detail panel lists the reasons in words, such as "They only differ by a consistent renaming" or "The called functions differ".

## Open a group

Click a row to open its detail:

- **Evidence and method:** detection method, verdict, size in lines and tokens, priority and scope.
- **Group members:** every location, with file, line range and name. A member links to the file in **Files**, and each file links back to its groups.
- **Review panel:** the state, a note and the history. See [Reviews](05-reviews.md).

## Compare side by side

Click **Compare side by side** (or **Compare** in the list) to open the comparison:

- The copies are shown next to each other with the matching code aligned and the scrolling in sync.
- **Differences (N)** lists every spot where the detector found a difference, by kind: declaration name, parameter, called function, type, literal value, docstring and so on. Click one to jump to its line.
- Use the file tabs to choose which copies to compare, and **Remove from the comparison** to hide one. A group with more than two members starts with the first two.
- Drag the divider, or focus it and use the arrow keys, to resize the panes.

### Review the whole group or one file

At the top of the review panel, choose:

- **All files:** the decision applies to every location in the group and replaces any decision taken for a single file.
- **File A only, File B only…:** the state and note belong to that file only. Use it when one copy is intentional and another is not.

## Copy for AI

**Copy duplicate for AI** copies the group with its context, paths, the checks to run and a report format. Paste it into your AI assistant to ask for a refactor proposal. **Copy list** copies the current list with its identifiers.

## Repeated blocks inside functions

Below the groups, **Repeated blocks inside functions** finds runs of lines that two or more *different* functions share, even when the functions differ elsewhere. It is the same search as `mct-cli duplicates --partial-blocks`.

1. Click **Search for repeated blocks**. It runs only when you ask for it. You can keep using the dashboard while it runs.
2. Each block shows its language, lines, tokens and the functions that contain it. Click a location to open the file at those lines.
3. After a reindex, the result is out of date: click **Search again**.

A block needs at least 6 lines and 40 tokens in two different functions. Lines that a whole-function duplicate group already covers are listed with that group, not here.

> A repeated block is not a proposal to extract it. Whether it can be extracted (variables in and out, control flow, side effects) is not evaluated.

If the search reaches its budget, the panel says **Partial analysis**: more blocks may exist than are listed. If some files have syntax errors or could not be read, it says **Incomplete index**. Blocks have no review state.

## Not available

The analysis does not compute a similarity percentage, a confidence, an editable priority, an assigned reviewer or a detection date. The dashboard says so instead of showing a made-up value.

## From the command line

```sh
mct-cli --root . duplicates                       # the same report, as TOON
mct-cli --root . duplicates --reviewed hide       # leave out false positives and dismissed groups
mct-cli --root . duplicates --partial-blocks      # include repeated blocks
```

Next: [Unused code](04-unused-code.md).
