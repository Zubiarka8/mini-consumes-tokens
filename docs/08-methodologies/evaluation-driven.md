# Evaluation-driven development

Part of the [methodology guides](README.md). Selection: [selection guide](selection-guide.md).
Added beyond the original request; the reasons are in
[additional-methodologies.md](additional-methodologies.md).

## 1. Definition and objective

Evaluation-driven development steers changes by measurements over a fixed,
versioned evaluation suite: define the metric and the cases first, record a
baseline, change the code, measure again, and accept the change only if the
numbers move as intended and nothing else regresses. It is to quality,
ranking and cost what TDD is to correctness.

**Source status.** No external primary source was verified for this guide;
the method below is this repository's own practice **[Repo]**, described in
[quality-eval.md](../../benchmarks/quality-eval.md) and the
[token benchmark](../../benchmarks/token-benchmark.md).

**Core concepts.**
- *Suite*: fixed cases (`crates/mct-eval/suite.json`), each a tool call with
  expected strings, run against the versioned `omni-app` fixture.
- *Metrics*: accuracy, MRR (reciprocal rank), success rate, tokens, latency.
- *Baseline*: the checked-in numbers (`crates/mct-eval/baseline.json`).
- *Gate*: `crates/mct-eval/tests/regression.rs` runs inside
  `cargo test --workspace` and fails on any regression; it also lists
  improvements as a prompt to refresh the baseline.
- *Measured vs. estimated*: a measurement has a command, an environment and a
  result; an estimate has none of these and must not be presented as a
  result. **[Repo]** The tracker quotes two constraints verbatim: "No
  presentes una estimación de rendimiento como resultado medido" (do not
  present a performance estimate as a measured result) and "No modificar las
  referencias de benchmarks para ocultar regresiones" (do not change benchmark
  baselines to hide regressions)
  ([tracker](../plans/2026-11-10-phase-2-3-tracker.md#rules-in-force)).

**Gates of the existing suite [Repo]** (from quality-eval.md):

| Metric | Gate |
|---|---|
| Accuracy | Any drop below the baseline, per case |
| MRR | Any drop, per case |
| Success rate | Every case must succeed |
| Tokens | More than +10% (+8 tokens slack) per case or for the catalog |
| Latency | Per-case p95 under an absolute budget (500 ms); otherwise trend only |

**What it solves.** Claims of "better ranking" or "fewer tokens" without
evidence; silent regressions in tool quality; baselines edited to hide drops.

**Expected results.** Each claim in a PR backed by a command and its output;
the baseline refreshed in the same PR for intended changes only.

**Not to be confused with:**
- *TDD* ([guide](tdd.md)): binary pass/fail on behavior. Evaluation compares
  numbers against a baseline.
- *Benchmarking for speed only*: latency is one metric here, and the least
  stable; accuracy, rank and tokens are deterministic on the fixture.
- *Property-based testing* ([guide](property-based.md)): checks rules;
  evaluation measures how good results are.

## 2. Applicability

**Use it** when a PR claims a number (ranking, tokens, latency, index time,
memory), changes output format or ranking of an MCP tool, changes tool
descriptions (catalog tokens), or adds a tool (a new case).

**Full use is not justified** for changes that do not touch tool output or
claim nothing; the gate in `cargo test --workspace` still runs.

**Tailoring by size.**

| Size | Form |
|---|---|
| S | Let the gate run; if it lists an improvement, refresh the baseline and say why |
| M | Add or adjust a case for the behavior; record before/after numbers in the PR |
| H | As M, plus measurements on more than the fixture when the claim is general (the token benchmark's pinned repositories), with environment and repetitions stated |

**Benefits.** Quality changes become reviewable numbers; regressions fail CI.

**Costs.** Cases to maintain; baseline churn on legitimate changes.

**Limitations.** The suite covers its cases on one fixture. A better number on
`omni-app` is not proof for every repository. Latency varies by machine and
build profile.

**Frequent mistakes.**
- Refreshing the baseline to make a regression pass.
- Quoting a number without the command and environment.
- Optimizing one case while others regress within tolerance, unnoticed.
- Adding a case that encodes the new behavior only after implementing it
  (no "before" measurement).

## 3. Process

| Step | Input | Activity | Who | Output |
|---|---|---|---|---|
| 1. State the claim | Requirement | Which metric, which cases, which direction, what target | Contributor | Claim |
| 2. Case | Claim | Use an existing case or add one that measures the claim | Contributor | Case in `suite.json` |
| 3. Baseline | Case | `cargo run -p mct-eval -- --verbose` before any change; save the report | Contributor | "Before" numbers |
| 4. Change | Baseline | TDD for behavior ([guide](tdd.md)) | Contributor | Code |
| 5. Measure | Change | Same command, same environment | Contributor | "After" numbers |
| 6. Compare | Before, after | Target met? Any other case moved? | Contributor | Comparison |
| 7. Refresh | Intended improvement | `cargo run -p mct-eval -- --write-baseline`, commit `baseline.json` in the same PR | Contributor | New baseline |
| 8. Report | Comparison | Before/after table, command, environment, what was not measured | Contributor | PR section |
| 9. Review | PR | Every moved case explained; no regression hidden by the refresh | Reviewer, maintainer | Accept |

**Other measurements [Repo].** `scripts/unix/token-report.sh` prints every
token measurement on one screen; `scripts/unix/pr-body.sh` puts the last
`check.sh` and token report into the PR draft; benchmark method and history
live in `benchmarks/`.

**Decision points.**
- Target not met: keep investigating or reduce the claim; never round up.
- Another case regressed: fix it, or ask the maintainer to accept a trade-off
  explicitly; the baseline refresh then records it, and the PR says so.
- The measurement is noisy (latency): report repetitions and spread; do not
  gate on it.

**Unexpected results.** A large improvement nobody expected is suspicious:
check that the case still measures what it claims (expected strings present,
`absent` strings respected) before celebrating.

**Agents.** An agent runs the suite and reports the actual output. It never
writes a number it did not measure, and says when a measurement could not be
run.

## 4. Artifacts

| Artifact | Required | Purpose |
|---|---|---|
| Claim | Whenever a number is claimed | What the change should move |
| Case | M, H | The measurement |
| Before/after report | Whenever a number is claimed | Evidence |
| Refreshed baseline | Intended changes only | Locks the gain in |
| Not-measured list | Required | Limits of the claim |

**Template: measurement section** (PR description).

```markdown
## Measurement
Claim: <metric> of <case> goes from <before> to <target or better>.
Command: cargo run -p mct-eval -- --verbose   (and any other command)
Environment: <OS>, <debug|release>, commit <sha>, <date>

| Case | Metric | Before | After | Gate |
|---|---|---|---|---|
| <case> | MRR | 0.5 | 1.0 | no drop |

Other cases moved: <none | list with reason>
Baseline: refreshed in this PR (baseline.json) because <intended change>
Not measured: <what, and why>
```

Field purpose: *Claim* fixes the target before measuring; *Command* and
*Environment* make the numbers reproducible; *Other cases moved* exposes
trade-offs; *Not measured* stops over-generalization.

## 5. Applied example

**Illustrative example.** The fix and the "after" numbers are *(invented
targets, not results)*. The case and its "before" value are real:
quality-eval.md records that the case `exact-case name among many partial
matches` has a reciprocal rank of 0.5, because for the query `Ledger`,
`search_symbols` ranks the Go `module ledger` above `struct Ledger`. "The case
is kept at its current value so a fix shows up as an improvement."

**Claim.** MRR of that case goes from 0.5 to 1.0; no other case drops; no case
grows past the token gate.

**Baseline.** `cargo run -p mct-eval -- --verbose` on a clean checkout; the
report shows the case at 0.5 (matching the document).

**Change.** Ranking prefers an exact-case name match over a
case-insensitive one at equal score. TDD inside: a unit test in the search
ranking module with `Ledger` vs `ledger` *(invented test name
`exact_case_match_ranks_first`)*.

**Measure and compare** *(invented results for illustration)*:

| Case | Metric | Before | After |
|---|---|---|---|
| exact-case name among many partial matches | MRR | 0.5 | 1.0 |
| (all other cases) | accuracy, MRR | unchanged | unchanged |
| (catalog) | tokens | unchanged | unchanged |

The gate lists the case under improvements; the contributor runs
`--write-baseline` and commits `baseline.json` in the same PR, and updates the
"Known gap" paragraph in quality-eval.md, which would otherwise describe a
gap that no longer exists.

**Not measured.** Ranking on repositories other than the fixture; latency
beyond the gate's budget.

## 6. Pseudocode

Illustrative pseudocode of the measurement loop.

```text
PROCEDURE evaluate_change(claim)
  case ← existing_case(claim) OR add_case(claim)    # add BEFORE implementing
  before ← run("cargo run -p mct-eval -- --verbose") WITH environment recorded
  IF before[case] already meets claim.target
    RAISE "case does not measure the claim"

  implement WITH tdd(claim.behavior)
  after ← run(same command, same environment)

  moved ← { c : after[c] ≠ before[c] }
  FOR EACH c IN moved
    IF c = case AND direction(after[c] - before[c]) = claim.direction
      CONTINUE
    IF regression(c)
      decision ← ASK maintainer "fix, or accept trade-off?"
      IF decision = fix THEN fix; REPEAT measurement
    ELSE IF improvement(c)
      explain(c) OR investigate "unexpected improvement"

  IF after[case] fails claim.target
    report shortfall; reduce claim                  # never round up
  IF intended changes only
    run("cargo run -p mct-eval -- --write-baseline"); commit baseline.json
  RETURN report(before, after, moved, environment, not_measured)
```

For the example: the case exists, `before` is 0.5, `moved` holds only that
case, the baseline is refreshed with the doc's known-gap paragraph.

## 7. Verification and quality

**Criteria.**
- Every number in the PR has a command and environment.
- The case existed (or was added) before the change, with a "before" value.
- Every moved case is explained; regressions fixed or explicitly accepted.
- `baseline.json` changes only with an explanation in the PR.

**Evidence and limits.** The suite's numbers are deterministic on the fixture
(except latency). They support claims about the fixture's cases, not about all
repositories.

**Common failures.**

| Failure | Signal |
|---|---|
| Hidden regression | `baseline.json` diff lowers a number without a PR explanation |
| Unmeasured claim | "Improves ranking" with no table |
| Post-hoc case | The new case's first recorded value is already the target |
| Overreach | A fixture result presented as a general result |

### Checklist

- [ ] Claim states metric, case, direction, target
- [ ] "Before" measured on unchanged code
- [ ] Same command and environment for "after"
- [ ] Every moved case explained
- [ ] Baseline refreshed in the same PR, intended changes only
- [ ] Not-measured list in the PR

## 8. Relation to other methodologies

- **[TDD](tdd.md)** drives the behavior change; evaluation judges its effect.
- **[ATDD](atdd.md)**: a numeric acceptance criterion ("MRR 1.0 on case X")
  is verified here.
- **[Risk-driven](risk-driven.md)**: the "performance claims" risk category
  is mitigated by this guide.
- **[Documentation-driven](documentation-driven.md)**: benchmark documents
  are docs; update them with the numbers (the known-gap paragraph above).
- Conflict: a change that improves one case and slightly degrades another
  within tolerance passes the gate. The gate is a floor; the PR still lists it.
