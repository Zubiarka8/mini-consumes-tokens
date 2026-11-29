# Plan: <what is added>

<!-- Needed for M work with more than three tasks and for H work. -->

Spec: [spec.md](spec.md) · Tasks: [tasks.md](tasks.md) · Risks: [risks.md](risks.md)

## Approach

<Two to five sentences: the order of work and why, starting with the riskiest
part (see risks.md).>

## Components touched

| Component | Change | Cross-cutting? (trait, schema, published MCP signature) |
|---|---|---|
| `crates/<crate>` | <what> | no / yes: issue #N |

## Order and checkpoints

| Step | Delivers | Checkpoint (must pass before the next step) |
|---|---|---|
| 1 | <slice> | `scripts/unix/check.sh -p <crate>` green |

## Parallel work

<What can be done independently, each on its own branch and worktree.>

## Verification at the end

- `scripts/unix/check.sh`
- <corpus report, new-language-check.sh, check-parser-checklists.py>
