# Property-based and fuzz testing

Part of the [methodology guides](README.md). Selection: [selection guide](selection-guide.md).
Added beyond the original request; the reasons are in
[additional-methodologies.md](additional-methodologies.md).

## 1. Definition and objective

Property-based testing states a rule that must hold for *every* input in a
class and checks it against many generated inputs. Proptest, the main Rust
library, is "a property testing framework (i.e., the QuickCheck family)" that,
when it finds a failure, "automatically finds the minimal test case to
reproduce the problem" (shrinking) **[Fact, Proptest]**. Fuzzing feeds
arbitrary bytes to find crashes; `cargo-fuzz` "is itself not a fuzzer, but a
tool to invoke a fuzzer", libFuzzer **[Fact, CargoFuzz]**, which is "an
in-process, coverage-guided, evolutionary fuzzing engine" **[Fact, LibFuzzer]**.
Contracts make good properties: "your code doesn't violate any contracts"
counts as a property-test invariant **[Fact, Wayne-PBT]**.

**Core concepts.**
- *Property*: a statement true for all valid inputs (round trip, invariant,
  equivalence with a simpler model, "never panics").
- *Generator*: produces inputs of the right shape (paths, source snippets,
  store rows).
- *Shrinking*: reducing a failing input to a minimal one.
- *Seed corpus and crash corpus*: for fuzzing, the starting inputs and the
  saved crashing inputs.
- *Oracle*: how the test knows the answer (an invariant, a model, a round
  trip); no oracle, no property.

**Kinds of property that fit this repository.**

| Kind | Example here |
|---|---|
| Never panics | `parse()` on arbitrary bytes returns `Ok` or `Err(ParseError::Syntax)` |
| Invariant | Every relation lies inside its owner's range (a corpus report check) |
| Round trip | Write a review store, read it back: same decisions |
| Idempotence | Reindexing an unchanged tree writes nothing (ADR-052 D3) |
| Equivalence | Case-insensitive classification: `classify(upper(p))` = `classify(p)` |
| Uniqueness | Each suffix belongs to one format (an existing unit test over `FORMATS`) |

**What it solves.** Hand-picked examples miss the inputs that break parsers
and stores. This project parses arbitrary, possibly hostile repositories
**[Repo]** ([AGENTS.md](../../AGENTS.md#code-style)).

**Expected results.** A few strong properties per risky module, fuzz harnesses
for every parser, and every shrunk failure turned into an ordinary example
test.

**Not to be confused with:**
- *Example tests* ([guide](example-driven.md)): chosen inputs, exact outputs.
- *Fuzzing vs. property tests*: fuzzing searches for crashes with coverage
  feedback over long runs; property tests check stated rules on generated
  inputs inside `cargo test`.
- *Random testing without an oracle*: generating inputs and checking only
  "no crash" is fuzzing's job; a property test needs a stated rule.

## 2. Applicability

**Use it** for parsers and walkers, path normalization and classification,
stored formats (round trips), deduplication and resolution rules with clear
invariants, and anything an H risk register names under "hostile input".
**[Repo]** Every language crate has a `fuzz/` harness, and `fuzz-smoke` runs
it for 30 s per crate on Linux (every push to `main` and nightly) and macOS
(nightly), not on Windows ([CONTRIBUTING](../../CONTRIBUTING.md#continuous-integration)).

**Full use is not justified** for glue code, formatting of output, and
behavior whose only oracle is "what the maintainer expects" (use examples).

**Dependency decision.** The workspace has no property-testing library today
(no `proptest` in `Cargo.toml` or `Cargo.lock` when this guide was written).
Adding one is a new dev-dependency, which the maintainer decides **[Rec: ask
first]**. Until then, two dependency-free forms work:
1. *Exhaustive properties over a finite table*: loop over every entry
   (`FORMATS`, every `Kind`, every `State`) and check the rule. The existing
   test `each_suffix_belongs_to_one_format_and_never_to_a_conflict` is this
   form.
2. *Deterministic generated inputs*: a small seeded generator in the test
   (combinations of separators, case, dots, Unicode) that runs a few thousand
   cases. No shrinking; print the failing input.

**Tailoring by size.**

| Size | Form |
|---|---|
| S | Extend an existing table-driven property if the change touches one |
| M | One property per new invariant; existing fuzz harness kept building |
| H | Properties for every stored-format invariant and every hostile-input path; a longer local fuzz run; crashes added to the regression tests |

**Benefits.** Finds inputs nobody would write; documents invariants
executably.

**Costs.** Writing generators and oracles; slower tests; fuzz runs take
machine time.

**Limitations.** Properties are only as strong as their oracle; weak
properties ("returns something") give false comfort. The 30 s CI fuzz runs
are a smoke check, not a campaign.

**Frequent mistakes.**
- Properties that restate the implementation.
- Generators that never produce the hard cases (no `..`, no CRLF, no deep
  nesting).
- Keeping a found crash only in the fuzz corpus, without a regression test.

## 3. Process

| Step | Input | Activity | Who | Output |
|---|---|---|---|---|
| 1. Find invariants | Contracts, ADRs, risk register | List rules that hold for all inputs | Contributor | Property list |
| 2. Choose the oracle | Property list | Invariant, round trip, model, idempotence, or "never panics" | Contributor | Oracle per property |
| 3. Choose the form | Dependency decision | Finite table, seeded generator, proptest (if adopted), or fuzz | Contributor | Form per property |
| 4. Write generators | Form | Include the hard cases explicitly | Contributor | Generators |
| 5. Run | Tests | `cargo test`; for parsers, a local `cargo fuzz run` longer than CI's 30 s | Contributor | Failures or none |
| 6. Shrink and record | Failure | Minimal input; new example test that fails; fix with [TDD](tdd.md) | Contributor | Regression test, fix |
| 7. Keep | Green | Property tests stay in the suite; fuzz crash inputs saved | Contributor | Suite |

**Commands [Fact, CargoFuzz, LibFuzzer; Repo for layout].**

```sh
cd crates/mct-lang-lua/fuzz && cargo +nightly fuzz run parse_lua -- -max_total_time=300
cargo test -p mct-index property_      # run tests whose names start with property_
```

The `fuzz/` directory is a standalone workspace, kept out of the root
workspace **[Repo]**. `+nightly` is needed: the Rust Fuzz Book says
cargo-fuzz "requires the nightly compiler" **[Fact, CargoFuzz]**, and the
`fuzz-smoke` job in `.github/workflows/ci-nightly.yml` installs the `nightly`
toolchain **[Repo]**. `-max_total_time` is in seconds **[Fact, LibFuzzer]**.
The `property_` name prefix is a suggestion **[Rec]**, not an existing
convention.

**Decision points.**
- A failure shrinks to valid code the grammar rejects: an upstream rejection,
  recorded as in the corpus rules, not a parser bug.
- A fuzz crash in a dependency (tree-sitter grammar): record it in the error
  registry and the advisory process if it is a security issue.
- A property is slow: lower the case count in CI and run more locally; never
  delete the property silently.

**Agents.** An agent writes properties and generators, runs local fuzzing
when allowed, and reports the case count and duration it actually ran. It
asks before adding a dependency.

## 4. Artifacts

| Artifact | Required | Purpose |
|---|---|---|
| Property list with oracles | M, H | What is claimed for all inputs |
| Property tests | Required for listed properties | Executable invariants |
| Fuzz harness | Every parser (existing rule) | Crash search |
| Regression test per found failure | Required | Keeps the minimal case forever |
| Run note | H | Cases or fuzz time actually run |

**Template: property list.**

```markdown
| ID | Property (for all …) | Oracle | Form | Test | Hard cases in the generator |
|---|---|---|---|---|---|
| P-1 | for all paths p: classify(p) = classify(upper(p)) | equivalence | seeded generator | <file>::property_case_insensitive | compound suffixes, no suffix, dot files |
```

## 5. Applied example

**Illustrative example.** The properties' test names and the generator are
*(invented)*. The rules come from real documents: case-insensitive and
compound-suffix matching (ADR-052 D2), unchanged trees writing nothing
(ADR-052 D3), one format per suffix (an existing unit test in
`crates/mct-index/src/catalog/formats.rs`).

**Need.** After the bug fixed in the [TDD example](tdd.md#5-applied-example),
the maintainer wants the case rule to hold for every format, not just
`tar.gz`.

**Properties.**

| ID | Property | Oracle | Form |
|---|---|---|---|
| P-1 | For every format in `FORMATS` and every suffix it lists, a file named `x.<suffix>` in any letter case classifies as that format | equivalence with the table | finite table × case variants (no dependency) |
| P-2 | For generated names, `classify(name)` = `classify(upper(name))` | equivalence | seeded generator |
| P-3 | Reindexing an unchanged catalog fixture twice rewrites no row the second time | idempotence | integration test over the existing fixture directory |

**Generator for P-2** (illustrative): stems from `["a", "", ".hidden",
"name.with.dots"]`, suffixes from every registered suffix plus `["", "zz"]`,
case transforms `[lower, upper, title, alternating]`: a few thousand cases,
deterministic.

**Run.** P-1 passes. P-2 fails on `.hidden.TAR.GZ` *(invented failure)*: a
dot file with a compound suffix. Shrinking by hand gives `.TAR.GZ`, which
the classifier treats as a dot file named `TAR.GZ` without a suffix, while
`.tar.gz` gets `gz`. Neither matches the documented rule clearly, so the
contributor asks the maintainer which is right before fixing; the answer
becomes an example row and a TDD test.

**Verification.** Properties in the suite; the new example test named after
the agreed behavior; `check.sh` green; run note in the PR: "P-2: 4 096 cases".

## 6. Pseudocode

Illustrative pseudocode of the property loop, including shrinking by hand
when no library is used.

```text
PROCEDURE property_test(property, generator, cases)
  FOR i IN 1..cases
    input ← generator.next(seed = i)                 # deterministic
    IF not property.precondition(input) THEN CONTINUE
    result ← run(system, input)
    IF result = panic
      RAISE "contract violation: panic on input"    # parsers must never panic
    IF not property.oracle(input, result)
      minimal ← shrink(input, property)
      report(property.id, minimal, result)
      add example_test(minimal, expected = ASK IF unclear ELSE property.expected)
      RETURN failure
  RETURN pass(cases)

PROCEDURE shrink(input, property)
  REPEAT
    smaller ← first candidate IN simplifications(input)   # drop a char, a segment, lower case
                WHERE property still fails ON candidate
    IF smaller = none THEN RETURN input
    input ← smaller

PROCEDURE fuzz_parser(crate, minutes)
  run "cargo fuzz run parse_<lang>" FOR minutes
  FOR EACH crash IN artifacts
    reproduce WITH parse-probe.sh
    IF grammar rejects valid code THEN record upstream rejection
    ELSE add regression test; fix WITH tdd; IF security THEN follow SECURITY.md
```

For the example: P-2's generator produces `.hidden.TAR.GZ`, the oracle fails,
`shrink` reaches `.TAR.GZ`, and the expected value is asked, not guessed.

## 7. Verification and quality

**Criteria.**
- Each property names its oracle and its hard cases.
- Each found failure has a minimal example test.
- Fuzz harnesses build for every language crate (CI `fuzz-smoke` matrix lists
  them; a new crate must be added there, per CONTRIBUTING).
- Reported case counts and fuzz times are the ones actually run.

**Evidence and limits.** A passing property shows no counter-example among the
generated cases. The CI fuzz smoke shows a harness builds and survives 30 s,
not that the parser is crash-free.

**Common failures.**

| Failure | Signal |
|---|---|
| Tautology | The oracle calls the function under test |
| Soft generator | No generated case contains the documented hard cases |
| Lost crash | Fuzz artifact exists, no regression test |
| Inflated claim | "Fuzzed extensively" with no duration |

### Checklist

- [ ] Properties derived from contracts, ADRs or the risk register
- [ ] Oracle and hard cases named per property
- [ ] Dependency-free form used, or the dependency approved
- [ ] Every failure shrunk and added as an example test
- [ ] New language crate added to the `fuzz-smoke` matrix
- [ ] Case counts and fuzz durations reported as run

## 8. Relation to other methodologies

- **[Design by Contract](design-by-contract.md)** supplies the properties.
- **[Example-driven](example-driven.md)** and **[TDD](tdd.md)**: examples
  first; properties generalize; a shrunk failure becomes an example.
- **[Risk-driven](risk-driven.md)** selects this guide for hostile-input and
  stored-data risks.
- **[Evaluation-driven](evaluation-driven.md)**: neither measures quality of
  results; properties check correctness rules, evaluation measures ranking and
  cost.
- Conflict: a property that fails on an unclear case pushes toward guessing
  the rule. Ask; the rule belongs to the requirements, not to the generator.
