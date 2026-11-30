# Risks: <what is added>

<!-- Optional. Worth a file for H work; a few risks can be a "## Risks"
     section of spec.md instead. Format of the risk-driven guide
     (docs/08-methodologies/risk-driven.md). L and I are 1-3, coarse ordering
     aids, not data. -->

Spec: [spec.md](spec.md)

Reviewed by <who> on YYYY-MM-DD | not reviewed yet.

| ID | Risk (if … then …) | Category | L | I | Score | Technique | Evidence | Status |
|---|---|---|---|---|---|---|---|---|
| R-1 | If <event>, then <impact> | hostile input / stored data / published contract / performance / false relation | 2 | 3 | 6 | <fuzz, test, spike, measurement> | <test, spike note, measurement> | open / mitigated / accepted (<who, date>) / retired (<why>) |

Slice order: R-<n> spike → slice 1 (<which risk it proves>) → …

## Risks that recur in this repository

Check each one; delete the rows that do not apply.

- Hostile input reaches a panic (LS-04).
- A grammar rejects valid code and the file drops out of the index (LS-12).
- A relation is claimed on a name alone and lands on the wrong symbol (LS-10).
- A missed use creates false dead-code candidates (DC-03).
- A schema migration reparses more files than the change needs, or its cost is not measured (LSO-08; ADR-027 reparsed every file, ADR-043 only JS/TS files and measured the cost).
- A snapshot changes for a reason nobody explained (LIB-11).

## Residual risks

<What remains after the change, for the reviewer to accept or reject.>
