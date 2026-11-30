# Plan: <what is added>

<!-- Optional. Worth a file when the order of work is not obvious, usually
     for H work (specs/README.md#sizes). A short plan can be a "## Plan"
     section of spec.md instead. Tasks and risks are listed on the Files line
     of spec.md when they exist. -->

Spec: [spec.md](spec.md)

## Approach

<Two to five sentences: the order of work and why, starting with the riskiest
part.>

## Components touched

| Component | Change | Cross-cutting? (trait, schema, published MCP signature) |
|---|---|---|
| `crates/<crate>` | <what> | no / yes: issue #N |

## Order and checkpoints

| Step | Delivers | Checkpoint before the next step |
|---|---|---|
| 1 | <slice> | `scripts/unix/check.sh -p <crate>` green |

## Parallel work

<What can be done independently, each on its own branch and worktree.>

## Verification at the end

- `scripts/unix/check.sh`
- <corpus report, new-language-check.sh, check-parser-checklists.py>
