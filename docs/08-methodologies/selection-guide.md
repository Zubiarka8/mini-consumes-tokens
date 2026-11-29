# Selecting and combining methodologies

Which methodologies a task needs, in which order, and how their artifacts
connect. Read [the overview](README.md) first for the labels, roles and sizes
used here.

This guide offers a decision aid, not a policy that creates approval gates or
requires every listed artifact. The existing rules in AGENTS.md and
CONTRIBUTING.md still apply. In the workflows below, gates, classifications,
checklists and approvals are illustrative unless an existing rule or an explicit
instruction independently requires them. Record assumptions and continue work
that is not blocked by a genuinely unresolved decision.

Developing every methodology does not mean applying every methodology. A task
gets the ones its signals select, and nothing else. When in doubt, pick fewer
and say in the PR what you left out and why.

## 1. Classify the task

Answer four questions. Write the answers in the PR description; for M and H
tasks also in the spec.

1. **Type.** Small change, new feature, bug fix, refactor, or one of these at
   high risk. A refactor changes no behavior. A bug fix addresses unintended behavior; an existing spec, doc or test can
   establish intent, but their absence does not automatically make it a feature.
2. **Size.** S, M or H from the [size table](README.md#sizes). The highest
   signal wins.
3. **Signals.** Which of the triggers in the table below are present.
4. **Unknowns.** What you do not know yet: the need, the current behavior,
   the domain term, the cost. Unknowns select methodologies too.

## 2. Selection matrix

**Suggested starting set by type** (adapt to the change):

| Type | Base set |
|---|---|
| Small change (S) | [TDD](tdd.md) for any behavior; one acceptance line in the PR |
| New feature | [Requirements](requirements-driven.md) → [ATDD](atdd.md) → [TDD](tdd.md); [SDD](sdd.md) at M and above |
| Bug fix | [TDD](tdd.md) with a reproduction test; [Requirements](requirements-driven.md) only when the promised behavior is unclear |
| Refactor | Characterization tests ([TDD](tdd.md#refactoring-and-characterization-tests)) before the change, [DDD](domain-driven-design.md) when names or boundaries move |
| High risk (H) | [Risk-driven](risk-driven.md) first, then [SDD](sdd.md) with an ADR, then the type's base set |

**Signals for considering a methodology** (any type, any size):

| Signal in the task | Add | Why |
|---|---|---|
| Behavior an agent or user observes through the CLI, an MCP tool or the dashboard, and the wording matters | [BDD](bdd.md) | Shared scenarios keep tool descriptions, docs and tests in step |
| A function, trait or MCP tool whose callers rely on stated guarantees changes | [Design by Contract](design-by-contract.md) | Callers break on silent changes to pre or postconditions |
| Parser, format or manifest behavior that is easiest to state as input → output | [Example-driven](example-driven.md) | Tables and corpus fixtures pin it precisely |
| Code that runs over arbitrary or hostile input | [Property-based and fuzz](property-based.md) | Hand-picked examples miss the inputs that crash |
| A user- or agent-facing doc, tool description or CLI help changes | [Documentation-driven](documentation-driven.md) | The doc is the first test of the design |
| A new concept, a renamed term, or a change that crosses crates | [DDD](domain-driven-design.md) | Keeps the language and the crate boundaries consistent |
| The PR claims to move a measured number | [Evaluation-driven](evaluation-driven.md) | A claim needs a measurement and a baseline |
| The need is vague, comes from a long issue, or carries verbatim constraints | [Requirements](requirements-driven.md) | Ambiguity resolved before code |
| Several independently testable capabilities in one request | [SDD](sdd.md) with a capability map | One spec per capability |
| Stored data, schema, published contract, security, or "hard to revert" | [Risk-driven](risk-driven.md) | The task is H regardless of size |

**Where one artifact serves several methodologies.** Write it once and link
it from the others:

| Artifact | Serves | Write it in |
|---|---|---|
| Acceptance criteria `AC-n` | ATDD acceptance, SDD success criteria, BDD scenario titles | The spec (M, H) or the PR description (S) |
| Given/When/Then scenarios | BDD, ATDD acceptance tests, example tables | The spec, next to the `AC-n` they refine |
| Example tables | Example-driven, BDD `Examples`, TDD test list | The spec or the test file's module doc |
| Contracts (`PRE`/`POST`, `# Errors`) | Design by Contract, property invariants, docs | Rust doc comments and `tools.ttc` |
| Risk register `R-n` | Risk-driven, SDD boundaries, ADR consequences | The spec or the ADR |
| Glossary terms | DDD, BDD wording, documentation | [glossary.md](../00-system/glossary.md) |

## 3. Selection pseudocode

Illustrative pseudocode, not executable and not implemented in any script.

```text
PROCEDURE select_methodologies(task)
  INPUT  task: description, linked issue, files likely touched
  OUTPUT ordered list of methodologies, size, reasons

  size ← S
  FOR EACH signal IN size_signals(task)            # see README "Sizes"
    size ← max(size, signal.size)

  IF task touches LanguageParser trait OR SQLite schema OR published MCP signature
    size ← H
    require issue_before_pr(task)                   # AGENTS.md "Cross-cutting changes"

  selected ← base_set(task.type, size)              # section 2, first table
  reasons  ← { m: "base set for " + task.type FOR EACH m IN selected }

  FOR EACH trigger IN trigger_table                 # section 2, second table
    IF trigger.matches(task)
      add trigger.methodology TO selected WITH reason trigger.why

  IF size = H
    move risk_driven TO front OF selected
  IF unknowns(task) contains "the need itself"
    move requirements_driven TO front OF selected   # after risk, before the rest

  remove_duplicates(selected)
  IF count(selected) > 4 AND size ≠ H
    reconsider scope and whether the task should be split; ask only if a decision is blocked

  RETURN selected IN canonical_order, size, reasons

canonical_order =
  risk_driven, requirements_driven, domain_driven_design, sdd,
  documentation_driven, bdd, atdd, example_driven, design_by_contract,
  tdd, property_based, evaluation_driven
```

The canonical order goes from "what could go wrong and what is needed" to
"what exactly is built" to "how it is proved". Skip any entry that was not
selected.

## 4. Integrated flows

Each flow lists the steps, the artifact of each step and when to stop. The
steps reference the guide that owns the detail.

### 4.1 Small change (S)

1. Write one acceptance line in the PR draft: "After this change, …".
2. If behavior changes: one failing test ([TDD](tdd.md)), then the code, then
   refactor.
3. If a doc, tool description or help text changes, edit it in the same PR
   ([Documentation-driven](documentation-driven.md), lightweight form).
4. `scripts/unix/check.sh -p <crate>`, then the full `check.sh` before the PR.
5. Done when the acceptance line holds, the test exists and fails without the
   change, and the checks are green.

Reassess scope and risk when the change grows; file count alone does not
require escalation.

### 4.2 New feature (M)

1. Requirements from the issue: numbered, EARS wording, open questions listed
   ([Requirements](requirements-driven.md)).
2. Spec in `docs/design/` with objective, boundaries, `AC-n`
   ([SDD](sdd.md)). Record who reviewed it, if anyone did; otherwise the PR
   review covers it. Ask first only about questions that block an `AC-n`.
3. If user- or agent-visible: draft the doc and tool description first
   ([Documentation-driven](documentation-driven.md)); write scenarios for the
   key behaviors ([BDD](bdd.md)).
4. Acceptance tests for each `AC-n`, failing ([ATDD](atdd.md)).
5. Plan and tasks in `docs/plans/` when there are more than three tasks.
6. For each task: TDD loop; contracts on new public functions
   ([Design by Contract](design-by-contract.md)); examples or corpus for parser
   work ([Example-driven](example-driven.md)).
7. Acceptance tests green, checklists and coverage tables updated in the same
   PR, `check.sh` green.
8. Done when every `AC-n` maps to a passing test or a recorded manual check,
   and the traceability block is complete.

### 4.3 Bug fix

1. Reproduce. Record the exact command, input and output. If the failure came
   from an MCP tool, log it in [errors/REGISTRY.md](../../errors/REGISTRY.md)
   as `AGENTS.md` requires.
2. Decide whether it is a bug: is the behavior unintended? A spec, doc, test
   or contract that promises the other behavior settles it. If none exists,
   judge from the code's evident intent (a crash, a panic on repository
   content, results that contradict the tool's own description). Switch to
   the feature flow only when the expected behavior is genuinely new; if
   that is unclear, say so in the PR or ask.
3. Write the reproduction test. It must fail for the reported reason
   ([TDD](tdd.md#bug-fixes-prove-it-first)).
4. Fix the smallest cause. Never edit the test's expectation to match the bug.
5. Look for the same defect in sibling code (other `mct-lang-*` crates often
   share a shape); add tests there or record them as follow-ups.
6. Done when the reproduction test passes, every other changed expectation is
   explained in the PR (corrected behavior, not a fit to the fix), and the
   registry entry is updated if one exists.

### 4.4 Refactor

1. State the behavior that must not change and how you will observe it.
2. Find the existing tests that cover it (`find_tests`, `impact_analysis`).
   Where coverage is missing, add characterization tests that record current
   behavior ([TDD](tdd.md#refactoring-and-characterization-tests)).
3. If names or crate boundaries move, check the glossary and the context map
   ([DDD](domain-driven-design.md)).
4. Change in small steps, running the tests after each.
5. Done when no test expectation changed, `mct-eval` shows no regression, and
   the diff contains no behavior change. A behavior change found on the way is
   a separate PR.

### 4.5 High-risk change (H)

1. For a change to the `LanguageParser` trait, the SQLite schema or a
   published MCP tool signature, open the issue first and wait for the
   maintainer's direction on that part ([AGENTS.md](../../AGENTS.md#cross-cutting-changes)).
   Other H signals need no issue first; open one when the decision is
   expensive to reverse and you want it discussed before the PR.
2. Risk register: list risks, rate them, pick a technique per risk
   ([Risk-driven](risk-driven.md)).
3. Spec plus ADR (next free number) when a decision is expensive to reverse,
   with the risk register in the ADR's Consequences or Verification
   ([SDD](sdd.md)). Record who reviewed them; the PR review is the default.
4. Slice risk-first: the slice that proves the riskiest assumption goes first
   (for example, the migration on a copy of a real store).
5. Then the feature or bug flow for each slice, with contracts and
   property-based or fuzz tests where input is hostile.
6. Measured claims go through [Evaluation-driven](evaluation-driven.md).
7. Done when every high risk is mitigated or listed as residual in the PR
   with its evidence, and the ADR's Verification section lists the evidence.
   Accepting a residual risk is part of the maintainer's PR review; do not
   record an acceptance that did not happen.

### 4.6 Flow pseudocode

Illustrative pseudocode for walking any of the flows above.

```text
PROCEDURE run_change(task)
  methods, size, reasons ← select_methodologies(task)
  record classification IN pr_draft                 # type, size, methods, reasons

  IF task touches LanguageParser trait OR SQLite schema OR published MCP signature
    open issue; wait for direction ON that part      # the only required gate
  FOR EACH artifact IN artifacts_for(methods, size)  # spec, AC list, register
    produce(artifact); record reviewer OR "not reviewed yet"
    IF artifact has a question that blocks what is built
      decision ← ASK maintainer
      IF decision = "stop" THEN STOP with report
      continue independent work while waiting

  FOR EACH slice IN plan(task, order = risk_first IF size = H ELSE dependency_order)
    REPEAT
      write_failing_test(slice)                     # RED
      result ← run focused tests
      IF result is green before any code
        RAISE "test does not test the slice"        # fix the test, not the code
      implement_minimum(slice)                      # GREEN
      refactor_with_tests_green(slice)
    UNTIL slice acceptance holds

    ON requirement_change(new_need)
      update requirement, then spec, then AC, then tests  # never code first
      IF new_need raises size THEN re-run select_methodologies
    ON unexpected_result(observation)
      record observation; ASK "bug in code, in test, or in the spec?"
      IF tool error THEN log in errors/REGISTRY.md
    ON cross_cutting_discovered
      STOP slice; open issue; continue only independent slices

  run scripts/unix/check.sh
  IF any check fails THEN fix; report the failure output if it cannot be fixed
  fill traceability_block(task)
  RETURN pr_draft                                   # no merge: maintainer decides
```

## 5. Traceability

Traceability links the need to the evidence. Keep it proportional: S tasks
need only the first and last lines of the block below.

### IDs

Reuse IDs the repository already has before inventing new ones.

| ID | Meaning | Defined in |
|---|---|---|
| `#N` | Need or bug | GitHub issue |
| `FR-n`, `NFR-n` | Functional and non-functional requirement | Spec in `docs/design/` (existing convention) |
| `C-n` | Constraint quoted from its source | Spec ([requirements guide](requirements-driven.md#4-artifacts)) |
| `AC-n` | Acceptance criterion | Spec, or PR description for S tasks |
| `R-n` | Risk | Spec or ADR |
| `ADR-NNN Dn` | Decision `n` of an ADR (existing convention, e.g. ADR-052 D1) | `docs/01-architecture/adrs/` |
| `FN01`, … | Parser feature | [features.md](../02-crates/parsers/features.md) (existing) |
| `LS-nn`, `LIB-nn`, `DC-nn`, … | Capability requirement shared by every addition of its kind | [specs/](../../specs/README.md#requirement-ids) |
| `ERR-NNN` | Observed failure | [errors/REGISTRY.md](../../errors/REGISTRY.md) (existing) |
| `path::test_name` | Test that proves an `AC-n` or `FR-n` | The test file |

Test names stay descriptive (`missing_field_is_an_error_not_a_panic`). The
link from an `AC-n` to a test lives in the spec's traceability table or in the
PR, not in the test name.

### Traceability block

Copy into the PR description (S, M) or the spec (M, H). Delete lines that do
not apply.

```markdown
## Traceability
- Need: #N
- Classification: <type>, <S|M|H>; methodologies: <list>; skipped: <list and why>
- Requirements: FR-1, FR-2, NFR-1 (docs/design/<file>.md)
- Decisions: ADR-NNN D1
- Risks: R-1 mitigated by <test or technique>; R-2 residual, <accepted by who on date | awaiting PR review>
- Acceptance: AC-1 → crates/<crate>/tests/<file>.rs::<test>; AC-2 → manual check <what>
- Evidence: check.sh summary (pr-body.sh), mct-eval result, checklist rows updated
- Not checked: <anything that could not be run, and why>
```

### Keeping the chain intact

- A requirement changes: update it in the spec first, then the `AC-n`, then
  the tests, then the code. Mark removed requirements as withdrawn instead of
  deleting their IDs, so links do not silently point elsewhere.
- A design doc whose implementation diverged gets a status note at the top,
  as [the reviewed dead-code design](../design/2026-10-22-mcp-reviewed-dead-code-design.md)
  does. The ADR, not the design doc, records the final decision.

## 6. Dry runs

Three illustrative tasks walked through the selection and the flows. All three
tasks are *(invented)*; the files and tools they touch are real.

### 6.1 S: compound suffix in upper case *(invented bug)*

Report: `BACKUP.TAR.GZ` appears in the path catalog as format `gz` instead of
`tar.gz`.

- Classification: bug fix, S (one registry module, no contract change).
  Triggers: format behavior stated as input → output (example-driven, light).
- Methodologies: TDD; example table inside the test.
- Flow 4.3: reproduce with `mct-cli files`; the
  [path catalog ADR](../01-architecture/adrs/052-path-catalog.md) D2 promises
  case-insensitive matching and compound suffixes first, so it is a bug; write
  the failing test with three examples (`a.tar.gz`, `A.TAR.GZ`, `a.Tar.Gz`);
  fix; check.
- Traceability: `Need: #N`, `Acceptance: AC-1 → …::compound_suffixes_match_in_any_case`,
  `Evidence: check.sh -p mct-index`.

The full TDD walk-through of this bug is in the [TDD guide](tdd.md#5-applied-example).

### 6.2 M: per-method Lodash packages *(invented task, real gap)*

[CONTRIBUTING](../../CONTRIBUTING.md#frameworklibrary-coverage-beyond-the-language-table)
lists per-method packages (`lodash.debounce`) as not modeled.

- Classification: feature, M (JS/TS parser, one library module, coverage table).
  Triggers: parser behavior as input → output (example-driven), arbitrary input
  (property-based, light: the existing fuzz harness already covers the crate),
  coverage doc changes (documentation-driven, light).
- Methodologies: requirements → ATDD → example-driven → TDD.
- Flow 4.2: requirements in EARS ("When a file imports `debounce` from
  `lodash.debounce`, the JS/TS parser shall …"); `AC-n`; an example table
  becomes the corpus scenario; TDD per example; coverage table and checklist
  rows in the same PR.

The example-driven guide works through this task in detail.

### 6.3 H: review store format version 4 *(invented task)*

A new field in `.mct-index/review-decisions.toon` (format version 3 today,
see the [acceptance record](../01-architecture/dashboard-review-acceptance.md)).

- Classification: feature at H: stored data format, concurrent writers, older
  binaries reading newer files, user data that cannot be regenerated.
- Methodologies: risk-driven → requirements → DDD (the review decision is a
  domain concept with an identity) → SDD with ADR → ATDD → contracts → TDD →
  property-based (round trip).
- Flow 4.5: risk register (data loss, downgrade, lock contention);
  the first slice proves read-v3/write-v4/read-back on a copy of a real store;
  ADR with risks in Consequences; residual risks listed for the PR review.
  The issue is optional here: the store is a file, not the SQLite schema.

The risk-driven guide works through this task in detail.

## 7. When methodologies pull in different directions

| Tension | Resolution |
|---|---|
| SDD wants the spec complete; TDD wants the next test now | Spec the behavior and acceptance only. Leave internal design to the TDD loop. |
| BDD scenarios and Rust tests drift apart | The scenario lives in the spec; the test name and a one-line doc comment point to its `AC-n`. Change the spec first. |
| Example-driven snapshots (`expected.snap`) vs. characterization of bugs | A snapshot may only record correct behavior or a labelled `Known limit:`. A bug gets `#[ignore = "#NN: …"]` ([CONTRIBUTING](../../CONTRIBUTING.md#language-corpus-testscorpus)). |
| Risk-driven wants more checks; S tasks want speed | Size decides. If an H signal exists the task is H, whatever its line count. |
| DDD wants new types; the code base uses plain structs | Introduce a type only when it carries an invariant a caller would otherwise break. |
| Documentation-driven wants docs first; the design is still moving | Write the doc draft in the spec, not in `README.md`, until the design settles. |

## 8. Pending decisions

These need the maintainer. The guides work without them.

- Whether the [Rec] items in these guides become rules in `AGENTS.md`.
  Today `AGENTS.md` only links here.
- Whether to commit a small check for the guide structure (today it is a
  review step, see the [plan](../plans/2026-11-29-development-methodologies.md)).
- Whether to add `proptest` as a dev-dependency
  ([property-based guide](property-based.md#2-applicability)).
- Whether to extend [glossary.md](../00-system/glossary.md) with the terms the
  [DDD guide](domain-driven-design.md#4-artifacts) lists as missing.
