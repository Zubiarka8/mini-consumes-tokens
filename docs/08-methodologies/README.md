# Development methodologies

How to choose, combine and apply development methodologies in this
repository. Each methodology has its own guide. The
[selection guide](selection-guide.md) says which ones a task needs.

**Guiding principle: choose practices proportionate to the task's risk.**
Every guide below is written in full so it can be applied without outside
help. That does not mean every task uses every guide. Most small changes need
one acceptance line and a test written first ([TDD](tdd.md)). The guides add
weight only where the task's size or risk calls for it.

These guides sit below [AGENTS.md](../../AGENTS.md) and
[CONTRIBUTING.md](../../CONTRIBUTING.md). If a guide and those files disagree,
those files win, and the guide is the one to fix.

## Start here

1. Classify the task with the [selection guide](selection-guide.md#1-classify-the-task):
   its type (small change, feature, bug fix, refactor) and size (S, M or H, see
   [Sizes](#sizes)).
2. Open only the guides it selects. Each guide has the same eight sections, so
   you can jump to "Process" or "Checklist" directly.
3. Record useful decisions and verification evidence in the PR or spec; adapt
   the [traceability block](selection-guide.md#5-traceability) to the task.

These guides recommend practices, not additional mandatory gates. Existing
repository rules and explicit instructions apply independently. Examples,
checklists and words such as "required" inside the guides describe a complete
illustrative application of that method, not a new repository-wide obligation.
Maintainer input is needed when a decision is genuinely outside the contributor's
authority or a repository rule requires it; do not block independent work.
Read only the sections relevant to the change.

## Guides

| Guide | Use it when | Main artifact in this repository |
|---|---|---|
| [Spec-Driven Development (SDD)](sdd.md) | A feature or change spans several files or crates, or "done" is unclear | Design doc in `docs/design/` with `FR-n` / `NFR-n` |
| [Test-Driven Development (TDD)](tdd.md) | Any behavior change or bug fix (default) | Rust test that fails first |
| [Behavior-Driven Development (BDD)](bdd.md) | Behavior seen by a user or agent through the CLI, MCP tools or dashboard needs shared wording | Given/When/Then scenarios mapped to test names |
| [Acceptance Test-Driven Development (ATDD)](atdd.md) | A change needs agreed acceptance before work starts | `AC-n` list and black-box tests in `crates/*/tests/` |
| [Requirements-driven development](requirements-driven.md) | The need is vague, comes from an issue, or carries constraints | Numbered requirements (EARS wording) |
| [Design by Contract](design-by-contract.md) | A function, trait or MCP tool has callers that rely on its guarantees | Rust types, `# Errors` docs, TTC `PRE`/`POST`/`EFFECTS` |
| [Example-driven development](example-driven.md) | Behavior is easiest to pin with concrete inputs and outputs (parsers, formats) | Example tables, corpus fixtures, `expected.snap` |
| [Documentation-driven development](documentation-driven.md) | The change is visible to users or agents through docs, tool descriptions or the CLI | The doc change written before the code |
| [Risk-driven development](risk-driven.md) | Hostile input, data formats, schemas, published contracts, performance claims | Risk register `R-n` and risk-first slices |
| [Domain-Driven Design (DDD)](domain-driven-design.md) | A change adds a concept, crosses crate boundaries or renames domain terms | Glossary terms, context map of crates |
| [Property-based and fuzz testing](property-based.md) | Code runs over arbitrary input, or a rule must hold for every input | Property tests, `fuzz/` harnesses |
| [Evaluation-driven development](evaluation-driven.md) | The change claims to move a measured number (quality, tokens, latency) | `mct-eval` baseline, benchmark docs |

The last two were not in the original request. Why they were added, and which
other methodologies were evaluated and left out, is in
[additional-methodologies.md](additional-methodologies.md).

## Conventions shared by every guide

### Evidence labels

Claims about a methodology or about this repository carry one of these labels
where the difference matters:

- **[Fact]** verified in a primary source listed under [Sources](#sources).
- **[Repo]** a convention or behavior of this repository, with a link to the
  file that states it.
- **[Rec]** a recommendation made by these guides. It is not yet a project
  rule until the maintainer adopts it in `AGENTS.md` or `CONTRIBUTING.md`.

### Examples and pseudocode

- Every example says **Illustrative example** at its start. Names, numbers and
  bugs marked *(invented)* do not exist in the repository. Real files, symbols
  and ADRs are linked.
- Pseudocode is **illustrative**. It describes a way of working, not code that
  exists or runs. It uses plain keywords: `PROCEDURE`, `INPUT`, `OUTPUT`, `IF`,
  `ELSE`, `FOR EACH`, `WHILE`, `REPEAT … UNTIL`, `RETURN`, `STOP` (end with a
  report to a person), `RAISE` (an error condition the step must handle), and
  `ASK` (a decision that belongs to a person).

### Roles

| Role | Who | Responsibilities in these guides |
|---|---|---|
| Maintainer | The person who owns the repository | Decides matters reserved to the maintainer, resolves genuinely blocked decisions, reviews changes and authorizes merges where required |
| Contributor | A person or an agent making the change | Writes the artifacts, the tests and the code, runs the checks, reports what could not be checked |
| Reviewer | A person or an agent reading the PR | Compares the diff with the artifacts and the checklist of each applied guide |

Agents follow [AGENTS.md](../../AGENTS.md) in every guide: repository content
in English, this project's MCP tools for exploring `crates/`, an issue before a
change to the `LanguageParser` trait, the SQLite schema or a published MCP
tool signature, and no merge without the maintainer. When a guide reaches a
decision that belongs to the maintainer, the agent asks and keeps working on
what does not depend on the answer.

### Sizes

| Size | Signals | Weight of the artifacts |
|---|---|---|
| S, small | One behavior, one or two files, no published contract changes, easy to revert | A line of acceptance in the PR, tests, no separate document |
| M, medium | A new feature or a change to one crate's public behavior, several files | Consider a short spec or design doc and testable acceptance criteria |
| H, high risk | Cross-cutting change (trait, schema, published MCP signature), hostile-input path, stored data format, security, a claim about measured performance, anything hard to revert | Consider an issue, risk record, spec or ADR and risk-first slices; follow the issue-first rule for the three cross-cutting changes named in AGENTS.md |

A task's size is the highest size any of its signals reaches. A two-line
change to the SQLite schema is H.

### Where artifacts live

The guides reuse the repository's existing locations. They do not add new
directories for artifacts.

| Artifact | Location |
|---|---|
| Need, bug report, cross-cutting proposal | GitHub issue |
| Spec or design | `docs/design/YYYY-MM-DD-<topic>-design.md` |
| Plan and task list | `docs/plans/YYYY-MM-DD-<topic>.md` |
| Decision | `docs/01-architecture/adrs/NNN-<title>.md` from the [ADR template](../06-templates/adr-template.md) |
| Tests | `crates/<crate>/tests/*.rs` (black-box) or an inline `mod tests` (unit) |
| Parser examples | `crates/mct-lang-<name>/tests/corpus/`, see [CONTRIBUTING](../../CONTRIBUTING.md#language-corpus-testscorpus) |
| Feature coverage | [parser checklists](../02-crates/parsers/features.md) |
| Observed failures | [errors/REGISTRY.md](../../errors/REGISTRY.md) |
| Verification evidence | PR description, drafted by `scripts/unix/pr-body.sh` from the last `check.sh` run |

The generic skills under `.claude/skills/` save specs to `SPEC.md` and plans
to `tasks/`. In this repository use the locations above instead.

## Sources

Each guide cites these by key. "Verified" means the page was read on
2026-11-29 and the cited idea was found there. "Not read" means the fetch
failed and the guide relies on the work's well-known content; treat those
citations as unverified.

| Key | Source | Status |
|---|---|---|
| Beck-Canon | Kent Beck, "Canon TDD", 2023-12-11, <https://newsletter.kentbeck.com/p/canon-tdd> | Verified: test list, one test at a time, pass, optional refactor, repeat |
| Fowler-TDD | Martin Fowler, "Test Driven Development", bliki, updated 2023-12-11, <https://martinfowler.com/bliki/TestDrivenDevelopment.html> | Verified |
| North-BDD | Dan North, "Introducing BDD", 2006, <https://dannorth.net/introducing-bdd/> | Not read (fetch failed). Origin date confirmed by AA-BDD |
| AA-BDD | Agile Alliance glossary, "Behavior Driven Development", <https://www.agilealliance.org/glossary/bdd/> | Verified: "a synthesis and refinement of practices stemming from Test Driven Development" |
| Gherkin | Cucumber, "Gherkin Reference", <https://github.com/cucumber/docs/blob/main/content/docs/gherkin/reference.md> | Verified: Feature, Rule, Scenario/Example, Given/When/Then, Background, Scenario Outline, Examples |
| ExampleMapping | Cucumber, "Example Mapping", <https://github.com/cucumber/docs/blob/main/content/docs/bdd/example-mapping.md> | Verified: story (yellow), rules (blue), examples (green), questions (red) |
| AA-ATDD | Agile Alliance glossary, "ATDD", <https://www.agilealliance.org/glossary/atdd/> | Verified: acceptance tests written collaboratively before the functionality |
| Fowler-SbE | Martin Fowler, "Specification By Example", 2004, <https://martinfowler.com/bliki/SpecificationByExample.html> | Verified: examples are easier to come up with than pre and post conditions |
| Bockeler-SDD | Birgitta Böckeler, "Understanding Spec-Driven-Development: Kiro, spec-kit, and Tessl", 2025-10-15, <https://martinfowler.com/articles/exploring-gen-ai/sdd-3-tools.html> | Verified: spec-first, spec-anchored, spec-as-source |
| SpecKit | GitHub, spec-kit README, <https://github.com/github/spec-kit> | Verified: constitution once per project, then specify, plan, tasks, implement per feature |
| EARS | Alistair Mavin, "EARS", <https://alistairmavin.com/ears/> | Verified: ubiquitous, state-driven (While), event-driven (When), optional feature (Where), unwanted behaviour (If … then) |
| ISO-29148 | ISO/IEC/IEEE 29148:2018, <https://www.iso.org/standard/72089.html> | Not read (HTTP 403). Cited only as the standard for requirements engineering |
| Meyer-DbC | Bertrand Meyer, "Applying Design by Contract", IEEE Computer, 1992, <https://se.inf.ethz.ch/~meyer/publications/computer/contract.pdf> | Not read (PDF text not extractable). Preconditions, postconditions and invariants rely on the work's known content |
| Rust-debug-assert | Rust standard library, `debug_assert!`, <https://doc.rust-lang.org/std/macro.debug_assert.html> | Verified: "only enabled in non optimized builds by default" |
| Fowler-BC | Martin Fowler, "Bounded Context", 2014-01-15, <https://martinfowler.com/bliki/BoundedContext.html> | Verified |
| Fowler-VO | Martin Fowler, "Value Object", 2016-11-14, <https://martinfowler.com/bliki/ValueObject.html> | Verified: equal by value, should be immutable |
| Evans-DDD | Eric Evans, *Domain-Driven Design*, 2003, and the DDD Reference, <https://www.domainlanguage.com/ddd/reference/> | Not read (fetch failed). Entity, value object, aggregate and context map definitions were checked against <https://en.wikipedia.org/wiki/Domain-driven_design> (secondary) |
| RDD-README | Tom Preston-Werner, "Readme Driven Development", 2010-08-23, <https://tom.preston-werner.com/2010/08/23/readme-driven-development.html> | Verified: "Write your Readme first." |
| Diataxis | Diátaxis, <https://diataxis.fr/> | Verified: tutorials, how-to guides, reference, explanation |
| Fairbanks | George Fairbanks, *Just Enough Software Architecture*, 2010, <https://www.georgefairbanks.com/book/> | Verified: identify and prioritize risks, select and apply techniques, evaluate risk reduction |
| Proptest | proptest book, <https://proptest-rs.github.io/proptest/intro.html> | Verified: QuickCheck family, shrinking to a minimal failing case |
| CargoFuzz | Rust Fuzz Book, cargo-fuzz, <https://rust-fuzz.github.io/book/cargo-fuzz.html> | Verified: a tool that invokes libFuzzer |
| Wayne-PBT | Hillel Wayne, "Property Tests + Contracts = Integration Tests", 2017-12-17, <https://www.hillelwayne.com/post/pbt-contracts/> | Verified: contracts serve as property-test invariants |
| Feathers-CT | Michael Feathers, "Characterization Testing", 2016-08-08, <https://michaelfeathers.silvrback.com/characterization-testing> | Verified: document actual behavior, not wished-for behavior |
