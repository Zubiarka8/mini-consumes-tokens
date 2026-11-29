# Acceptance Test-Driven Development (ATDD)

Part of the [methodology guides](README.md). Selection: [selection guide](selection-guide.md).

## 1. Definition and objective

In ATDD the people involved agree the acceptance criteria of a change and
write them as acceptance tests *before* the functionality is implemented. The
Agile Alliance describes it as "collaborating to write acceptance tests in
advance of implementing the corresponding functionality" **[Fact, AA-ATDD]**.

**Core concepts.**
- *Acceptance criterion* (`AC-n`): a condition the change must satisfy to be
  accepted, observable from outside the code.
- *Acceptance test*: an automated (or, when automation is not possible, a
  recorded manual) check of one criterion at the system boundary.
- *Agreement before work*: the criteria are written before implementation and
  agreed with whoever owns the need (the issue author, the maintainer, or the
  user who gave an agent the task) when that person is available. In this
  repository that agreement is a recommendation, not a gate: if nobody has
  reviewed the list, record it as "not reviewed yet", continue, and let the PR
  review accept or correct it ([overview](README.md#development-methodologies)).
  A change is done when its acceptance tests pass, not when the code "looks
  complete".
- *Outer loop*: the acceptance test stays red while TDD cycles run inside it.

**The boundaries in this repository.** Acceptance is observed where users
and agents meet the system: `mct-cli` subcommands (output and exit status),
MCP tools (responses over stdio), the dashboard (HTTP and the page), files the
tools write (`.mct-index/`, the Obsidian vault), and the `mct-eval` quality
numbers.

**What it solves.** Work that is "done" but not what was wanted; scope that
grows during implementation; acceptance decided at review time.

**Expected results.** An agreed `AC-n` list, one black-box test or recorded
manual check per criterion, and a PR that shows every criterion met.

**Not to be confused with:**
- *TDD* ([guide](tdd.md)): unit-level, one behavior at a time, driven by the
  contributor. ATDD is boundary-level and its criteria are written to be
  shared and agreed.
- *BDD* ([guide](bdd.md)): BDD phrases behavior as scenarios in shared
  language. ATDD may use scenarios, a list or a table; its point is the prior
  agreement and the test at the boundary.
- *Acceptance testing after the fact*: running a check at the end that nobody
  agreed in advance is verification, not ATDD.

## 2. Applicability

**Use it** **[Rec]** for new features and M or H changes with behavior seen at
a boundary, and whenever the maintainer's idea of "done" may differ from the
contributor's. **[Repo]**
`AGENTS.md` already asks contributors to "Record acceptance criteria, verify
the behavior you changed when allowed, and report any check you could not
run". The [dashboard acceptance record](../01-architecture/dashboard-review-acceptance.md)
is an existing example of recorded acceptance with explicit limits.

**Full use is not justified** for S changes (one acceptance line in the PR is
enough) and for refactors, whose acceptance is "no behavior change" and is
covered by the existing suite.

**Tailoring by size.**

| Size | Form |
|---|---|
| S | One `AC-1` line in the PR; checked by the TDD test |
| M | `AC-n` list in the spec, written before code; one black-box test per criterion |
| H | As M, plus criteria for degraded and upgrade paths and an acceptance record for manual checks with their limits |

**Benefits.** Shared definition of done; scope fixed early; tests at the
boundary survive internal refactors.

**Costs.** Black-box tests are slower and need fixtures (a temporary project,
an index). Agreement, when sought, takes a round trip with the person who
owns the need.

**Limitations.** Acceptance tests cover the agreed criteria only. Some
criteria cannot be automated here (visual checks of the dashboard, behavior
of a specific MCP client); those need a recorded manual check and a stated
limit.

**Frequent mistakes.**
- Criteria written after the code, describing what was built.
- Criteria that name internals ("`scan_dead_code` returns …") instead of
  boundary behavior.
- One criterion bundling several conditions.
- Claiming a manual check that was not run. **[Repo]** The tracker's rules
  forbid inventing results ([tracker](../plans/2026-11-10-phase-2-3-tracker.md)).

## 3. Process

| Step | Input | Activity | Who | Output |
|---|---|---|---|---|
| 1. Draft criteria | Requirements, spec | Write `AC-n`: observable, one condition each, with the verification method | Contributor | Draft `AC-n` list |
| 2. Discuss | Draft | Walk through each criterion; collect questions; add degraded paths | Contributor, with the need's owner when available | Questions, answers |
| 3. Record | Revised list | Record who reviewed the list and when, or "not reviewed yet"; ask only questions that block what is built | Contributor | `AC-n` list with its review status |
| 4. Write acceptance tests | Agreed list | One black-box test per automatable criterion; see it fail | Contributor | Red acceptance tests |
| 5. Plan manual checks | Non-automatable criteria | Steps, environment, expected observation | Contributor | Acceptance record draft |
| 6. Implement | Red tests | TDD inside ([guide](tdd.md)) until the acceptance tests pass | Contributor | Green acceptance tests |
| 7. Run manual checks | Record draft | Run, record observations and limits | Contributor | Acceptance record |
| 8. Accept | Results | The PR review compares the results with the list | Reviewer, maintainer | Accepted or changes requested |

**Black-box test locations [Repo].** `crates/mct-cli/tests/` (CLI, including
`cli_mcp_parity.rs` for CLI and MCP agreement), `crates/mct-mcp-server/tests/`
(tools over the server), `crates/mct-eval/tests/regression.rs` (quality gate),
the dashboard's web tests ([web-ui README](../../crates/mct-cli/web-ui/README.md)).

**Decision points.**
- A criterion cannot be made observable: it is a design wish, not a
  criterion; move it to the spec's design section or drop it.
- A question changes scope: update the requirement, then the criterion.
- An acceptance test passes before implementation: the criterion is already
  met or the test does not observe it; inspect.

**Changes of requirements.** Update the affected `AC-n` with a dated note
(and tell whoever agreed it, if anyone did), then change the test. Do not
change a criterion silently in the PR.

**Unexpected results.** A manual check that shows something outside the
criteria (a slow page, a confusing message) goes into the acceptance record as
an observation and, if it matters, a new issue. It does not silently extend
the scope.

**Agents.** An agent drafts the criteria and the tests and runs the checks it
can run. It never marks criteria agreed or accepted on the maintainer's
behalf, and its report lists every check it could not run.

## 4. Artifacts

| Artifact | Required | Purpose |
|---|---|---|
| `AC-n` list | M, H; one line for S | The definition of done; shared with SDD success criteria |
| Acceptance tests | Required for automatable criteria | Executable proof at the boundary |
| Acceptance record | When manual checks exist | What was run, on what, what it showed, its limits |
| Results in the PR | Required | `AC-n` → test or record entry |

**Template: acceptance criteria** (in the spec; the same list SDD calls
success criteria).

```markdown
## Acceptance criteria
Reviewed by <who> on YYYY-MM-DD | not reviewed yet.

| ID | Criterion (observable at the boundary) | Verify | Status |
|---|---|---|---|
| AC-1 | When <action>, <surface> shows/returns <outcome> | test: crates/<crate>/tests/<file>.rs::<name> | pending / pass / fail |
| AC-2 | ... | manual: acceptance record §n | |

Questions and answers:
- Q: <question> — A: <answer, who, date>
```

**Template: acceptance record** (for manual checks; modelled on the
[dashboard acceptance record](../01-architecture/dashboard-review-acceptance.md)).

```markdown
# <change>: acceptance record
Status: accepted | rejected | accepted within the limits below (date)
Build under test: <commit>, <OS>, <command used to build>

| AC | Steps | Expected | Observed | Result |
|---|---|---|---|---|

## Not covered
<what was not checked and why>
```

Field purpose: *Verify* fixes the method in advance (no choosing a lenient
check later); *Status* makes progress visible; *Questions and answers*
records why a criterion reads the way it does; *Build under test* and
*Not covered* stop a record from being read as broader than it is.

## 5. Applied example

**Illustrative example.** The option `--fail-on-unexpected` for
`mct-cli status`, its behavior, the maintainer's answer and the test names
are *(invented)*.
`mct-cli status`, `crates/mct-cli/tests/`, the malformed corpus fixtures and
registry entry ERR-003 are real ([CONTRIBUTING](../../CONTRIBUTING.md#malformed-fixtures-and-the-working-index)).

**Need.** A CI script wants `mct-cli status` to exit non-zero when indexing
produced unexpected parse failures, so a broken parser is caught early.

**Draft criteria.**
- AC-1 With `--fail-on-unexpected`, `status` exits 1 when at least one file
  failed to parse.
- AC-2 Without the flag, the exit status is unchanged.

**Discussion.** The first question exposed a flaw in AC-1: indexing this
repository reports each `malformed/` corpus file as a parse failure, which is
expected (ERR-003). AC-1 as drafted would fail every run on this repository.

- Q: Which failures are "unexpected"? — A (maintainer): the tool cannot know;
  files a user excludes with `.mctignore` are not indexed, so any failure the
  index reports counts. The flag's doc must say how to exclude expected
  rejections.

**Agreed criteria.**

| ID | Criterion | Verify |
|---|---|---|
| AC-1 | With `--fail-on-unexpected`, `status` exits 1 and names each failing file when the index reports a parse failure | test: `crates/mct-cli/tests/status_exit.rs::flag_fails_on_parse_failure` |
| AC-2 | With the flag and no parse failure, `status` exits 0 | test: `…::flag_passes_on_clean_index` |
| AC-3 | Without the flag, the exit status and output are byte-identical to today's | test: `…::default_output_unchanged` |
| AC-4 | The help text and `docs/USAGE.md` explain how to exclude expected rejections with `.mctignore` | manual: read both; reviewer confirms |

**Acceptance tests.** Each test builds a temporary project (one valid file,
plus one malformed file for AC-1), runs the built `mct-cli` binary, and
asserts the exit status and output. Before the flag exists, AC-1 and AC-2
fail with "unknown argument"; AC-3 passes already and is kept as the guard it
is meant to be, and the PR says so.

**Implementation.** TDD inside: flag parsing, the failure count from the
status report, the exit path.

**Verification.** AC-1..3 green; AC-4 recorded by the reviewer; the PR lists
`AC-1 → …::flag_fails_on_parse_failure` and so on, plus "not checked:
Windows exit status, CI covers it".

## 6. Pseudocode

Illustrative pseudocode of the acceptance loop.

```text
PROCEDURE atdd(requirements)
  draft ← []
  FOR EACH r IN requirements
    FOR EACH condition IN observable_conditions(r)  # at CLI, MCP, dashboard, files
      draft.add(AC(condition, verify = choose_method(condition)))
    IF r has no observable condition
      move r TO design notes                        # not a criterion

  FOR EACH q IN questions(draft) WHERE q blocks what is built
    answer ← ASK owner_of_need q                    # keep working on the rest
    revise affected criteria; record (q, answer, date)
  agreed ← draft WITH review_status                 # "<who>, <date>" OR "not reviewed yet"

  FOR EACH ac IN agreed WHERE ac.verify is automated
    t ← black_box_test(ac)                          # real binary or server, temp project
    result ← run(t)
    IF result passes
      IF ac guards existing behavior THEN mark "guard", note in PR
      ELSE RAISE "test does not observe the criterion"

  WHILE any automated ac test fails
    pick failing ac; tdd(test_list_for(ac))

  FOR EACH ac IN agreed WHERE ac.verify is manual
    observation ← run manual steps ON recorded build
    record(ac, steps, expected, observation, limits)

  IF requirement changes during work
    update affected ac WITH dated note; update tests; CONTINUE

  RETURN results_table(agreed)                      # judged in the PR review
```

For the example: the first review loop changed AC-1 after the ERR-003
question, AC-3 was marked a guard, AC-4 is the manual entry.

## 7. Verification and quality

**Criteria.**
- The `AC-n` list was written before the implementation and states its review
  status truthfully.
- Each criterion is observable at a boundary and has one verification method.
- Each automated criterion has a black-box test seen red (or marked as a guard).
- Each manual criterion has a record entry with build, observation and limits.

**Evidence and limits.** Green acceptance tests show the agreed criteria hold
on the CI platforms. A manual record shows what one person saw on one build;
its "Not covered" section is part of the evidence.

**Common failures.**

| Failure | Signal |
|---|---|
| Criteria written after the fact | The list first appears after the code it describes |
| White-box "acceptance" | Tests call internal functions instead of the binary, server or HTTP endpoint |
| Lenient verification | The verify method changed during the PR to something easier |
| Unrun manual checks reported as done | No observation text, or text copied from the expected column |

### Checklist

- [ ] `AC-n` observable, one condition each, verification method fixed
- [ ] Written before implementation; review status recorded (who and date, or "not reviewed yet")
- [ ] Degraded and upgrade paths covered (H)
- [ ] Black-box tests red first, or marked as guards
- [ ] Manual checks recorded with limits
- [ ] PR maps every `AC-n` to its evidence and lists what was not checked

## 8. Relation to other methodologies

- **[Requirements](requirements-driven.md)** feed the criteria; each `AC-n`
  cites the `FR-n` it accepts.
- **[SDD](sdd.md)**: the `AC-n` list is the spec's success criteria. One list.
- **[BDD](bdd.md)**: scenarios refine criteria that need examples.
- **[TDD](tdd.md)**: inner loop. Order: acceptance test red → TDD → acceptance green.
- **[Evaluation-driven](evaluation-driven.md)**: a criterion such as "no
  `mct-eval` regression" is verified by the existing gate; a criterion that
  claims an improvement needs a measurement.
- Conflict: ATDD wants boundary tests; they are slower. Keep one black-box test
  per criterion and push combinations down to unit tests.
