---
title: Review states, notes and history
description: Record decisions on duplicate and unused code in the mini-consumes-tokens dashboard. Learn each review state, how changed code is re-checked and how the CLI reads the same decisions.
---

# Reviews

Every duplicate group and unused-code candidate can carry a **review decision**. Decisions are what turn a list of findings into a cleanup you can track.

The **Reviews** page lists every finding of both kinds, with tabs per state, so you can see what is pending, what was confirmed and what was dismissed.

## States

| State | Meaning |
| --- | --- |
| Unreviewed | Nobody has decided yet |
| In review | Sent to review; someone should check it |
| Confirmed | It is a real problem: the code is repeated, or it is not used |
| False positive | Not a real problem: not a duplicate, or it is used |
| Resolved | You fixed it |
| Dismissed | You chose not to act on it. A reason is required. |
| Review again | The code changed since the decision, so it needs a new look |
| Resolved, but still detected | Marked resolved, but the analysis still finds it |

## Make a decision

1. Open a finding.
2. In the review panel, choose a decision, or use **Change the decision** if it already has one.
3. Add a note with the reason. It is optional, except for **Dismiss**.
4. Click **Save review**.

Every change is kept in **History**, with its date and note. To undo, choose **Back to "Not reviewed" (reopen)**.

A finding marked **False positive** or **Dismissed** stops appearing in the default lists. While it is still detected, you find it under **Reviews**, where you can reopen it.

## Decisions follow the code

A decision is tied to the finding's identity and to a fingerprint of its exact code:

- If you rename nothing and change nothing, the decision stays.
- If the code changes, the finding shows as **Review again** and comes back into view. A changed finding is never hidden by an old decision.
- The detail then shows *Earlier decision, about another version of the code*, so you keep the context.

## Where decisions are stored

In `.mct-index/review-decisions.toon`, inside your project. There are no users and no assigned reviewers; the file is local. The dashboard also reads decisions saved by older versions (`duplicate-reviews.toon`, `reviews.toon`) but never rewrites them.

If two windows save the same finding at the same time, the second one gets *The finding or its review changed in the meantime. Nothing was saved* and sees the current state.

## The command line uses the same decisions

```sh
mct-cli --root . duplicates --reviewed hide   # hide false positives and dismissed groups
mct-cli --root . dead-code --reviewed only    # list only the decided candidates
```

`--reviewed show|hide|only` adds a `review_state` column. A decision about code that has changed shows as `needs-reevaluation` and is never hidden. Without the flag, the CLI does not read review files and its report does not change.

## If reviews are read-only

If a review file cannot be read, the dashboard starts **read-only**: it hides nothing, saves nothing and names the file in the header. To recover:

1. Stop the dashboard.
2. Fix the file, move it aside, or restore `.mct-index/review-decisions.toon.prev`.
3. Start `mct-cli --root . web` again.

Next: [Files, code and search](06-files-code-search.md).
