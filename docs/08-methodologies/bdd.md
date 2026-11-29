# Behavior-Driven Development (BDD)

Part of the [methodology guides](README.md). Selection: [selection guide](selection-guide.md).

## 1. Definition and objective

BDD describes a system's behavior as concrete scenarios written in a language
shared by everyone involved, then automates those scenarios as tests. The
Agile Alliance defines it as "a synthesis and refinement of practices stemming
from Test Driven Development" and ATDD **[Fact, AA-BDD]**. Dan North
documented the approach in 2006 **[Fact, AA-BDD; North-BDD not read]**. BDD
takes the idea of a *ubiquitous language* from Domain-Driven Design
**[secondary: Wikipedia "Behavior-driven development"; not checked in a
primary source]**.

**Core concepts.**
- *Scenario*: one concrete example of behavior, in three parts. **Given** the
  initial context, **When** the event or action, **Then** the expected
  outcome. Extra clauses use **And** / **But**.
- *Rule*: one business rule that the scenarios under it illustrate. Gherkin
  has `Feature`, `Rule`, `Scenario` (or `Example`), `Background`,
  `Scenario Outline` with `Examples` **[Fact, Gherkin]**.
- *Shared language*: scenarios use the domain's words (from the
  [glossary](../00-system/glossary.md)), not implementation words.
- *Outside-in*: start from behavior a user or agent sees, then work inward.

**Who the "users" are here.** This project's behavior is consumed by people
using the CLI and dashboard and by **AI agents** calling MCP tools. For an
agent, the tool description (`WHEN`/`ERR` in `tools.ttc`) is part of the
behavior: it decides whether the agent calls the tool at all. BDD scenarios
are therefore a good place to agree the wording of tool descriptions, docs and
test names at once.

**What it solves.** Behavior described differently in the issue, the docs,
the tool description and the tests; reviewers unable to tell what a test
protects.

**Expected results.** A short set of scenarios per behavior, each mapped to an
automated test, written in the same terms as the docs and tool descriptions.

**Not to be confused with:**
- *TDD* ([guide](tdd.md)): TDD drives code one unit test at a time and needs
  no shared wording. BDD drives the conversation and the outer tests.
- *ATDD* ([guide](atdd.md)): ATDD is about agreeing acceptance before work
  starts; the criteria may be a list. BDD is about expressing behavior as
  scenarios in shared language. The two often share one artifact.
- *Using Cucumber*: BDD is a practice, not a tool. Gherkin files are one way
  to automate scenarios, not a requirement.

## 2. Applicability

**Use it** when behavior is observed through the CLI, an MCP tool or the
dashboard and several artifacts must describe it the same way; when a review
decision, a filter or a default could be read in more than one way; when an
agent's choice of tool depends on the wording.

**Full use is not justified** for internal helpers, parser internals whose
behavior is better stated as example tables ([guide](example-driven.md)), or
S bug fixes whose expected behavior is already written down.

**Tailoring by size.**

| Size | Form |
|---|---|
| S | One scenario in the PR description, mapped to one test |
| M | A scenario list per rule in the spec; each scenario becomes a black-box test |
| H | As M, plus scenarios for degraded states (unreadable store, stale index, concurrent writers); the wording is reviewed with the PR |

**[Rec] Automation without a new dependency.** Scenarios live as text in the
spec. Each one is automated as a plain Rust test whose name states the
outcome and whose body follows Given/When/Then as Arrange/Act/Assert. Adding
`cucumber` (the Rust Gherkin runner) is not justified today: the audience
reading scenarios is the maintainer and agents, who read the spec, and a
second test runner would add a dependency and a CI step. Revisit if
non-developers start writing scenarios.

**Benefits.** One vocabulary across issue, docs, tool description and tests;
test names that read as a specification; gaps found when a scenario cannot be
written.

**Costs.** Time spent on wording; keeping scenarios and tests in step.

**Limitations.** Scenarios are examples, not proofs; they cover only the
cases discussed. They do not replace contracts or property tests for "every
input" rules.

**Frequent mistakes.**
- Scenarios that describe clicks or function calls instead of outcomes
  ("When I call `scan_dead_code`").
- Many `And` clauses: the scenario tests several behaviors.
- Implementation words in scenarios (SQL tables, struct names).
- Scenarios nobody automates, which then drift.

## 3. Process

| Step | Input | Activity | Who | Output |
|---|---|---|---|---|
| 1. Find the rules | Requirement, issue, ADR | Name each business rule the behavior follows | Contributor, maintainer | Rule list |
| 2. Discover examples | Rules | For each rule, ask "what is a case where this matters? and an edge?" ([example mapping](example-driven.md#3-process)) | Contributor; maintainer answers questions | Example list, open questions |
| 3. Formulate | Examples | Write each as a Given/When/Then scenario using glossary terms | Contributor | Scenarios in the spec |
| 4. Review wording | Scenarios, docs, `tools.ttc` | Check the same words appear in the docs and tool description; add missing glossary terms | Contributor, reviewer | Aligned vocabulary |
| 5. Automate | Scenarios | One black-box test per scenario; name = outcome; body = Arrange/Act/Assert | Contributor | Failing tests |
| 6. Implement | Failing tests | TDD inside each scenario ([guide](tdd.md)) | Contributor | Passing tests |
| 7. Verify | All | `check.sh`; scenario ↔ test table complete | Contributor, reviewer | Traceability |

**Decision points.**
- A scenario needs a word the glossary lacks: define it (DDD) before
  continuing.
- Two people read a scenario differently: it is ambiguous. Split it or make
  the Given more precise.
- A rule has no example anyone can name: question the rule.

**Changes of requirements.** Change the scenario first, then its test. Keep
the old scenario as a comment in the spec only if the behavior is kept for
compatibility.

**Unexpected results.** A scenario that passes before implementation means
the behavior exists or the Given does not set the context you think. Inspect
before going on.

**Agents.** An agent can draft rules, examples and scenarios and automate
them. It asks the maintainer for answers to open questions instead of
choosing a behavior itself, and it keeps the wording of an existing tool
description unless the spec says to change it.

## 4. Artifacts

| Artifact | Required | Purpose |
|---|---|---|
| Rule list | M, H | Groups scenarios; shows what the behavior must respect |
| Scenarios | Required | The shared description of behavior |
| Scenario ↔ test table | M, H | Traceability; reviewers check it |
| Glossary additions | When a term is new | Keeps the language shared |

**Template: scenarios** (in the spec, under its success criteria).

```markdown
### Rule R<n>: <business rule in one sentence>
Refines: AC-n

Scenario: <outcome in a few words>
  Given <context, in glossary terms>
  And <more context, only if needed>
  When <one action by a user or an agent>
  Then <observable outcome>

Scenario Outline: <family of cases>
  Given <context with <placeholder>>
  When <action>
  Then <outcome with <placeholder>>
  Examples:
    | placeholder | outcome |
    | ...         | ...     |

| Scenario | Test |
|---|---|
| <title> | crates/<crate>/tests/<file>.rs::<test_name> |
```

Field purpose: *Refines* ties scenarios to the single `AC-n` list (no second
list); *Given/When/Then* keeps context, action and outcome separate; the
*Outline* form avoids near-duplicate scenarios and doubles as an example
table; the *table* lets a reviewer confirm each scenario is automated.

**Rust form of a scenario** (illustrative):

```rust
#[test]
fn a_false_positive_decision_hides_the_candidate_by_default() {
    // Given a dead-code candidate the reviewer marked false-positive
    // When an agent asks for dead code without include_reviewed
    // Then the candidate is not listed and the hidden count includes it
}
```

## 5. Applied example

**Illustrative example.** The behavior comes from
[ADR-023](../01-architecture/adrs/023-mcp-dead-code-reviews.md) and the
[reviewed dead-code design](../design/2026-10-22-mcp-reviewed-dead-code-design.md):
`find_dead_code` reads review decisions, hides dismissed and false-positive
findings by default, offers `include_reviewed`, exposes counts and review
labels, and "an unreadable store never suppresses findings". The scenario
wording and the test names below were written for this guide *(invented)*;
the real tests are in the `tests/review_decisions.rs` that ADR-023 cites.

**Need.** "People mark dead-code candidates false-positive or dismissed in the
dashboard and the CLI. `find_dead_code` over MCP ignores those decisions, so
an agent re-reviews rejected findings" (design doc, §1).

**Rules and scenarios.**

```gherkin
Rule R1: A decision made in one surface applies in every surface
  Refines: AC-1

  Scenario: a false-positive decision hides the candidate from agents
    Given the function "legacy_export" is a dead-code candidate
    And a reviewer marked it false-positive in the dashboard
    When an agent asks find_dead_code for the project
    Then "legacy_export" is not listed
    And the response counts it among the hidden findings

  Scenario: an agent can still see reviewed findings on request
    Given the same decision
    When an agent asks find_dead_code with include_reviewed
    Then "legacy_export" is listed with its review label

Rule R2: Review data never hides code when it cannot be trusted
  Refines: AC-2

  Scenario: an unreadable review store suppresses nothing
    Given the review store cannot be read
    When an agent asks find_dead_code
    Then every candidate is listed
    And the response reports the store's health
```

The name `legacy_export` is invented.

**Decisions taken while writing them.**
- "Hidden" instead of "filtered" or "suppressed", because the ADR's counts
  and the design doc speak of hidden findings; the same word goes into the
  tool's `ERR`/`WHEN` lines if they mention it.
- R2 was not in the original need. It came from asking "what is an edge
  case for R1?" and it is the scenario most likely to catch a dangerous
  regression.

**Scenario ↔ test table.**

| Scenario | Test *(invented names)* |
|---|---|
| a false-positive decision hides the candidate from agents | `…/tests/review_decisions.rs::false_positive_hidden_by_default` |
| an agent can still see reviewed findings on request | `…::include_reviewed_lists_label` |
| an unreadable review store suppresses nothing | `…::unreadable_store_hides_nothing` |

**Verification.** Each test written red against a server without the
feature, then green; `check.sh` green; the tool description and
[mcp-protocol-spec.md](../01-architecture/mcp-protocol-spec.md) use "hidden".

## 6. Pseudocode

Illustrative pseudocode of discovery and automation.

```text
PROCEDURE bdd(requirement)
  rules ← business_rules(requirement)
  vocabulary ← glossary ∪ terms_in(tools.ttc, docs)

  FOR EACH rule IN rules
    examples ← []
    REPEAT
      e ← ASK "a case where this rule matters?" OR "an edge of this rule?"
      IF e needs an answer nobody has
        add question TO open_questions; CONTINUE
      add e TO examples
    UNTIL no new example changes the expected outcome
    IF examples = [] THEN flag rule AS "question the rule"

    FOR EACH e IN examples
      s ← scenario(given = e.context, when = e.action, then = e.outcome)
      FOR EACH word IN s
        IF word is a domain term AND word ∉ vocabulary
          RAISE "undefined term"               # define it (DDD) before going on
      IF count(s.when) > 1 THEN split s
      add s TO spec UNDER rule

  FOR EACH s IN spec.scenarios
    t ← black_box_test(name = outcome_of(s), body = arrange_act_assert(s))
    IF run(t) passes before implementation
      RAISE "Given does not set the context, or behavior exists"
    implement WITH tdd UNTIL run(t) passes
    record (s, t) IN scenario_test_table

  check wording(tools.ttc, docs) uses the same terms AS scenarios
  RETURN scenario_test_table, open_questions
```

For the example: two rules, R2 found by the "edge" question, "hidden" checked
against the vocabulary, three tests recorded in the table.

## 7. Verification and quality

**Criteria.**
- Each scenario has one When and an observable Then.
- Each scenario maps to a test, and each test was seen failing first.
- The terms in scenarios, tool descriptions and docs are the same.
- Degraded states are covered for H changes.

**Evidence and limits.** The scenario ↔ test table shows coverage of the
discussed cases only. Passing scenarios do not prove the absence of other
behaviors.

**Common failures.**

| Failure | Signal |
|---|---|
| UI-script scenarios | Steps name functions, flags or clicks rather than outcomes |
| Vocabulary drift | The tool description says "suppressed", the test says "filtered", the doc says "hidden" |
| Orphan scenarios | A scenario in the spec with no row in the table |
| Scenario explosion | Dozens of near-identical scenarios; use an Outline |

### Checklist

- [ ] Rules named; each has at least one scenario
- [ ] Scenarios use glossary terms; new terms added
- [ ] One When per scenario; Then is observable
- [ ] Each scenario automated; table complete
- [ ] Tool descriptions and docs use the scenario wording
- [ ] `check.sh` green

## 8. Relation to other methodologies

- **[ATDD](atdd.md)**: scenarios refine the `AC-n` list; ATDD decides
  acceptance, BDD phrases it. Order: AC written → scenarios → tests.
- **[Example-driven](example-driven.md)**: example mapping is the discovery
  step; an Outline's `Examples` table is an example table.
- **[DDD](domain-driven-design.md)** owns the vocabulary BDD uses.
- **[Documentation-driven](documentation-driven.md)**: the scenario wording
  becomes the doc and tool description wording.
- **[TDD](tdd.md)** implements each scenario from inside.
- Conflict: BDD wants readable scenario names; Rust test names have length
  limits in practice. Keep the full wording in the spec and a shorter outcome
  in the test name, linked by the table.
