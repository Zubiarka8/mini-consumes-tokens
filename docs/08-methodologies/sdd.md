# Spec-Driven Development (SDD)

Part of the [methodology guides](README.md). Selection: [selection guide](selection-guide.md).

## 1. Definition and objective

In spec-driven development a written specification of the change comes
before the code and stays the shared source of truth for the people and the
agents who implement it. Böckeler describes it as "writing a 'spec' before
writing code with AI" and distinguishes three levels **[Fact, Bockeler-SDD]**:

| Level | What happens to the spec | Fit for this repository |
|---|---|---|
| Spec-first | Written first, used for the task, may be left behind afterwards | Yes, for M tasks |
| Spec-anchored | Kept after the task and updated as the feature evolves | Yes, for H tasks and published contracts (the MCP protocol spec already works this way) |
| Spec-as-source | The spec is the main source; humans edit only the spec and code is generated | No: the Rust code, tests and ADRs are the source here |

GitHub's spec-kit uses a "constitution" once per project and then specify,
plan, tasks and implement for each feature **[Fact, SpecKit]**. In this
repository the constitution already exists: it is [AGENTS.md](../../AGENTS.md).
Do not write a second one.

**What it solves.** Ambiguous requests, agents filling gaps with guesses,
and decisions discovered only in review. The spec makes the assumptions,
boundaries and success criteria reviewable before code exists.

**Expected results.** A reviewable spec with testable success criteria; a
plan and tasks derived from it; code and tests that trace back to it.

**Core concepts.**
- *Phases*: specify → plan → tasks → implement. Spec-kit reviews each phase
  before the next; here a review before code is optional unless a question
  blocks the work, and the PR review is the default
  ([overview](README.md#development-methodologies)).
- *Assumptions made explicit*: listed at the top, confirmed or corrected.
- *Boundaries*: always / ask first / never.
- *Living document*: changed before the code when the decision changes.

**Not to be confused with:**
- *Requirements-driven development* ([guide](requirements-driven.md)): it
  produces the requirements (what is needed and why). SDD takes those
  requirements and adds the design boundary, plan and success criteria for one
  change. A spec cites requirements; it does not restate them.
- *Documentation-driven development* ([guide](documentation-driven.md)): it
  writes the user-facing doc first. A spec is for the people building the
  change, and may never be published to users.
- *An ADR*: an ADR records one decision and its alternatives. A spec covers a
  whole change and may produce several ADRs.

## 2. Applicability

**Use it** when a change touches several files or crates, when "done" is
unclear, when an agent will implement it, or when the change is H.
**[Repo]** The repository already does this in `docs/design/` (requirement IDs
`FR-n` and status notes when the implementation diverged, for example the
[reviewed dead-code design](../design/2026-10-22-mcp-reviewed-dead-code-design.md)).
That design also proposed an approval gate, and its status note says the gate
is kept "as historical context, not evidence that every proposed gate
passed"; it is not a repository-wide rule.

**Full use is not justified** for S tasks: a one-line acceptance statement in
the PR is the spec. A bug fix whose expected behavior is already specified
needs no new spec.

**Tailoring by size.**

| Size | Form |
|---|---|
| S | One sentence "After this change …" in the PR |
| M | Spec-first: a design doc with objective, boundaries, `AC-n`; plan only if more than three tasks |
| H | Spec-anchored: design doc plus ADR when a decision is expensive to reverse; capability map when the request bundles independent capabilities; issue first only for the three cross-cutting changes |

**Benefits.** Misunderstandings found when they cost minutes; agents get a
stable target; reviewers compare the diff with a written intent.

**Costs.** Writing and reviewing the spec; keeping it current.

**Limitations.** A spec cannot prove the code meets it; only tests and checks
can. Specs drift: several design docs here carry status notes that say the
implementation differs.

**Frequent mistakes.**
- Specifying internal structure (function names, module layout) instead of
  behavior and boundaries.
- Approving a spec with untestable criteria ("fast", "clean").
- A second spec format next to `docs/design/` (`SPEC.md`, `tasks/`). The one
  exception is `specs/` for language, library and analysis capabilities
  ([ADR-053](../01-architecture/adrs/053-capability-specs.md)).
- Editing code first and the spec "later".

## 3. Process

| Phase | Input | Activity | Who | Output | Gate |
|---|---|---|---|---|---|
| 0. Scope check | Request, issue | If the request bundles independently testable capabilities, consider a capability map | Contributor | Map where useful | Review if needed |
| 1. Specify | Requirements ([guide](requirements-driven.md)), issue, code | List assumptions; write objective, boundaries, success criteria `AC-n`, open questions | Contributor | Design doc in `docs/design/` | Resolve genuinely blocking questions |
| 2. Plan | Spec | Components, order, risks, checkpoints | Contributor | Plan in `docs/plans/` (or a section of the spec for M) | None required |
| 3. Tasks | Plan | Small tasks (a guide: about five files), each with acceptance and verification | Contributor | Task list in the plan | None required |
| 4. Implement | Tasks | TDD per task ([guide](tdd.md)); update spec status when reality differs | Contributor | Code, tests, updated spec | PR review |
| 5. Close | Merged PR | Status line at the top of the spec: implemented, partly, superseded by ADR-NNN | Contributor | Final spec status | |

**Explore before you specify.** Use the project's MCP tools
(`get_project_overview`, `find_symbol`, `impact_analysis`) to learn what
exists. **[Repo]** `AGENTS.md` forbids grepping `crates/` for exploration.

**Decision points.**
- A boundary in "ask first" is reached (schema, published MCP signature,
  `LanguageParser`): stop and open an issue **[Repo]** ([AGENTS.md](../../AGENTS.md#cross-cutting-changes)).
- An open question blocks a requirement: ask it, mark the dependent `AC-n` as
  pending, and continue with the rest.
- The spec grows past one capability: split it with a capability map.

**Changes of requirements.** Update the spec, then its `AC-n`, then the
tasks, then the code. Keep withdrawn IDs with a "withdrawn" note so links stay
valid.

**Exceptions and surprises.** If implementation shows the spec is wrong, stop
that task, write the finding into the spec's open questions, and ask. Do not
let the code silently become the new spec.

**Agents.** An agent may write the whole spec. It lists its assumptions at
the top, does not mark the spec approved itself, and implements only after
any genuinely blocking decision has been resolved; maintainer approval is not
required solely by the size label.

## 4. Artifacts

| Artifact | Required | Purpose |
|---|---|---|
| Design doc `docs/design/YYYY-MM-DD-<topic>-design.md` | M, H | The spec |
| Capability map | H with several capabilities | Module ids and build order before any module spec |
| Plan `docs/plans/YYYY-MM-DD-<topic>.md` | When more than three tasks | Order, checkpoints, task list |
| ADR | When a decision is expensive to reverse | The decision and its alternatives |
| Status line | Always, once implemented | Says whether the spec still matches the code |

**Template: spec** (fields marked * are required).

```markdown
# Design: <change>

Date: YYYY-MM-DD
Status:* Draft | Reviewed by <who> on <date> | Implemented in #PR | Superseded by ADR-NNN
Inputs:* #N, requirements (link), related ADRs

## Assumptions*
1. <assumption> (confirm or correct)

## Objective*
<what changes for whom, and why, in three sentences>

## Requirements*
Link to the requirement list (FR-n / NFR-n). Do not copy it here if it lives elsewhere.

## Boundaries*
- Always: <rules this change must follow>
- Ask first: <decisions that need the maintainer>
- Never: <what is out of scope or forbidden>

## Design
<behavior at the boundary (CLI, MCP, files); contracts; data; only as much
internal structure as reviewers need>

## Success criteria*
- AC-1 <testable statement> (verify: <test or command>)

## Risks
R-n entries, or a link to the risk register (risk-driven guide)

## Commands*
Build, focused test and gate commands for this change

## Open questions*
- <question> (blocks AC-n)

## Traceability
The block from the selection guide.
```

Field purpose: *Assumptions* exposes guesses; *Boundaries* tells an agent
where to stop; *Success criteria* is shared with [ATDD](atdd.md) (one list,
not two); *Commands* removes the need to look them up; *Status* prevents a
stale spec from being read as current. *Design* and *Risks* are optional for M
tasks with no published contract.

## 5. Applied example

**Illustrative example.** The tool `list_entry_points`, its parameters and
the issue number are *(invented)*. Possible entry points
([ADR-027](../01-architecture/adrs/027-possible-entry-points.md)),
`tools.ttc` and `scripts/unix/new-tool-check.sh` are real.

**Need.** Agents see possible-entry-point notes only inside `find_dead_code`
results. Issue #N asks for a read-only tool that lists them for a path.

**Scope check.** One capability (listing). No capability map.

**Assumptions** (written at the top of the spec):
1. The data already exists in the index (the possible-entry-point evidence
   ADR-027 describes); no schema change. *Confirmed with `find_symbol` on the
   evidence type before writing the plan.*
2. A new tool is additive: it does not change any published signature.
3. Output follows the existing `format: toon` convention.

**Boundaries.**
- Always: TTC block with `PRE`/`POST`/`EFFECTS read`; `new-tool-check.sh`
  clean; the protocol spec updated.
- Ask first: any new column or migration; any change to `find_dead_code`.
- Never: JSON output from a project script; reading files outside the index.

**Success criteria.**
- AC-1 For a path with two possible entry points, the tool lists both with
  file, line and reason. (verify: `crates/mct-mcp-server/tests/list_entry_points.rs`)
- AC-2 For a path with none, it returns a non-empty "no possible entry points"
  message. (verify: same file; the server rejects empty success)
- AC-3 `batch` accepts the tool, because `EFFECTS` is `read`. (verify: test)
- AC-4 The catalog tests cover the new block. (verify: `ttc` and `catalog` tests)

**Open question.** "Should framework entry points (Next.js, Astro) be
included?" changes what the tool returns, so the contributor asks it in the
issue and works on the TTC block meanwhile. The answer *(invented)*: "yes,
same evidence". No other review happens before the PR: the tool is additive
and touches no published signature.

**Plan and tasks.** Four tasks: TTC block and fallback description
(documentation-driven); query in `mct-index` with unit tests; tool handler
with black-box tests for AC-1..3; protocol spec and `new-tool-check.sh`.

**Verification.** Each AC maps to a passing test; `new-tool-check.sh
list_entry_points` reports nothing missing; `check.sh` green. Spec status
becomes "Implemented in #PR".

## 6. Pseudocode

Illustrative pseudocode of the gated workflow.

```text
PROCEDURE spec_driven(request)
  IF size(request) = S
    RETURN one_line_acceptance(request)              # the PR holds the spec

  capabilities ← independent_capabilities(request)
  IF count(capabilities) > 1
    map ← capability_map(capabilities)               # ids, dependencies, order
    record map IN spec OR issue                     # reviewable, not a gate
    FOR EACH c IN map.build_order
      spec_driven(c)                                 # one spec per capability
    RETURN

  facts ← explore WITH mct MCP tools                 # never grep crates/
  spec ← draft(assumptions, objective, requirements_link,
               boundaries, success_criteria, open_questions, commands)
  FOR EACH criterion IN spec.success_criteria
    IF not testable(criterion) THEN rewrite criterion AS observable condition

  FOR EACH q IN spec.open_questions WHERE q blocks what is built
    answer ← ASK maintainer q                        # keep working on the rest
    apply answer; record (q, answer, date)
  spec.status ← "Reviewed by <who> on <date>" IF a review happened ELSE "Draft"

  plan ← plan_from(spec)                             # order, risks, checkpoints
  FOR EACH task IN plan.tasks
    IF task touches "ask first" boundary
      STOP task; open issue; CONTINUE with independent tasks
    implement WITH tdd(task.test_list)
    IF finding contradicts spec
      add finding TO spec.open_questions; ASK; update spec BEFORE code

  spec.status ← "Implemented in #PR" OR "Partly: <what>"
  RETURN spec, plan
```

For the example: one capability, assumptions confirmed by `find_symbol`,
four tasks, no task touches "ask first", status set at merge.

## 7. Verification and quality

**Criteria.**
- The spec has every required field, and every success criterion names how it
  is verified.
- The status line says who reviewed the spec and when, or "Draft"; no
  approval is recorded that did not happen.
- Each `AC-n` maps to a test or a recorded manual check in the PR.
- The status line matches reality after merge.

**Evidence and its limits.** A reviewed spec shows agreement, not
correctness. The tests show the criteria hold; they do not show the criteria
were the right ones (that is what the review of the spec or the PR judges).

**Common failures.**

| Failure | Signal |
|---|---|
| Spec written after the code | Spec date later than the first commit; no assumptions section |
| Untestable criteria | Words like "fast", "robust", "clean" with no number or check |
| Drift | Code behavior contradicts the spec and no status note says so |
| Duplicate spec systems | A `SPEC.md` or `tasks/` file next to `docs/design/` |

### Checklist

- [ ] Assumptions listed and confirmed
- [ ] Boundaries name the repository's "ask first" items that apply
- [ ] Each `AC-n` is observable and has a verification method
- [ ] Blocking open questions answered; reviewer and date recorded, or "Draft"
- [ ] Plan tasks are small (about five files each, as a guide)
- [ ] Status line updated after merge

## 8. Relation to other methodologies

- **[Requirements](requirements-driven.md)** come first and are linked, not
  copied.
- **[ATDD](atdd.md)** and **[BDD](bdd.md)** refine the success criteria; the
  `AC-n` list is one list shared by the three.
- **[Risk-driven](risk-driven.md)** runs before the spec for H tasks; the risk
  register is a section of the spec or ADR.
- **[Documentation-driven](documentation-driven.md)**: the doc draft can live
  in the spec's Design section until the design settles.
- **[DDD](domain-driven-design.md)**: the spec uses glossary terms; a new term
  is added to the glossary in the same PR.
- **[TDD](tdd.md)** implements each task. Conflict: a spec that fixes internal
  design blocks TDD's refactor step. Keep the spec at the behavior level.
