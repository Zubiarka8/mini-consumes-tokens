---
title: Find and review unused (dead) code
description: Use the mini-consumes-tokens dashboard to find code with no references, read why it was flagged, check the limits of the analysis and record whether it is really unused.
---

# Unused code

**Unused code** lists symbols that have **no indexed references** anywhere in the project: no call, import or reference by name. These are candidates for dead code.

> Zero indexed references does not prove the code is dead. Check dynamic uses before acting. mini-consumes-tokens never deletes code.

## How candidates are found

A symbol is a candidate when no indexed call, import or reference uses its name. Main functions and test code are left out.

References are matched **by name**. Symbols with the same name share one count, so an unused symbol whose name is used elsewhere is not listed. The list can miss dead code, and it can also list code that is used in ways the index cannot see (see the limits below).

## The list

| Column | Meaning |
| --- | --- |
| No. | The candidate's number, such as *Dead code #7* |
| Symbol | The function, class or other symbol |
| File and Folder | Where it is defined |
| Confidence | High, Medium or Low (see below) |
| State | Your review decision |

Filter by state, folder, language, symbol kind and confidence, and use the saved filter **Unreviewed unused code**. Filters live in the URL.

### Confidence

Confidence is an estimate, not proof. It comes from:

- **the path:** code under tests, benchmarks or examples is more likely to be used in ways the index does not see;
- **the visibility:** a public symbol may be used outside the repository, while a private one with no references is a stronger candidate;
- **the name.**

Severity, modification date and test-only use are not computed.

## Open a candidate

The detail shows:

- **Definition:** the code, with the lines that have no known references marked. The view is limited to 400 lines; open the source file to see the rest.
- **Why it was detected:** "There are no indexed calls, imports or references to *name* in the project."
- **Possible framework entry point (not proven):** shown when the symbol looks like something a framework calls by convention.
- **Known references:** *References (0)*, with the file's dependencies: *Imports N files · imported by M*.
- **Surrounding context:** the lines around it.
- **Limits of the analysis:** the list below.
- **Review panel:** see [Reviews](05-reviews.md).

## Limits: when "unused" is wrong

Check these before you delete anything:

- References are compared by name, not by semantic resolution.
- Dynamic dispatch and reflection are not detected.
- Macros and generated code are not expanded.
- Uses from FFI or from other languages are not seen.
- A public API may be used from outside the repository.
- Uses in tests are not told apart from other uses.
- Generated code may not be indexed.
- Uses through runtime configuration or plugin entry points are not seen.

## Decide

| Button | Use it when |
| --- | --- |
| Confirm unused code | You checked and nothing uses it |
| It is used | It is a false positive: something uses it in a way the index cannot see |
| Send to review | Someone else should check it |
| Dismiss… | You do not want to act on it. A reason is required. |
| Mark resolved | You removed or changed the code |

Deleting stays your job, in your editor. The dashboard only records the decision. **Copy unused code for AI** copies the candidate with its context, so your assistant can check uses and propose a safe removal.

## From the command line

```sh
mct-cli --root . dead-code                        # CSV in .mct-index/dead-code-report.csv
mct-cli --root . dead-code --reviewed hide        # leave out false positives and dismissed candidates
mct-cli --root . dead-code --path src/ --language rust
```

Next: [Reviews](05-reviews.md).
