---
title: The Overview page
description: Read the mini-consumes-tokens dashboard overview, including indexed symbols, duplicate groups, unused code candidates, pending reviews, project health and notices.
---

# The Overview page

**Overview** is the first page. It answers one question: what in this project needs a look?

## Counters

| Counter | What it counts |
| --- | --- |
| Indexed symbols | Functions, classes, types and other symbols in the index |
| Files analysed | Indexed files |
| Duplicate groups | Groups of duplicated code. Open them in [Duplicate code](03-duplicate-code.md). |
| Unused candidates | Symbols with no references by name. Open them in [Unused code](04-unused-code.md). |
| Pending review | Findings nobody has decided on yet |
| False positives | Findings marked as not a real problem |
| Indexed Obsidian notes | Notes in the generated vault |

**Duration of the last indexing run** shows *Not recorded* when the index has no record of it.

## Analysis status

Each step of the analysis shows whether it finished:

- File indexing
- Duplicate detection
- Unused code analysis
- Dependency analysis
- Obsidian notes

**Partial (N skipped)** means the step finished but left some candidates out. The rest of its results are still valid.

## Project health

Each indicator shows its real figure: index state, analysis coverage, pending reviews, failed indexing and syntax errors. There is no overall score.

**Files with syntax errors** were only partly indexed, because the parser stopped at the error. Click the indicator to see each file, the line, and the smallest symbol that contains it. Then open the file at that line or copy the list for your AI assistant.

## Review activity

A chart of the review decisions recorded per day, for the last 7, 30 or 90 days. It shows decisions only. Earlier analyses are not kept, so there is no history of how many findings existed in the past.

**Recent activity** lists the latest decisions, such as "confirmed", "marked as a false positive" or "reopened".

## Languages

Bars with the number of symbols per language.

## Notifications

The bell in the header lists notices such as:

- *N files changed after the last indexing run. Run "mct-cli reindex".*
- *N files could not be read in the last indexing run.*
- *N files have syntax errors and were only partially indexed.*
- *The duplicate analysis skipped N candidates.*
- *Reviews are read-only…*: a review file could not be read. See [Reviews](05-reviews.md#if-reviews-are-read-only).
