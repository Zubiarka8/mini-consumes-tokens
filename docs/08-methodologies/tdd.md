# Test-Driven Development (TDD)

Part of the [methodology guides](README.md). Selection: [selection guide](selection-guide.md).

## 1. Definition and objective

TDD is a way of writing code in which a failing automated test comes before
the code that makes it pass. Kent Beck's current description has five steps
**[Fact, Beck-Canon]**: write a list of the test scenarios you want to cover;
turn exactly one item into a concrete, runnable test; change the code so that
test and every earlier test pass; optionally refactor; repeat until the list
is empty. Martin Fowler summarizes the same loop as test, make it work,
refactor both new and old code **[Fact, Fowler-TDD]**.

**The red-green-refactor cycle.**

| Phase | What you do | What must be true at the end |
|---|---|---|
| Red | Write one test for the next behavior on the test list | It compiles (or fails to compile only because the code is missing) and fails for the reason you expect |
| Green | Write the least code that makes it pass | This test and all earlier tests pass |
| Refactor (optional per cycle) | Improve names and structure of test and code | All tests still pass; no behavior changed |

**What it solves.** It stops "seems right" from counting as done, keeps each
step small enough to debug, and leaves a regression test behind for every
behavior. For a bug, it proves the bug exists before the fix and proves the
fix afterwards.

**Expected results.** A test per behavior on the list, code no larger than
the tests demand, and a design that is easy to call from a test (which in this
repository usually means pure functions over `&str` or `SourceFile`, with I/O
at the edges).

**Not to be confused with:**
- *Test-first in general*: writing all the tests up front, then all the code,
  is not TDD. TDD takes one test at a time and lets the next test be informed
  by the last one.
- *ATDD* ([guide](atdd.md)): ATDD starts from acceptance criteria agreed with
  whoever owns the need, tested at the boundary (CLI, MCP tool). TDD works below that,
  one unit behavior at a time. ATDD's outer test usually stays red while
  several TDD cycles run inside it.
- *BDD* ([guide](bdd.md)): BDD is about shared wording for behavior. A BDD
  scenario can be automated with TDD, but TDD does not require scenarios.

## 2. Applicability

**Use it** for behavior changes and bug fixes **[Rec]**. The repository rules
are narrower: **[Repo]** "A bug fix gets a test that fails without the fix"
([CONTRIBUTING](../../CONTRIBUTING.md#working-on-a-change)), and the phase 2-3
tracker, for the work it tracks, lists "TDD for every defect fix and parser
change" ([tracker](../plans/2026-11-10-phase-2-3-tracker.md#rules-in-force)).
Outside those rules, TDD is this guide's recommended default, not an
obligation; a test written after the code is still better than none, but it
is not TDD and must not be reported as such.

**Full use is not justified** for pure documentation, formatting, a dependency
bump with no code change, or generated bundles whose source has its own tests
(the dashboard bundles are checked by the `web-bundles` CI job). In those
cases the existing suite is the check.

**Tailoring by size.**

| Size | Form |
|---|---|
| S | A test list of one to three items written in your head or the PR; one cycle per item |
| M | Test list written in the plan or the spec; acceptance tests (ATDD) outside, TDD cycles inside |
| H | As M, plus property or fuzz tests for invariants ([guide](property-based.md)) and a reviewer who checks that each red was seen |

**Benefits.** Small debug steps; regression tests as a by-product; less code
written for imagined needs.

**Costs.** Time to write tests; tests that need updating when behavior
legitimately changes; discipline to stop at green.

**Limitations.** TDD proves only what you thought to test. It does not find
inputs nobody listed (use [property-based and fuzz](property-based.md)), does
not prove that the right thing was built (use [ATDD](atdd.md)), and says
nothing about performance (use [evaluation-driven](evaluation-driven.md)).

**Frequent mistakes.**
- A test that passes on its first run: it may not test what you think.
- A test that asserts the bug as the expected value. Forbidden here
  **[Repo]**: "Never assert the buggy output as if it were correct"
  ([CONTRIBUTING](../../CONTRIBUTING.md#language-corpus-testscorpus)).
- Writing several tests before any code, then a large change.
- Testing private helpers instead of the behavior a caller sees.
- Refactoring while red.

## 3. Process

| Step | Input | Activity | Who | Output |
|---|---|---|---|---|
| 1. List | Requirement, `AC-n`, bug report | Write the test list: behaviors and edge cases, in plain words | Contributor | Test list |
| 2. Pick | Test list | Choose the item that teaches the most with the least code | Contributor | One item |
| 3. Red | One item | Write the test; run the focused command; read the failure | Contributor | Failing test, failure message |
| 4. Green | Failing test | Least code to pass; run focused tests | Contributor | Passing tests |
| 5. Refactor | Green tests | Rename, extract, remove duplication; run tests after each step | Contributor | Cleaner code, still green |
| 6. Update list | New knowledge | Add items you discovered; cross off the done one | Contributor | Updated list |
| 7. Repeat | List | Steps 2-6 until the list is empty | Contributor | |
| 8. Verify | All tests | `scripts/unix/check.sh` (fmt, tests, CI Clippy, `mct-eval`) | Contributor | Green summary for the PR |
| 9. Review | PR | Check that every behavior has a test and that tests fail without the change | Reviewer | Approval or comments |

**Commands [Repo]** (from [AGENTS.md](../../AGENTS.md#commands)):

```sh
cargo test -p mct-index compound_suffix     # focused: one crate, tests matching a name
cargo test -p mct-index                     # one crate
scripts/unix/check.sh -p mct-index          # crate-level gate with a short summary
scripts/unix/check.sh                       # before the PR
```

**Where tests go [Repo].** Unit tests in an inline `mod tests` next to the
code; black-box tests in `crates/<crate>/tests/*.rs`; parser tests in
`crates/mct-lang-<name>/tests/parse.rs` and the corpus. A test file that uses
`unwrap`/`expect`/`panic` carries its own
`#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]` (see the
Commands section of [AGENTS.md](../../AGENTS.md#commands)).

**Decision points.**
- *Red fails for the wrong reason* (typo, missing fixture): fix the test until
  it fails for the reason you predicted. Only then go green.
- *Red passes immediately*: the behavior already exists or the test is wrong.
  Check with `find_tests` and the code; either delete the item or fix the test.
- *Green needs a large change*: the item was too big. Revert to red, split the
  item, pick a smaller one.
- *Refactor breaks a test*: revert the refactor step; take a smaller one.

**Finish when** the test list is empty, `check.sh` is green, and each test
was seen failing before its code existed.

### Bug fixes: prove it first

1. Reproduce outside the tests (the CLI, the MCP tool, `parse-probe.sh`).
2. Write the smallest test that fails for the reported reason. Name it after
   the correct behavior, not after the bug.
3. Fix. The test goes green. Review any changed existing expectations and
   explain changes that reflect corrected behavior or changed requirements.
4. If the bug is too large to fix in this PR, keep the test with
   `#[ignore = "#NN: what is wrong"]` asserting the correct behavior
   **[Repo]** ([CONTRIBUTING](../../CONTRIBUTING.md#language-corpus-testscorpus)).

### Refactoring and characterization tests

A refactor needs tests that pin current behavior before any change. Where
they are missing, write **characterization tests**: tests that "document your
system's actual behavior, not check for the behavior you wish your system had"
**[Fact, Feathers-CT]**. In this repository:

- Use `find_tests` and `impact_analysis` (MCP) to find existing coverage.
- For parsers, the corpus `expected.snap` already characterizes extraction;
  run `scripts/unix/corpus-report.sh <lang>` before and after.
- If a characterization test reveals a bug, do not fix it in the refactor.
  Mark it `#[ignore = "#NN: …"]` with the correct expectation, or record it as
  a follow-up, and keep the refactor behavior-neutral.

**Requirement changes mid-cycle.** Stop at the next green. Update the
requirement or `AC-n` first, then the test list, then continue. A test whose
expected value changes because a requirement or incorrect expectation changed is fine; record why in
the PR. A test changed to match an implementation is not.

**Unexpected results.** A test that fails on another OS, or only in CI, is
evidence, not noise: reproduce with `scripts/unix/ci-failures.sh`, then treat
it as a bug fix.

**Agents.** An agent may run the whole loop. It reports the red it saw (the
failure message) for each item in its summary, never claims a red it did not
run, and explains in the PR any existing test it deletes or ignores **[Rec]**.

## 4. Artifacts

| Artifact | Required | Purpose |
|---|---|---|
| Test list | Required (may live in the PR for S) | Makes scope visible; the loop ends when it is empty |
| Failing test per item | Required | The proof that the behavior was missing |
| Red evidence | Required for bug fixes; recommended otherwise | The failure message, quoted in the PR or the commit |
| Passing suite | Required | `check.sh` summary via `pr-body.sh` |
| Refactor notes | Optional | Why a structure changed, when it is not obvious |

**Template: test list** (paste into the PR, plan or spec).

```markdown
### Test list: <behavior>
Source: AC-n / FR-n / #N
- [ ] <happy path in one sentence>
- [ ] <edge case: empty input, boundary, case variation>
- [ ] <error path: what is returned instead of a panic>
- [ ] <regression: the reported bug, named after the correct behavior>
Discovered while working:
- [ ] <item added during the loop>
```

Fields: *Source* links the list to the requirement it proves (traceability);
the four seed items remind you of the categories most often forgotten; the
*Discovered* section shows how the list grew. The list replaces neither the
`AC-n` (owned by [ATDD](atdd.md)) nor the example tables (owned by
[example-driven](example-driven.md)); link them instead of copying them.

## 5. Applied example

**Illustrative example.** The bug, the test names and the function name
`classify_path` are *(invented)*. The path catalog, its ADR and the module
`crates/mct-index/src/catalog/formats.rs` are real.

**Need.** A user reports that `mct-cli files --format tar.gz` does not list
`backups/NIGHTLY.TAR.GZ`; the catalog shows it as `gz`.

**Is it a bug?** Yes. [ADR-052](../01-architecture/adrs/052-path-catalog.md) D2
says matching is case-insensitive and that compound suffixes (`tar.gz`) are
matched before their last part. A promise exists, so this is a bug fix (S).

**Test list.**

```markdown
### Test list: compound suffixes in any case
Source: ADR-052 D2, #N (invented)
- [ ] `a.tar.gz` is tar.gz (already true? check first)
- [ ] `A.TAR.GZ` is tar.gz (the report)
- [ ] `a.Tar.Gz` is tar.gz (mixed case)
- [ ] `a.gz` stays gz (the compound rule must not swallow single suffixes)
- [ ] the stored path keeps its spelling `NIGHTLY.TAR.GZ`
```

**Red.** One item: the report.

```rust
// Illustrative test; `classify_path` stands for the real entry point in
// crates/mct-index/src/catalog/classify.rs.
#[test]
fn compound_suffixes_match_in_any_case() {
    let format = classify_path("backups/NIGHTLY.TAR.GZ").map(|f| f.id);
    assert_eq!(format, Some("tar.gz"));
}
```

`cargo test -p mct-index compound_suffixes_match_in_any_case` fails with
`left: Some("gz") right: Some("tar.gz")`: the failure the report describes.
The first item (`a.tar.gz`) was run as well and passed, which confirms that
case, not the compound rule, is the problem.

**Green.** The invented cause: the compound lookup compares the raw name,
while the single-suffix lookup lower-cases it. The least change lower-cases
the name once before both lookups. The focused test and every earlier test
pass.

**Refactor.** Two call sites now lower-case the name; extract one
`normalized_name` step used by both. Tests stay green. The stored path keeps
its spelling, which the last list item proves.

**Verify.** `scripts/unix/check.sh -p mct-index`, then `scripts/unix/check.sh`.
The PR's traceability block: `Need: #N`, `Acceptance: AC-1 →
crates/mct-index/src/catalog/classify.rs::tests::compound_suffixes_match_in_any_case`.

## 6. Pseudocode

Illustrative pseudocode of the loop above.

```text
PROCEDURE tdd(test_list, crate)
  WHILE test_list has open items
    item ← pick(test_list, prefer = "smallest step that teaches most")

    # RED
    test ← write_test(item)
    result ← run("cargo test -p " + crate + " " + test.name)
    IF result = compile_error AND cause ≠ "code under test missing"
      fix test; CONTINUE at RED
    IF result = pass
      IF behavior already exists THEN mark item done; CONTINUE
      ELSE RAISE "test does not exercise item"      # rewrite the test
    IF result.failure_reason ≠ item.expected_reason
      fix test; CONTINUE at RED
    record red_evidence(item, result.message)

    # GREEN
    REPEAT
      change code by the least amount
      result ← run focused tests
    UNTIL result = all pass OR change grows past "one small step"
    IF not all pass
      revert code; split item INTO smaller items; CONTINUE

    # REFACTOR
    FOR EACH smell IN [duplication, unclear name, long function]
      apply one refactoring
      IF run focused tests ≠ all pass THEN revert that refactoring

    mark item done; add discovered items TO test_list

  IF run("scripts/unix/check.sh") ≠ green
    treat each failure as a new test_list item OR report it
  RETURN red_evidence, green summary
```

For the example: `test_list` holds the five items, `crate` is `mct-index`,
the second item hits `RED` with reason "case", and the refactor step extracts
`normalized_name`.

## 7. Verification and quality

**Criteria.**
- Every behavior in the PR has a test that fails without the change.
- Bug fixes include a reproduction test named after the correct behavior.
- No existing expectation changed except where a requirement or an incorrect
  expectation changed, and the PR says which.
- `check.sh` is green, including the CI Clippy flags.

**Evidence and its limits.** The `check.sh` summary proves the suite passes
now; it does not prove each test was red first. Red evidence (quoted failure
messages), a test-first commit or a reviewer reproducing the failure on the
base can provide evidence; none alone establishes every step of the process.
Coverage is not tracked in this repository; do not claim a coverage figure.

**Common failures and how to spot them.**

| Failure | Signal |
|---|---|
| Test written after the code | No red evidence; the test passes on a revert of the fix |
| Over-mocked test | It passes while the CLI or MCP output is wrong; prefer real `Index` instances over fakes |
| Assertion on internals | The test breaks on a pure rename |
| Snapshot used as a test | A large `expected.snap` diff accepted without line-by-line review |

### Checklist

- [ ] Test list written and linked to its source (`AC-n`, `FR-n`, `#N`)
- [ ] Each item seen red for the expected reason
- [ ] Least code to green; refactor done with tests green
- [ ] Bug fix: reproduction test fails without the fix
- [ ] No expectation edited to fit the implementation
- [ ] `scripts/unix/check.sh` green; failures that could not be fixed are reported

## 8. Relation to other methodologies

- **[ATDD](atdd.md)** supplies the outer test; TDD fills it from inside.
  Order: ATDD test red → TDD cycles → ATDD test green.
- **[BDD](bdd.md)** and **[example-driven](example-driven.md)** supply test
  list items. Each scenario or example row becomes one TDD item.
- **[Design by Contract](design-by-contract.md)**: preconditions become error
  path tests; postconditions become assertions.
- **[Property-based](property-based.md)**: after the example tests pass, a
  property test generalizes them. Keep the example tests: they document intent.
- **[SDD](sdd.md)**: the spec fixes behavior, TDD fixes design. Conflict
  arises when a spec dictates internal structure; keep the spec at the
  behavior level.
- **[Evaluation-driven](evaluation-driven.md)**: `mct-eval` runs inside
  `cargo test --workspace`, so a TDD change that degrades tool quality fails
  the suite. Refresh the baseline only for an intended change.
