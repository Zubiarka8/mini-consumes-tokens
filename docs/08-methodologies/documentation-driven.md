# Documentation-driven development

Part of the [methodology guides](README.md). Selection: [selection guide](selection-guide.md).

## 1. Definition and objective

Documentation-driven development writes the documentation a user or agent
will read *before* writing the code, and uses it as the first test of the
design. Its best-known form is Readme Driven Development: "Write your Readme
first" **[Fact, RDD-README]**. If the feature is awkward to explain, it is
usually awkward to use, and changing a paragraph is cheaper than changing
code.

**Core concepts.**
- *Doc first*: the user-facing text is drafted and reviewed before the code.
- *The right kind of doc*: Diátaxis identifies four needs and four forms,
  tutorials, how-to guides, reference and explanation **[Fact, Diataxis]**.
  Write the form the reader needs.
- *Docs as contract*: some documentation here is executable or checked. The
  MCP tool descriptions in `tools.ttc` are what clients receive and are tested
  against the live router; the [MCP protocol spec](../01-architecture/mcp-protocol-spec.md)
  is the authoritative tool list **[Repo]**.
- *Same-PR rule*: docs that describe behavior change with the behavior.
  **[Repo]** Parser features must be recorded in the checklists in the same PR,
  and framework coverage tables updated with the behavior
  ([AGENTS.md](../../AGENTS.md#contributor-workflow)).

**Who reads the docs here.** People (README, `docs/USAGE.md`, `docs/INSTALL.md`,
the website under `website/content/docs/`, CLI `--help`) and agents (tool
descriptions, `AGENTS.md`, `docs/07-agents/`). For agents, a tool description
is behavior: it decides whether the tool is called.

**What it solves.** Features that are hard to explain; docs written last and
wrong; agents misusing tools because descriptions drift.

**Expected results.** A reviewed doc draft before code, docs that match
behavior at merge, and checks that keep them matched where possible.

**Not to be confused with:**
- *SDD* ([guide](sdd.md)): a spec is for builders. DocDD writes for users and
  agents. A spec can hold the doc draft until the design settles.
- *ADRs*: an ADR explains a decision to future maintainers (Diátaxis
  "explanation"); it is not user documentation.
- *Generated API docs*: rustdoc output documents code for Rust callers; it does
  not replace user docs.

## 2. Applicability

**Use it** for new CLI subcommands or flags, new or changed MCP tools, new
formats or languages users can rely on, changes to defaults, and anything in
`USAGE.md`, `INSTALL.md`, the website or `AGENTS.md`.

**Full use is not justified** for internal refactors, bug fixes that restore
documented behavior, and test-only changes. The same-PR rule still applies if
any user-visible text changes.

**Tailoring by size.**

| Size | Form |
|---|---|
| S | Edit the affected doc line in the same PR; reviewer reads it first |
| M | Doc draft (help text, tool description, usage section) in the spec; reviewed before code; final doc in the PR |
| H | As M, plus a migration or upgrade note (for example `reinstall.sh --reindex` after a migration); the wording is reviewed with the PR |

**Benefits.** Design problems found in prose; docs ready at merge; one
vocabulary between docs, tool descriptions and tests.

**Costs.** Writing before the details are known; rewriting if the design
changes.

**Limitations.** A doc draft cannot reveal implementation problems. Prose
docs, unlike `tools.ttc`, are not tested here: drift is caught only by
review.

**Frequent mistakes.**
- Writing reference when the reader needs a how-to (or the reverse).
- Docs that promise more than the code does. **[Repo]** The library template
  warns that a folder or a test alone "does not enable framework support".
- Editing a pointer file (`CLAUDE.md`) instead of `AGENTS.md`.
- Adding JSON examples for project data, against the TOON rule.

## 3. Process

| Step | Input | Activity | Who | Output |
|---|---|---|---|---|
| 1. Find the readers | Requirement | Who reads what: user (CLI, USAGE), agent (tool description), contributor (CONTRIBUTING) | Contributor | Reader list |
| 2. Pick the forms | Reader list | Diátaxis form per reader; existing file to extend rather than a new one | Contributor | Doc plan |
| 3. Draft | Doc plan | Write the doc as if the feature existed; include an example of use | Contributor | Draft (in the spec for M, H) |
| 4. Review the draft | Draft | Can a reader use the feature from this alone? Is anything awkward to explain? A self-review is enough; share it earlier only when it raises a design question | Contributor, reviewer | Reviewed draft, design changes |
| 5. Derive tests | Draft | Each promise in the draft becomes a test or an acceptance criterion | Contributor | Test list items |
| 6. Implement | Tests | TDD ([guide](tdd.md)) | Contributor | Code |
| 7. Reconcile | Code, draft | Update the draft to final; check every example runs as written | Contributor | Final docs |
| 8. Verify | Docs | Catalog tests, `check-parser-checklists.py`, website build when touched, links | Contributor | Green checks |

**Checks that exist [Repo].**
- `tools.ttc` against the router: `ttc::tests::catalog_source_parses_and_covers_every_known_tool`
  and the `catalog.rs` integration test.
- Parser checklists: `python3 scripts/check-parser-checklists.py`.
- Website: the `Docs` workflow builds `website/` and checks exported links on
  PRs that touch it.
- New tools: `scripts/unix/new-tool-check.sh <tool>` lists places a tool still
  misses.

**Decision points.**
- The draft is hard to write: the design is unclear; go back to the spec.
- The draft needs a new term: add it to the glossary ([DDD](domain-driven-design.md)).
- The feature is partial: the doc says what is *not* modeled, as the framework
  table does.

**Changes.** A design change updates the draft first. A reviewer comparing
draft and code should find no surprise.

**Unexpected results.** An example in the draft that does not run as written
is a bug in the doc or in the code; decide which before merging.

**Agents.** An agent writes drafts in English, extends existing files instead
of creating new ones, keeps `AGENTS.md` short (long material goes to
`docs/07-agents/`), and runs every command example it writes or says it could
not.

## 4. Artifacts

| Artifact | Required | Purpose |
|---|---|---|
| Doc plan (reader → form → file) | M, H | Prevents a doc in the wrong place or form |
| Draft | M, H | The design test |
| Final docs | Required when behavior is user-visible | What readers use |
| Promise → test list | M, H | Each documented promise is checked |
| Upgrade note | H | What existing users must do |

**Template: doc plan and draft.**

```markdown
### Documentation plan
| Reader | Need | Diátaxis form | File (existing first) |
|---|---|---|---|
| CLI user | <task> | how-to | docs/USAGE.md §<section> |
| Agent | when to call it | reference | crates/mct-mcp-server/src/tools.ttc |
| Contributor | how to extend | how-to | CONTRIBUTING.md §<section> |

### Draft: <file> §<section>
<the text as it will appear, with one runnable example>

### Promises in the draft
| Promise | Verified by |
|---|---|
| "<sentence from the draft>" | <test or AC-n> |
```

Field purpose: *Reader* and *Need* choose the form; *File (existing first)*
reuses structure; *Promises* turn prose into tests so the doc cannot promise
what nothing checks.

## 5. Applied example

**Illustrative example.** Adding the bitmap font formats BDF and PCF to the
path catalog is *(invented)*; when this guide was written, neither `.bdf` nor
`.pcf` appeared in the registered formats table. The file
[path-catalog-formats.md](../02-crates/path-catalog-formats.md), its
"How to add a format" steps, the `font` category and the fixture test are
real.

**Readers and plan.**

| Reader | Need | Form | File |
|---|---|---|---|
| Agent or user filtering files | Find bitmap fonts with `find_files` / `mct-cli files` | reference | `path-catalog-formats.md`, Registered formats |
| Contributor | Know why `.pcf` is not ambiguous | explanation | same file, Doubtful files (only if needed) |

**Draft** (written before code):

```markdown
| `font` | `bdf` | `.bdf` |
| `font` | `pcf` | `.pcf` |
```

and, under "Doubtful files", nothing: writing the draft raised the question
"does `.pcf` have a second common meaning?". If it does, the format must go
to `CONFLICTING_SUFFIXES` with a signature resolver (step 2 of the doc), which
changes the design. The contributor checks the suffix's other uses, finds one
the team considers common *(invented finding)*, and the draft gains a
"Doubtful files" row: `.pcf` resolved by its signature bytes. The design
changed in prose, before any code.

**Promises → tests.**

| Promise | Verified by |
|---|---|
| `.bdf` is font `bdf` | expected row in `every_family_is_classified` with a tiny fixture |
| `.pcf` with the font signature is font `pcf` | fixture with real magic bytes; conflict test |
| `.pcf` without it is `ambiguous` with a note | fixture; conflict test |
| Existing rows are reclassified once | `CATALOG_RULES_VERSION` bumped (step 3) |

**Implementation and reconcile.** Steps 1-5 of "How to add a format", TDD per
promise, then the table regenerated (step 5 of that doc). The final doc
matches the draft plus the "Doubtful files" row.

**Verification.** `scripts/unix/check.sh -p mct-index`; the `find_files`
parity test unchanged and green; reviewer reads the doc diff before the code
diff.

## 6. Pseudocode

Illustrative pseudocode of doc-first work.

```text
PROCEDURE documentation_driven(change)
  readers ← readers_of(change)                        # user, agent, contributor
  plan ← []
  FOR EACH r IN readers
    form ← diataxis_form(r.need)                     # tutorial | how-to | reference | explanation
    file ← existing_file_for(form, r) OR ASK "new file justified?"
    plan.add(r, form, file)

  draft ← write_as_if_done(plan)                     # includes one runnable example
  FOR EACH paragraph IN draft
    IF hard_to_explain(paragraph)
      record design_question(paragraph)              # back to the spec
    IF uses_undefined_term(paragraph)
      RAISE "add glossary term first"

  self_review(draft)                                 # can a reader use it alone?
  IF a design question blocks the draft THEN ASK maintainer

  promises ← sentences_that_state_behavior(draft)
  FOR EACH p IN promises
    p.check ← test OR acceptance_criterion
    IF p.check = none THEN soften p OR add a test

  implement WITH tdd(promises)
  final ← reconcile(draft, behavior)
  FOR EACH example IN final.examples
    IF run(example) ≠ documented output
      RAISE "doc or code wrong"
  run existing doc checks: ttc catalog tests, check-parser-checklists.py,
      website build (IF website/ touched), link check
  RETURN final, promises
```

For the example: the "hard to explain" check produced the `.pcf` question,
four promises became four checks, the reference table is the final doc.

## 7. Verification and quality

**Criteria.**
- For M and H, the draft predates the code and was at least self-reviewed.
- Every behavioral sentence in the final doc has a check or is explicitly a
  limit.
- Every command example was run, or the PR says it was not.
- Docs, tool descriptions and tests use the same terms.

**Evidence and limits.** The TTC and checklist checks prove those artifacts
agree with code. Prose docs have no automated check here; review is the only
evidence.

**Common failures.**

| Failure | Signal |
|---|---|
| Doc-last | Doc diff only in the final commit, no draft |
| Over-promising | A doc sentence with no test, or "supported" for a partial feature |
| Wrong place | A new file duplicating a section of an existing one |
| Unrun examples | Example output that the current binary does not produce |

### Checklist

- [ ] Readers and Diátaxis forms chosen; existing files extended
- [ ] Draft written before code and self-reviewed (M, H)
- [ ] Each promise mapped to a test or `AC-n`
- [ ] Examples run as written
- [ ] Checklists, coverage tables, tool descriptions updated in the same PR
- [ ] Doc checks green (catalog tests, checklist script, website build if touched)

## 8. Relation to other methodologies

- **[SDD](sdd.md)**: the draft lives in the spec until the design settles.
- **[BDD](bdd.md)**: scenario wording becomes doc wording.
- **[Design by Contract](design-by-contract.md)**: TTC `PRE`/`POST` and doc
  comments are contract and documentation at once.
- **[Example-driven](example-driven.md)**: key examples are the doc examples.
- **[ATDD](atdd.md)**: a doc promise can be an acceptance criterion (AC-4 in
  the ATDD example).
- Conflict: docs first vs. a design still moving. Keep drafts in the spec and
  publish to `USAGE.md` or the website only with the code.
