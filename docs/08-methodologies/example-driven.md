# Example-driven development

Part of the [methodology guides](README.md). Selection: [selection guide](selection-guide.md).

## 1. Definition and objective

Example-driven development states required behavior through concrete,
representative examples (inputs with their expected outputs), agrees them
before implementation, and turns them into tests. It is closely related to
*Specification by Example*: Fowler notes that "examples are usually much
easier to come up with" than pre- and postconditions **[Fact, Fowler-SbE]**.
*Example Mapping* is a short discovery technique for finding the examples:
the story on a yellow card, each rule on a blue card, examples under each rule
on green cards, and unanswered questions on red cards **[Fact, ExampleMapping]**.

**Core concepts.**
- *Key example*: the smallest example that shows a rule; one per rule plus
  its edges.
- *Example table*: rows of input → expected output; each row is a test.
- *Counter-example*: a case where the rule must *not* apply. These catch
  over-eager implementations.
- *Golden example*: a larger, realistic input whose full expected output is
  recorded (in this repository, the corpus `expected.snap`).
- *Questions as output*: a rule with a red card is not ready.

**What it solves.** Rules that read clearly but are implemented differently;
parser behavior that cannot be described without showing code; regressions
on realistic input.

**Expected results.** An agreed example table per rule, a test per row, and
for parsers a corpus scenario that exercises the rules on realistic code.

**Not to be confused with:**
- *BDD* ([guide](bdd.md)): BDD's scenarios are examples written as
  Given/When/Then in shared language. Example-driven development does not
  require that form; for parsers, a table of code snippet → expected symbols
  and relations is clearer.
- *Snapshot testing alone*: a snapshot records whatever the code produces.
  An example is agreed *before* the code; a snapshot diff must be reviewed
  line by line against the examples.
- *Property-based testing* ([guide](property-based.md)): examples are chosen;
  properties hold for generated inputs. They complement each other.

## 2. Applicability

**Use it** for parser and framework behavior, manifest and path-catalog
formats, resolution rules, and any tool output that is best shown. **[Repo]**
The repository already works this way: every `mct-lang-*` crate has a corpus
of realistic code and an `expected.snap`
([CONTRIBUTING](../../CONTRIBUTING.md#language-corpus-testscorpus)); library
modules hold focused regressions
([library module template](../06-templates/library-module-template.md));
`mct-eval` runs a fixed suite of example queries over the `omni-app` fixture.

**Full use is not justified** when one sentence and one test state the rule,
or for behavior with no meaningful input variety.

**Tailoring by size.**

| Size | Form |
|---|---|
| S | Three to five rows inside the test file's doc comment, one test per row |
| M | Example map (rules, examples, counter-examples, questions) in the spec; focused tests; a corpus scenario for parser work |
| H | As M, plus examples for degraded and adversarial inputs; share the table for review before code when the rows encode a product decision |

**Benefits.** Precise agreement; tests come for free; reviewers check rows
instead of prose.

**Costs.** Finding good examples; maintaining realistic fixtures (the corpus
has size and ownership rules).

**Limitations.** Only the chosen examples are covered. Golden snapshots can
hide bugs if blessed without review.

**Frequent mistakes.**
- Only happy-path examples; no counter-examples.
- Examples that claim relations MCT does not extract. **[Repo]** Forbidden:
  "Don't claim relations MCT does not extract."
- Copied or generated third-party code as a fixture. **[Repo]** Forbidden in
  the corpus.
- Blessing `expected.snap` without reading the diff.

## 3. Process

| Step | Input | Activity | Who | Output |
|---|---|---|---|---|
| 1. Story | Requirement | Write the behavior in one line (yellow card) | Contributor | Story |
| 2. Rules | Story | List the rules it follows (blue cards) | Contributor, maintainer | Rule list |
| 3. Examples | Rules | Under each rule: a key example, its edges and at least one counter-example (green) | Contributor | Example map |
| 4. Questions | Map | Anything not yet answered becomes a question (red). Answer questions of fact from the language spec, the tool or the code; send product decisions to the maintainer | Contributor | Answered or open questions |
| 5. Decide readiness | Map | Many reds or many rules: split or ask; few reds: proceed | Contributor, maintainer | Go / split / ask |
| 6. Table | Map | Turn each example into a row: input, expected output, rule | Contributor | Example table |
| 7. Tests | Table | One focused test per row; red first ([TDD](tdd.md)) | Contributor | Failing tests |
| 8. Implement | Tests | TDD until all rows pass | Contributor | Green tests |
| 9. Golden example | Rules | For parsers: a corpus scenario using the rules in realistic code; `corpus-report.sh <lang> --bless`; review every `expected.snap` line | Contributor, reviewer | Corpus scenario, reviewed snapshot |

**Decision points.**
- A rule with no example: ask whether it is real.
- An example nobody can decide: red card; implement the rest, or stop if the
  question blocks a must requirement.
- A snapshot diff line no row explains: either a missing row or a bug; never
  bless it unexplained.

**Changes.** A changed rule changes its rows first, then the tests, then the
code. A new edge found in review becomes a new row.

**Unexpected results.** If the grammar rejects valid code in an example,
**[Repo]** keep it out of `project/`, reproduce with `parse-probe.sh`, and
record it as an upstream rejection, not a parser bug.

**Agents.** An agent may build the whole map. It answers red cards that are
questions of fact with cited evidence and sends product decisions to the
maintainer, writes fixtures as owned application code with
named dependency versions, and never blesses a snapshot without listing the
diff lines it explains.

## 4. Artifacts

| Artifact | Required | Purpose |
|---|---|---|
| Example map | M, H | Rules, examples, counter-examples, questions |
| Example table | Recommended | A concrete specification; executable only when connected to automated tests |
| Focused tests | Recommended | Cover the relevant examples; parameterized tests can cover multiple rows |
| Corpus scenario | Parser and framework work | Realistic, golden coverage |
| Reviewed snapshot diff | When `expected.snap` changes | Evidence that each change is intended |

**Template: example map and table.**

```markdown
### Example map: <story>
Story: <one line>

Rule R1: <rule>
- Example: <input> → <expected>
- Edge: <input> → <expected>
- Counter-example: <input> → <rule does not apply: expected>
Rule R2: ...
Questions:
- <question> (blocks R<n>)

### Example table
| # | Rule | Input (minimal) | Expected | Test |
|---|---|---|---|---|
| 1 | R1 | `<code or path>` | <symbols, relations, format, message> | `<file>::<test>` |
```

Field purpose: *Counter-example* guards against over-matching; *Rule* on each
row keeps rows traceable to rules; *Input (minimal)* keeps rows readable,
leaving realism to the corpus; *Test* closes the loop.

## 5. Applied example

**Illustrative example.** The rows, test names and scenario name are
*(invented)*. The gap is real: Lodash support treats `_.f(…)` as external when
`_` comes from `lodash`, and "per-method packages (`lodash.debounce`)" are
listed as not modeled
([CONTRIBUTING](../../CONTRIBUTING.md#frameworklibrary-coverage-beyond-the-language-table)).

**Story.** A call to a function imported from a Lodash per-method package is
an external call, not a call to a same-named project function.

**Example map.**

```markdown
Rule R1: a binding imported from a per-method package is external
- Example: import debounce from 'lodash.debounce'; debounce(save, 200)
  → call to debounce is external
- Edge: const throttle = require('lodash.throttle'); throttle(f) → external
- Counter-example: import { debounce } from './utils'; debounce(f)
  → call resolves as today (project candidates)

Rule R2: a declared dependency alone binds nothing
- Counter-example: package.json lists lodash.debounce, file defines its own
  function debounce and calls it → project call, unchanged

Questions:
- Red: the file imports debounce from 'lodash.debounce' and also declares a
  local function debounce later in the file. Which wins? (blocks R1 edge)
```

**Readiness.** Two rules, one red card. It is a question of fact, not a
product decision, so the language answers it: a function declaration with the
same name as an import in the same module scope is an early error. Node
v24.12.0 `node --check` on that two-line module reports
`SyntaxError: Identifier 'debounce' has already been declared`, and the same
for a `const … = require(…)` binding redeclared as a function. Tree-sitter
still produces a tree for such a file, so the parser's behavior stays as
today. The red card becomes row 5. A declaration in a *nested* scope shadows
the import instead; that is a separate row if the story needs it.

**Example table.**

| # | Rule | Input (minimal) | Expected | Test *(invented)* |
|---|---|---|---|---|
| 1 | R1 | `import debounce from 'lodash.debounce'; debounce(a)` | external call `debounce` | `per_method_default_import_is_external` |
| 2 | R1 | `const t = require('lodash.throttle'); t(a)` | external call `t` | `per_method_require_is_external` |
| 3 | R1 counter | `import { debounce } from './utils'; debounce(a)` | unchanged: project candidates | `relative_import_stays_project` |
| 4 | R2 counter | local `function debounce(){}` and `debounce()`, manifest lists `lodash.debounce` | unchanged: project call | `manifest_alone_binds_nothing` |
| 5 | R1 edge | import plus a local redeclaration | unchanged (scope error case) | `redeclared_binding_keeps_today_behavior` |

**Tests and code.** Tests go in the crate's library module place,
`crates/mct-lang-js-ts/src/libraries/<name>/` (find the existing Lodash tests
with `find_tests` first; when this guide was written the index had no
`libraries/lodash/mod.rs`); rows 3-5
pass before the change and are kept as guards; rows 1-2 go red, then green.

**Golden example.** A corpus scenario *(invented name)* `lodash-forms/` in
the JS/TS corpus: an app module that debounces form saves and throttles a
scroll handler, header comment naming `lodash.debounce@4.0.8` *(version as
example; use the version actually declared)*. `corpus-report.sh js-ts --bless
--update-progress`; every new `expected.snap` line is explained by a row.

**Docs.** The Lodash row of the framework table moves "per-method packages"
from "Not modeled" to the supported text, in the same PR.

## 6. Pseudocode

Illustrative pseudocode of example mapping and its conversion to tests.

```text
PROCEDURE example_driven(story)
  map ← { story, rules: [], questions: [] }
  FOR EACH rule IN rules_of(story)
    rule.examples ← [key_example(rule)] ∪ edges(rule)
    rule.examples.add(counter_example(rule))         # mandatory
    IF rule.examples has none THEN add question("is this rule real?")
    FOR EACH e IN rule.examples WHERE expected(e) is unknown
      map.questions.add(red_card(e))
    map.rules.add(rule)

  IF count(map.rules) > 4 OR count(map.questions) > 3
    RETURN "split the story OR resolve questions first"
  FOR EACH q IN map.questions WHERE q blocks a must rule
    answer ← evidence(q) IF q is a question of fact ELSE ASK maintainer q
    convert q TO example WITH answer

  table ← rows(map)                                   # input, expected, rule
  FOR EACH row IN table
    t ← focused_test(row)
    IF run(t) passes
      IF row is counter_example OR unchanged behavior THEN mark "guard"
      ELSE RAISE "row expects nothing new"
  tdd UNTIL all rows pass

  IF story is parser or framework behavior
    write corpus scenario USING the rules in owned, realistic code
    diff ← corpus_report(lang, bless = true)
    FOR EACH line IN diff
      IF no row explains line
        RAISE "unexplained snapshot change"          # missing row OR bug
  RETURN table, reviewed diff
```

For the example: two rules, one red card converted to row 5, rows 3-5 marked
guards, every snapshot line explained by rows 1-2.

## 7. Verification and quality

**Criteria.**
- Each rule has a key example and a counter-example.
- Each row has a test; each new-behavior row was red first.
- Each `expected.snap` change is explained by a row or a documented limit.
- Corpus fixtures follow the corpus rules (owned code, named versions, size).

**Evidence and limits.** The table and tests prove the chosen examples. The
corpus shows behavior on one realistic project. Neither proves rules for
inputs nobody listed; add [property-based tests](property-based.md) for that.

**Common failures.**

| Failure | Signal |
|---|---|
| No counter-examples | Every row expects the new behavior |
| Over-claiming fixtures | Header comment claims a relation the snapshot lacks |
| Blind bless | Large snapshot diff, PR text has no explanation |
| Example drift | Table in the spec and tests disagree |

### Checklist

- [ ] Rules listed; each has a key example, edges, a counter-example
- [ ] Red cards answered or listed as blocking
- [ ] One test per row; guards marked
- [ ] Corpus scenario follows the corpus rules (parser work)
- [ ] Every snapshot diff line explained
- [ ] Coverage tables and checklists updated in the same PR

## 8. Relation to other methodologies

- **[BDD](bdd.md)**: scenarios are examples in Given/When/Then form; an
  Outline's `Examples` table is this guide's table.
- **[Requirements](requirements-driven.md)**: a rule hard to state in words
  is stated by its table; the requirement cites it.
- **[TDD](tdd.md)**: each row is one test list item.
- **[Property-based](property-based.md)**: after the examples pass, a
  property generalizes them; a shrunk failing input becomes a new row.
- **[Documentation-driven](documentation-driven.md)**: key examples are the
  best examples for docs; reuse them.
- Conflict: realistic corpus code vs. minimal rows. Keep both: rows for
  precision, corpus for realism. Do not pad the corpus to cover rows.
