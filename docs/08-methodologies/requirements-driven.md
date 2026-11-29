# Requirements-driven development

Part of the [methodology guides](README.md). Selection: [selection guide](selection-guide.md).

## 1. Definition and objective

Requirements-driven development starts every change from an explicit,
numbered statement of what the system must do (functional requirements) and
how well or under which limits (non-functional requirements and constraints).
Design, tests and code are then derived from and traced back to those
statements. The international standard for the discipline is ISO/IEC/IEEE
29148 **[ISO-29148, not read]**; this guide relies on its practices only in
the general form described below.

**Core concepts.**
- *Elicitation*: finding the real need behind a request (an issue, a chat
  message, a bug report).
- *Analysis*: splitting, removing contradictions, spotting gaps.
- *Specification*: writing each requirement so it is singular, unambiguous
  and verifiable.
- *Validation*: the person who owns the need (issue author, maintainer, or the
  user who gave an agent the task) confirms the requirements describe it. In
  this repository that is a recommendation; without it, the PR review
  validates the list.
- *Management*: IDs, status, changes, traceability.
- *Kinds*: functional (`FR-n`, what the system does), non-functional
  (`NFR-n`, quality: limits, performance, portability), constraints (`C-n`,
  rules imposed from outside the change, such as the parser contract).

**EARS wording.** The Easy Approach to Requirements Syntax gives five
sentence patterns that make requirements less ambiguous **[Fact, EARS]**:

| Pattern | Template |
|---|---|
| Ubiquitous | The \<system\> shall \<response\>. |
| State-driven | While \<precondition\>, the \<system\> shall \<response\>. |
| Event-driven | When \<trigger\>, the \<system\> shall \<response\>. |
| Optional feature | Where \<feature is included\>, the \<system\> shall \<response\>. |
| Unwanted behaviour | If \<trigger\>, then the \<system\> shall \<response\>. |

**What it solves.** Code built for a misunderstood need; constraints lost
between an issue and a PR; requirements that cannot be tested.

**Expected results.** A short, numbered list with IDs that the spec,
acceptance criteria and tests cite.

**Not to be confused with:**
- *SDD* ([guide](sdd.md)): the spec covers a change (design boundary, plan,
  success criteria). Requirements state the need, independent of how it is
  built, and can outlive several specs.
- *ATDD* ([guide](atdd.md)): acceptance criteria are tests of requirements at
  the boundary. One requirement often has several criteria.
- *A backlog*: a backlog orders work; requirements define what each piece of
  work must achieve.

## 2. Applicability

**Use it** when the need is vague, arrives as a long issue or message, mixes
several needs, or comes with verbatim constraints. **[Repo]** The phase 2-3
tracker already quotes user constraints verbatim ([tracker](../plans/2026-11-10-phase-2-3-tracker.md#rules-in-force));
design docs number requirements `FR-n`; the parser [features list](../02-crates/parsers/features.md)
gives each feature a stable ID and a "Done when" sentence, which is a
requirement in all but name.

**Full use is not justified** for S changes whose need fits in one sentence,
and for bug fixes whose expected behavior is already stated somewhere (cite
that statement instead).

**Tailoring by size.**

| Size | Form |
|---|---|
| S | One sentence of need in the PR, citing the issue |
| M | A requirement list (`FR`, `NFR`, `C`) in the spec, EARS wording, priorities |
| H | As M, plus the constraints quoted verbatim from their source, validation by the need's owner when available, and a traceability matrix |

**Benefits.** Fewer misunderstandings; constraints survive; requirements
become test lists.

**Costs.** Writing and validating; keeping IDs stable when things change.

**Limitations.** Requirements describe intent; they are only as good as the
elicitation. They do not replace examples ([guide](example-driven.md)) when a
rule is hard to state in words.

**Frequent mistakes.**
- Solutions written as requirements ("add a column `x`").
- Compound requirements ("shall index and resolve and report").
- Words without a test: "fast", "robust", "user-friendly", "as needed".
- Requirements that restate an existing rule from `AGENTS.md`; cite it as a
  constraint instead.
- Silent renumbering.

## 3. Process

| Step | Input | Activity | Who | Output |
|---|---|---|---|---|
| 1. Collect | Issue, messages, linked ADRs, code | Read the sources; check current behavior with MCP tools and the checklists | Contributor | Notes, current-behavior facts |
| 2. Elicit | Notes | Ask "what problem does this solve for whom?"; list questions | Contributor, maintainer | Need statement, questions |
| 3. Classify | Need | Split into `FR`, `NFR`, `C`; quote constraints verbatim | Contributor | Draft list |
| 4. Write | Draft | One requirement per line, EARS pattern, ID, priority, source | Contributor | Requirement list |
| 5. Analyze | List | Check each for singular, unambiguous, verifiable, feasible; find conflicts and gaps | Contributor | Revised list, issues |
| 6. Validate | Revised list | The need's owner confirms or corrects, when available; otherwise record "not validated yet" and continue | Need's owner | List with its validation status |
| 7. Trace | Validated list | Link each to spec sections, `AC-n`, tests, checklist IDs | Contributor | Traceability matrix |
| 8. Manage | Changes | New IDs for new requirements; "withdrawn" or "changed on <date>" for old ones | Contributor | Current list |

**Quality checks for each requirement** (step 5). These are the
characteristics usually cited for good requirements; they match the intent
of ISO/IEC/IEEE 29148, which was not read for this guide.

| Check | Question |
|---|---|
| Necessary | Does removing it leave the need unmet? |
| Singular | Does it state one thing? |
| Unambiguous | Could two readers test it differently? |
| Verifiable | Can a test or a measurement decide it? |
| Feasible | Can it be built within the constraints (parser contract, no schema change, …)? |
| Traceable | Does it cite its source? |

**Decision points.**
- A requirement implies a cross-cutting change (`LanguageParser`, schema,
  published MCP signature): mark it, open the issue first **[Repo]**.
- A requirement cannot be made verifiable: ask the maintainer for a number or
  an example, or downgrade it to a note.
- Two requirements conflict: list both, ask; never pick silently.

**Changes.** A changed requirement keeps its ID with a dated change note; a
new need gets a new ID. Then update the spec, `AC-n`, tests, in that order.

**Unexpected findings.** When current behavior already satisfies a
requirement, record that with the evidence (tool output, test name) and mark
it "already met".

**Agents.** An agent may collect, write and analyze. It quotes the user's
constraints exactly, in their original language if that is how they were
given, and does not mark the list validated.

## 4. Artifacts

| Artifact | Required | Purpose |
|---|---|---|
| Need statement | Required | One paragraph: problem, who has it, why now |
| Requirement list | M, H | The numbered requirements |
| Open questions | Required while any exist | What blocks validation |
| Traceability matrix | H; optional for M | Requirement → spec → `AC-n` → test → checklist ID |

**Template: requirement list** (in the spec, or its own section of the
design doc).

```markdown
## Need
<problem, for whom, why now; source #N>

## Requirements
Validated by <who> on YYYY-MM-DD | not validated yet.

| ID | Requirement (EARS) | Kind | Priority | Source | Status |
|---|---|---|---|---|---|
| FR-1 | When <trigger>, the <component> shall <response>. | functional | must | #N | open / met / withdrawn |
| NFR-1 | The <component> shall <measurable quality>. | non-functional | should | #N | |
| C-1 | "<verbatim constraint>" | constraint | must | AGENTS.md / message of <date> | |

## Open questions
- <question> (blocks FR-n)

## Traceability
| Req | Spec | AC | Test | Checklist |
|---|---|---|---|---|
```

Field purpose: *Kind* separates what from how well from imposed rules;
*Priority* (must / should / could) lets scope shrink without renegotiating
everything; *Source* keeps each line traceable; *Status* shows what is met.
The `FR-n` / `NFR-n` prefixes match the repository's design docs.

## 5. Applied example

**Illustrative example.** The requirement list below is *(invented)*. The
gap is real: the framework table in
[CONTRIBUTING](../../CONTRIBUTING.md#frameworklibrary-coverage-beyond-the-language-table)
lists Svelte as "Not yet audited … Triage before implementing". The Vue and
Astro rows, the `renders` relation and the parser contract are real.

**Collect.** The table row; the Vue row (script blocks at the file's own
lines, component tags as `renders`, `lang="ts"` respected); the
[parser contract](../02-crates/parsers/overview.md); the library
[template](../06-templates/library-module-template.md). Current behavior
checked with `get_indexing_status` on a sample project: `.svelte` files are
not indexed *(invented observation for this example)*.

**Need.** Agents working on Svelte apps get no symbols from `.svelte` files,
so `find_references` and `find_dead_code` are wrong for code used only from
components.

**Requirements.**

| ID | Requirement (EARS) | Kind | Priority | Source |
|---|---|---|---|---|
| FR-1 | The JS/TS parser shall index each `<script>` block of a `.svelte` file at the file's own line numbers. | functional | must | need |
| FR-2 | Where a `<script>` block declares `lang="ts"`, the JS/TS parser shall parse it as TypeScript. | functional | must | Vue parity |
| FR-3 | When a `.svelte` template contains a tag whose name starts with an upper-case letter, the parser shall record a `renders` relation from the file's module to that name. | functional | should | Vue parity |
| FR-4 | While `<root>/package.json` declares `@sveltejs/kit`, files named `+page.svelte` shall be reported as possible entry points. | functional | could | need |
| FR-5 | If a script block has a syntax error, then the parser shall return `ParseError::Syntax`. | functional | must | parser contract |
| NFR-1 | The change shall add no symbol kind, relation kind, schema column or MCP parameter. | non-functional | must | scope |
| C-1 | "Never executes or evaluates input" | constraint | must | [parser contract](../02-crates/parsers/overview.md) |
| C-2 | "Update the framework coverage and corpus records when behavior changes." | constraint | must | [AGENTS.md](../../AGENTS.md#libraries-and-frameworks) |

**Analysis.**
- FR-3 first read "component tags": ambiguous (Svelte 5 also has
  `<svelte:component>`). Rewritten with the upper-case rule; the special
  element became an open question.
- FR-4 depends on the entry-point evidence of
  [ADR-027](../01-architecture/adrs/027-possible-entry-points.md); feasible
  without a schema change, so NFR-1 holds.
- "Fast enough" was proposed and rejected as unverifiable; no performance
  requirement, since the existing `mct-eval` gate (latency budget and token
  cost per case) applies.

**Open questions.** Is `<svelte:component this={X}>` a `renders` of `X`?
Should `{#each}` blocks' expressions count as references?

**Validation.** The maintainer accepts FR-1, FR-2, FR-5, NFR-1 as must;
defers FR-4 to a follow-up issue (status "withdrawn from this change,
moved to #M").

**Traceability.** FR-1 → spec §Design → AC-1 → corpus scenario `svelte-shop/`
→ feature rows for the JS/TS column in
[by-feature.md](../02-crates/parsers/checklists/by-feature.md).

## 6. Pseudocode

Illustrative pseudocode of turning a need into validated requirements.

```text
PROCEDURE requirements_from(sources)
  facts ← current_behavior(sources) USING mct MCP tools, checklists
  need ← elicit(sources)                              # problem, who, why now
  IF need unclear THEN ASK maintainer "what problem does this solve?"

  draft ← []
  FOR EACH statement IN split_into_singular(need, sources)
    kind ← classify(statement)                        # functional | non-functional | constraint
    IF kind = constraint
      text ← verbatim(statement.source)               # never paraphrase constraints
    ELSE
      text ← ears(statement)                          # pick ubiquitous | while | when | where | if-then
    draft.add(Req(id = next_free(kind), text, kind, priority = ask_or_guess, source))

  FOR EACH r IN draft
    IF already_met(r, facts) THEN r.status ← "met"; record evidence
    IF not verifiable(r)
      ASK for a number or an example; IF none THEN demote r TO note
    IF implies_cross_cutting(r) THEN flag r; plan issue_first
    FOR EACH other IN draft
      IF conflicts(r, other) THEN add question(r, other)

  FOR EACH q IN questions WHERE q blocks what is built
    answer ← ASK owner_of_need q                      # keep working on the rest
    apply answer                                      # keep IDs; mark withdrawn, never renumber
  draft.status ← "validated by <who>, <date>" IF it happened ELSE "not validated yet"
  RETURN draft, traceability_matrix(draft)
```

For the example: FR-3 was rewritten by the ambiguity check, the performance
statement was demoted, FR-4 was withdrawn by validation with its ID kept.

## 7. Verification and quality

**Criteria.**
- Each requirement passes the six checks.
- Constraints are verbatim and sourced.
- The list states its validation status truthfully (who and when, or "not
  validated yet").
- Each must requirement traces to at least one `AC-n` and test.

**Evidence and limits.** A validated list shows agreement on intent. The
traceability matrix shows coverage of the list; it cannot show that the list
is complete.

**Common failures.**

| Failure | Signal |
|---|---|
| Solution as requirement | The text names a function, table or column |
| Untestable wording | "fast", "robust", "where possible", "etc." |
| Lost constraint | A rule from the issue does not appear anywhere in the list |
| Renumbering | A PR changes the meaning of an existing ID |

### Checklist

- [ ] Need statement written and sourced
- [ ] Current behavior checked before writing requirements
- [ ] One requirement per row, EARS pattern, ID, kind, priority, source
- [ ] Constraints quoted verbatim
- [ ] Open questions listed; validation status recorded
- [ ] Each must requirement traced to an `AC-n` and a test

## 8. Relation to other methodologies

- First step for **[SDD](sdd.md)** and **[ATDD](atdd.md)**: the spec links
  the list, each `AC-n` cites an `FR-n`.
- **[DDD](domain-driven-design.md)** supplies the nouns; a requirement that
  needs an undefined term triggers a glossary entry.
- **[Example-driven](example-driven.md)**: when a requirement is hard to
  state, an example table states it; the requirement then cites the table.
- **[Risk-driven](risk-driven.md)**: risks often become non-functional
  requirements or constraints (for example "a reindex error leaves the
  previous catalog", from ADR-052 D3).
- Conflict: requirements want completeness up front; TDD discovers details
  late. Keep requirements at the need level and let TDD's test list hold the
  details.
