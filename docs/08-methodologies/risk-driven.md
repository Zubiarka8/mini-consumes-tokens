# Risk-driven development

Part of the [methodology guides](README.md). Selection: [selection guide](selection-guide.md).

## 1. Definition and objective

Risk-driven development lets the risks of a change decide how much design,
testing and process it gets, and in which order the work is done. Fairbanks'
risk-driven model has three steps: "(1) identify and prioritize risks, (2)
select and apply a set of techniques, and (3) evaluate risk reduction"
**[Fact, Fairbanks]**. Effort goes where failure would hurt most; low-risk
parts get the lightest process.

**Core concepts.**
- *Risk*: an uncertain event with an impact: "if X happens, then Y".
- *Likelihood × impact*: an optional qualitative prioritization aid (here 1-3
  each), not a measured probability or a precise ranking. Both ratings are
  ordinal, so their product is only a sort key: a 6 is not "twice" a 3, and
  different risks can tie. Record the basis and uncertainty; handle unknown
  likelihood explicitly rather than inventing a score.
- *Technique*: an action that reduces a risk (a test, a spike, a fuzz run, a
  migration rehearsal, a design change, a decision to accept).
- *Risk-first slicing*: the slice that tests the riskiest assumption is built
  first, so a bad assumption is found before other work depends on it.
- *Residual risk*: what remains after the techniques. It is listed in the PR
  with its evidence; accepting it is part of the maintainer's PR review.

**What it solves.** Uniform process that is too heavy for small changes and
too light for dangerous ones; late discovery that the riskiest assumption was
wrong.

**Expected results.** A risk register for H changes, a technique and an
evidence item per significant risk, slices ordered by risk, and residual risks
stated in writing for the reviewer.

**Not to be confused with:**
- *Security review alone*: security is one risk category. Data loss,
  compatibility, performance claims and process risks count too.
- *Risk management in project planning* (schedule, staffing): this guide is
  about technical risk of a change.
- *Defensive coding*: a technique, not the method for choosing techniques.

## 2. Applicability

**Use it** **[Rec]** for H changes: stored formats and schemas, published MCP
signatures and the `LanguageParser` trait, code over hostile input, writer
and lock behavior, migrations, security, and any PR that will claim a
measured improvement. **[Repo]** The repository already applies risk-based
rules: issue first for cross-cutting changes
([AGENTS.md](../../AGENTS.md#cross-cutting-changes)); bounded recursion after
a security advisory ([parser contract](../02-crates/parsers/overview.md),
[SEC-001](../04-security/advisories/)); fuzz smoke runs per language
crate; `[!]` items that wait for the maintainer in the
[phase 2-3 tracker](../plans/2026-11-10-phase-2-3-tracker.md); and the
[error registry](../../errors/REGISTRY.md) for observed failures.

**Full use is not justified** for S and most M changes. The selection guide's
size check *is* the lightweight form of risk-driven development: it asks
"is any H signal present?" for every task.

**Tailoring by size.**

| Size | Form |
|---|---|
| S | The size check only: no H signal → no register |
| M | Two or three risks in the spec's Risks section, each with a test |
| H | Consider a risk register, risk-first slices and appropriate review of residual risks; investigate consequential unknowns when useful |

**Benefits.** Effort proportional to danger; early failure of bad
assumptions; explicit, reviewable acceptance of what remains.

**Costs.** Thinking time; spikes that produce no shippable code.

**Limitations.** Unknown unknowns are not in the register. Scores are coarse
judgments, not measurements; do not present them as data.

**Frequent mistakes.**
- Listing risks without techniques or evidence.
- Treating "we will be careful" as a technique.
- Rating everything high, which removes the ordering.
- Building the easy slices first and the risky one last.

## 3. Process

| Step | Input | Activity | Who | Output |
|---|---|---|---|---|
| 1. Identify | Spec draft, ADRs, advisories, error registry | Walk the categories below; write each risk as "if … then …" | Contributor | Risk list |
| 2. Rate | Risk list | If useful, use qualitative likelihood and impact 1-3 with a stated basis; keep unknown likelihood unscored and prioritize by impact and uncertainty | Contributor | Prioritized register |
| 3. Select techniques | Register | For each risk with score ≥ 4 or impact 3, pick techniques from the catalog | Contributor | Technique per risk |
| 4. Slice risk-first | Techniques | Order slices so the highest unknown is tested first | Contributor | Slice plan |
| 5. Share | Register, plan | Put the register and the order in the spec, ADR or issue; ask only about a risk you cannot handle (step "Decision points") | Contributor | Reviewable plan |
| 6. Apply | Slices | Run spikes, write tests, change design | Contributor | Evidence per risk |
| 7. Evaluate | Evidence | Re-rate each risk; mark mitigated, accepted, retired or still open | Contributor | Updated register |
| 8. Accept | Residual risks | The PR lists them; the maintainer accepts them in review or asks for more | Maintainer | Accepted residual risks, or changes requested |

**Risk categories for this repository.**

| Category | Typical risks |
|---|---|
| Hostile input | Panic, stack overflow, unbounded memory or time on crafted source |
| Stored data | Lost or corrupted review decisions, stale index rows, migrations an older binary cannot read |
| Compatibility | A published MCP tool behaves differently for connected clients; a CLI output a script parses changes |
| Concurrency | Two writers on one index or store; watcher and reindex racing |
| Correctness of resolution | A relation marked confirmed without evidence; an ambiguous match reported as certain |
| Performance claims | A number in a PR that was estimated, not measured |
| Platform | Behavior that differs on Windows paths or line endings |
| Process | A merge without authorization; a test edited to hide a regression |

**Technique catalog [Repo where linked].**

| Technique | Reduces | In this repository |
|---|---|---|
| Fuzzing | Hostile input | `fuzz/` harness per language crate, `fuzz-smoke` job |
| Property-based tests | Invariants over all inputs | [guide](property-based.md) |
| Depth and size limits | Stack overflow, memory | `MAX_TRAVERSAL_DEPTH`, [limits-spec](../03-performance/limits-spec.md) |
| Migration rehearsal | Stored data | Run on a copy of a real store or index; compare before and after |
| Backup and atomic write | Data loss | Review store keeps `review-decisions.toon.prev` ([acceptance record](../01-architecture/dashboard-review-acceptance.md)) |
| Writer lock | Concurrency | `review-decisions.lock`; [ADR-021](../01-architecture/adrs/021-index-writer-and-generations.md) writer ownership |
| Version stop | Older binary on newer data | "An older binary stops on the newer migration count" ([ADR-052](../01-architecture/adrs/052-path-catalog.md)) |
| Contract tests | Compatibility | [Design by Contract](design-by-contract.md); `cli_mcp_parity.rs` |
| Investigation or spike | Consequential unknown | Gather feasible evidence; record remaining uncertainty |
| Measurement | Performance claims | [Evaluation-driven](evaluation-driven.md) |
| Issue first | Changes to `LanguageParser`, SQLite schema or a published MCP signature | `AGENTS.md` |
| Accept explicitly | Residual risk | Register entry with who accepted it and when, filled in only after it happened |

**Decision points.**
- A risk has impact 3 and no technique: stop and ask; the change may need a
  different design.
- A spike shows the likelihood is higher than assumed: re-plan before more
  work.
- A security issue: follow [SECURITY.md](../../SECURITY.md); do not discuss it
  in a public issue or PR.

**Changes.** New requirements re-open step 1 for what they touch. A risk
retired by a design change stays in the register as "retired" with the reason.

**Unexpected results.** A failure outside the register is a new risk: add it,
rate it, and if it came from an MCP tool, log it in the error registry.

**Agents.** An agent drafts the register and runs spikes and tests. It never
marks a risk "accepted" (that is the maintainer's), never presents a score as
a measurement, and stops for security findings as `SECURITY.md` says.

## 4. Artifacts

| Artifact | Required | Purpose |
|---|---|---|
| Risk register `R-n` | H; a short Risks section for M | The ordered list with techniques and evidence |
| Slice plan | H | Order of work by risk |
| Spike notes | When a spike ran | What was tried, what it showed |
| Residual-risk list | H | What remains, for the reviewer to accept or reject |

**Template: risk register** (in the spec or the ADR's Consequences).

```markdown
## Risk register
Reviewed by <who> on YYYY-MM-DD | not reviewed yet.

| ID | Risk (if … then …) | Category | L | I | Score | Technique | Evidence | Status |
|---|---|---|---|---|---|---|---|---|
| R-1 | If <event>, then <impact> | stored data | 2 | 3 | 6 | <technique> | <test, spike note, measurement> | open / mitigated / accepted (<who, date>) / retired (<why>) |

Slice order: R-<n> spike → slice 1 (<which risk it proves>) → …
```

Field purpose: *if … then* forces both cause and impact; *L* and *I* order
the list (coarse, not data); *Technique* and *Evidence* separate the plan
from the proof; *Status* records who accepted what.

## 5. Applied example

**Illustrative example.** The format version 4, its new field and the risk
ratings are *(invented)*. The review store, its version 3 format, the
`.prev` backup and the `.lock` writer lock are real
([acceptance record](../01-architecture/dashboard-review-acceptance.md),
[ADR-019](../01-architecture/adrs/019-shared-review-decisions.md)).

**Need.** Store, for each review decision, which surface made it (dashboard,
CLI, MCP) for later auditing. That means a new field in
`.mct-index/review-decisions.toon`, format version 4.

**Size.** H: a stored format of user data that cannot be regenerated.

**Register.**

| ID | Risk | Category | L | I | Score | Technique |
|---|---|---|---|---|---|---|
| R-1 | If an older binary reads a v4 store and rewrites it as v3, then the new field (and possibly decisions) is lost | stored data | ? | 3 | spike | Spike: current binary against a v4 file |
| R-2 | If the process dies during the first v4 write, then the store is corrupt | stored data | 1 | 3 | 3 | Existing `.prev` backup; test a killed write |
| R-3 | If the dashboard and the CLI write at once, then one decision is lost | concurrency | 1 | 3 | 3 | Existing lock; test two writers |
| R-4 | If v3 → v4 conversion changes an identity or fingerprint, then decisions detach from findings | correctness | 2 | 3 | 6 | Property test: read v3, write v4, read back, identities equal |
| R-5 | If the store grows noticeably, then dashboard load slows | performance | 1 | 1 | 1 | Accept; measure only if the PR claims anything |

**Risk-first slices.**
1. Spike for R-1 *(invented result)*: the current binary treats the unknown
   version as an unreadable file. Per
   [ADR-019](../01-architecture/adrs/019-shared-review-decisions.md), that is
   degraded mode: "nothing is hidden and every save is refused", so the store
   is **not** rewritten. (Whether an unknown version really counts as
   unreadable is what the spike checks; neither ADR says so.)
   L becomes 1, score 3; the residual risk is "an older binary ignores
   decisions until upgraded", which needs an upgrade note.
2. Conversion with the R-4 property test, on a copy of a real store.
3. The new field written by each surface; R-2 and R-3 tests.
4. Upgrade note in the docs ([documentation-driven](documentation-driven.md)).

**Review.** The register and the order go in the ADR draft. In the PR review
*(invented)* the maintainer asks for the upgrade note to name the command to
run.

**Evaluate and accept.** R-1 reduced to a residual risk; R-2, R-3, R-4
mitigated with test names as evidence; R-5 left without a technique and with
no performance claim in the PR. The PR lists R-1 and R-5 as residual; the
maintainer accepts them in the review, and only then does the register record
"accepted (<maintainer>, <date>)".

## 6. Pseudocode

Illustrative pseudocode of the risk loop.

```text
PROCEDURE risk_driven(change)
  register ← []
  FOR EACH category IN risk_categories
    FOR EACH r IN brainstorm(change, category) ∪ from(advisories, error_registry, ADRs)
      register.add(Risk(text = "if " + r.event + " then " + r.impact,
                        L = rate_or_unknown(r), I = rate(r)))

  sort register BY (L = unknown FIRST, score DESC, I DESC)
  FOR EACH r IN register WHERE r.L = unknown OR r.score ≥ 4 OR r.I = 3
    r.techniques ← choose FROM technique_catalog FOR r.category
    IF r.techniques = [] THEN ASK maintainer "redesign or accept?"

  slices ← order_by_risk(register)                     # unknowns first
  record register, slices IN spec OR ADR               # reviewable, not a gate

  FOR EACH slice IN slices
    evidence ← apply(slice.techniques)                 # spike, test, fuzz, rehearsal
    FOR EACH r IN slice.risks
      r.L, r.I ← re_rate(r, evidence)
      r.status ← mitigated IF evidence holds ELSE open
      IF r.L rose THEN re-plan remaining slices
    IF new risk observed THEN register.add(it); log tool errors IN errors/REGISTRY.md
    IF security finding THEN STOP; follow SECURITY.md

  residual ← { r IN register WHERE r.status = open }
  list residual IN pr_draft WITH evidence              # accepted in the PR review
  RETURN register
```

For the example: R-1 starts with unknown likelihood and goes first; the spike
lowers it; R-5 has no technique and is listed as residual; acceptances are
dated when the review makes them.

## 7. Verification and quality

**Criteria.**
- Every risk is "if … then …", rated, and has a technique or an explicit
  acceptance.
- The first slice addresses the riskiest unknown.
- Every "mitigated" has evidence (a test name, a spike note, a measurement).
- Residual risks are listed in the PR; an "accepted" status names who accepted
  it and when.

**Evidence and limits.** Tests and spikes reduce specific risks; the register
cannot cover what nobody thought of. Scores are judgments.

**Common failures.**

| Failure | Signal |
|---|---|
| Register as decoration | Techniques column empty or "be careful" |
| Easy-first slicing | The spike or rehearsal is the last task |
| Self-acceptance | Status "accepted" with no maintainer name |
| Scores presented as data | PR text quotes risk scores as measurements |

### Checklist

- [ ] Size check done; H signals listed
- [ ] Risks written as "if … then …", rated, ordered
- [ ] Technique per significant risk, from the catalog
- [ ] Risk-first slice order recorded
- [ ] Evidence recorded per mitigated risk
- [ ] Residual risks listed in the PR; any "accepted" names who and when

## 8. Relation to other methodologies

- First for H tasks; it decides which other guides apply and how heavily.
- **[SDD](sdd.md)**: the register is a section of the spec or ADR.
- **[Requirements](requirements-driven.md)**: mitigations often become
  `NFR-n` or constraints.
- **[Property-based](property-based.md)**, **[Design by Contract](design-by-contract.md)**
  and **[TDD](tdd.md)** are techniques the register selects.
- **[Evaluation-driven](evaluation-driven.md)** owns performance claims.
- **[DDD](domain-driven-design.md)**: data-loss risks usually sit on an
  aggregate (the review store); the aggregate's invariants are the mitigation.
- Conflict: risk-first order may contradict dependency order. A spike can run
  on a throwaway branch before its dependencies exist; production slices
  still follow dependencies.
