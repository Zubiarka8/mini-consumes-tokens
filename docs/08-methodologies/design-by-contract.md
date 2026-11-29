# Design by Contract (DbC)

Part of the [methodology guides](README.md). Selection: [selection guide](selection-guide.md).

## 1. Definition and objective

Design by Contract treats each routine as a contract between a caller and a
supplier. Bertrand Meyer introduced it with Eiffel **[Meyer-DbC, not read]**.
The three elements, in their usual form:

| Element | Who must ensure it | Meaning |
|---|---|---|
| **Precondition** | The caller | What must hold before the call. If it does not, the supplier owes nothing. |
| **Postcondition** | The supplier | What holds after a call whose precondition held. |
| **Invariant** | The type or module | What holds for every value of a type (or every state of a store) between calls. |

Each side has obligations and benefits: the caller's obligation (the
precondition) is the supplier's benefit, and the supplier's obligation (the
postcondition) is the caller's benefit.

**How it maps to Rust and this repository.**
- *Types* express preconditions that the compiler checks: a `&RootedPaths`
  instead of a `&str` path, an enum instead of a string state.
- *`Result` and `Option`* express postconditions with failure: "returns
  `Ok(ParsedFile)` or `Err(ParseError::Syntax)`, never panics".
- *Doc sections* `# Errors`, `# Panics`, and a short "Guarantees" paragraph
  state what types cannot.
- *Runtime checks*: `debug_assert!` is "only enabled in non optimized builds
  by default" **[Fact, Rust-debug-assert]**, so it suits internal invariants
  in development and tests. On paths that process repository content,
  **[Repo]** "No `unwrap()` or `panic!`" ([AGENTS.md](../../AGENTS.md#code-style)):
  a broken precondition on hostile input is an error value, never a panic.
- *Tool contracts*: each MCP tool has a `PRE`, `POST` and `EFFECTS` line in
  `crates/mct-mcp-server/src/tools.ttc` **[Repo]**
  ([CONTRIBUTING](../../CONTRIBUTING.md#adding-a-new-mcp-tool-and-the-ttc-description-format)).
  `EFFECTS` sets the read-only annotations, `batch` refuses tools not marked
  read-only, and the server rejects an empty successful response as a
  contract violation.
- *The parser contract* is a module-level contract every `mct-lang-*` crate
  follows: pure AST walk, no panics, `ParseError::Syntax` on syntax errors,
  recursion bounded by `MAX_TRAVERSAL_DEPTH` (256)
  ([parser contract](../02-crates/parsers/overview.md)).

**What it solves.** Callers relying on behavior nobody promised; suppliers
defending against everything; silent contract changes that break agents.

**Expected results.** Public functions, traits and tools whose guarantees are
written down, enforced by types where possible, by error values on hostile
input, by `debug_assert!` for internal invariants, and tested.

**Not to be confused with:**
- *Defensive programming*: it checks everything everywhere. DbC assigns each
  check to one side; on hostile input this repository still validates, but as
  part of the stated contract (the precondition is "any bytes").
- *Input validation*: validation is one way to implement a weak precondition.
- *API design* in general: DbC is the part that states guarantees, not the
  shape of the API.

## 2. Applicability

**Use it** when a function, trait or MCP tool has callers in other modules
or crates, when a published contract changes, when a type carries a rule
(canonical paths, review identity), and when a store or format has
invariants across writes.

**Full use is not justified** for private helpers with one caller in the same
module, test helpers, and code where the type already says everything.

**Tailoring by size.**

| Size | Form |
|---|---|
| S | Keep the existing contract; add an error-path test if the change touches it |
| M | Write `# Errors` / Guarantees on each new public item; TTC `PRE`/`POST`/`EFFECTS` for a new tool; tests for each postcondition |
| H | As M, plus invariants of stored formats written in the ADR, property tests that check them ([guide](property-based.md)), and an issue before changing any published contract |

**Benefits.** Clear blame when something breaks; fewer redundant checks;
contracts double as docs and as property-test oracles **[Fact, Wayne-PBT]**.

**Costs.** Writing contracts; keeping them true.

**Limitations.** Rust has no built-in contract language; most contracts are
prose plus tests. A doc comment is not checked by the compiler.

**Frequent mistakes.**
- A precondition on hostile input enforced with `assert!` or `expect` (a
  panic path the CI Clippy flags forbid).
- `debug_assert!` used as the only guard for something that matters in
  release builds.
- Postconditions that restate the signature ("returns a `Vec`").
- Strengthening a precondition or weakening a postcondition of a published
  tool without an issue.

## 3. Process

| Step | Input | Activity | Who | Output |
|---|---|---|---|---|
| 1. Find the callers | The item | `find_callers`, `impact_analysis` (MCP), and for tools, the clients | Contributor | Caller list |
| 2. Write the contract | Callers' needs | Preconditions, postconditions, invariants, effects; mark which are new | Contributor | Contract text |
| 3. Choose enforcement | Contract | Type, `Result`, `debug_assert!`, test, or doc only | Contributor | Enforcement table |
| 4. Check compatibility | Old and new contract | Precondition may only weaken, postcondition may only strengthen; otherwise it is a breaking change | Contributor | Compatible / breaking |
| 5. Decide breaking changes | Breaking change | Issue first; maintainer decides | Maintainer | Decision |
| 6. Test the contract | Contract | Error-path tests for each precondition, assertions for each postcondition, property tests for invariants | Contributor | Tests |
| 7. Document | Contract | Doc comment, TTC lines, protocol spec | Contributor | Docs |

**Enforcement choice.**

| Kind of condition | Enforce with |
|---|---|
| Expressible as a type | A type (newtype, enum, `&RootedPaths`) |
| On repository content or client input | A checked branch returning an error value or a clear message |
| Internal invariant, cheap to check | `debug_assert!` plus a test |
| Expensive or global invariant (store, index) | A test or property test; documented in the ADR |
| Effects (reads, writes) | TTC `EFFECTS`; tests that a read-only tool writes nothing |

**Decision points.** A contract change is breaking when an old caller could
fail. For a published MCP tool or the `LanguageParser` trait that needs an
issue first **[Repo]**.

**Changes and surprises.** If a caller relies on behavior outside the stated
contract, either add it to the contract (and test it) or tell the caller;
never leave it implicit. If a postcondition test fails on real data, the
contract or the code is wrong: decide which with the maintainer for published
contracts.

**Agents.** An agent writes contracts for new items and tests them. It does
not change an existing published contract without the issue and the
maintainer's decision.

## 4. Artifacts

| Artifact | Required | Purpose |
|---|---|---|
| Doc comment with `# Errors` and Guarantees | New public items (M, H) | The contract for Rust callers |
| TTC `PRE` / `POST` / `EFFECTS` | Every MCP tool (existing rule) | The contract for agents and the server |
| Invariant list | Types and stores with rules (H) | Written in the module doc or the ADR |
| Contract tests | Required | Executable form of each clause |
| Compatibility note | When a contract changes | Compatible or breaking, and why |

**Template: Rust contract** (doc comment).

```rust
/// <one line: what it does>.
///
/// Requires: <precondition the caller ensures, if a type cannot express it>.
///
/// Guarantees:
/// - <postcondition on success>
/// - <invariant preserved>
///
/// # Errors
/// - `<ErrorVariant>` when <condition>; never panics on <input class>.
```

**Template: contract table** (spec or ADR, for H).

```markdown
| Clause | Kind | Text | Enforced by | Test |
|---|---|---|---|---|
| P1 | pre | ... | type / Result / debug_assert / doc | path::name |
| Q1 | post | ... | | |
| I1 | invariant | ... | | |
| E1 | effects | read / write: <what> | TTC EFFECTS | |
```

Field purpose: *Kind* tells whose obligation it is; *Enforced by* makes doc-only
clauses visible; *Test* links each clause to proof.

## 5. Applied example

**Illustrative example.** The type `CatalogPath` and its functions are
*(invented)*. The canonical path rule, the `files` / `path_catalog` identity
and the never-panic rule are real
([ADR-052](../01-architecture/adrs/052-path-catalog.md) D1,
[parser contract](../02-crates/parsers/overview.md)).

**Need.** ADR-052 D1 says the catalog key is "the same canonical,
`/`-separated, root-relative path as `files.relative_path`", so a parsed file
has one identity in both tables. A refactor wants one type to carry that rule
instead of `String` everywhere.

**Callers.** `impact_analysis` on the functions that build catalog keys lists
the walker, the watcher path updates and the `find_files` query.

**Contract.**

| Clause | Kind | Text | Enforced by | Test |
|---|---|---|---|---|
| P1 | pre | Input is any path the walker or watcher reports, including hostile names | none needed: total function | `rejects_escape_without_panic` |
| Q1 | post | `Ok(p)`: `p` is root-relative, `/`-separated, has no `.` or `..` component, no leading `/` | `Result` + constructor | `normalizes_separators`, `strips_dot_components` |
| Q2 | post | `Err(OutsideRoot)` when the path escapes the root | `Result` | `rejects_escape_without_panic` |
| I1 | invariant | Every `CatalogPath` value satisfies Q1 | private field, one constructor, `debug_assert!` in `as_str` | property: `round_trip_is_identity` |
| Q3 | post | The spelling (case) is kept | test | `keeps_spelling` |

**Rust form** (illustrative).

```rust
/// A canonical, root-relative catalog key, identical to `files.relative_path`.
///
/// Guarantees:
/// - `/`-separated, no `.` or `..` component, no leading `/`;
/// - the original spelling is kept (matching is case-insensitive elsewhere).
pub struct CatalogPath(String);

impl CatalogPath {
    /// # Errors
    /// - `CatalogPathError::OutsideRoot` when `path` escapes `root`;
    ///   never panics, whatever the bytes of `path`.
    pub fn new(root: &RootedPaths, path: &Path) -> Result<Self, CatalogPathError> {
        // ...
    }
}
```

**Compatibility.** Internal type, no published signature changes: compatible.
The `find_files` tool's TTC `POST` line is unchanged, and the
`cli_mcp_parity.rs` test still proves CLI and MCP print the same page.

**Verification.** Contract tests written red against a stub constructor;
the property test feeds generated paths with `..`, `\`, empty segments and
unusual Unicode names and checks I1; `check.sh` green.

## 6. Pseudocode

Illustrative pseudocode for writing and checking a contract change.

```text
PROCEDURE contract_change(item, new_contract)
  old ← current_contract(item)                      # doc, TTC lines, tests
  callers ← find_callers(item, depth = 2) ∪ external_clients(item)

  FOR EACH clause IN new_contract
    clause.enforced_by ←
      IF expressible_as_type(clause)          THEN "type"
      ELSE IF on_untrusted_input(clause)      THEN "Result / message"
      ELSE IF cheap_internal(clause)          THEN "debug_assert + test"
      ELSE                                         "test or property test"
    IF clause.enforced_by = "panic" AND on_untrusted_input(clause)
      RAISE "panic path on repository content"     # forbidden

  breaking ← (new_contract.pre STRONGER THAN old.pre)
          OR (new_contract.post WEAKER THAN old.post)
          OR (new_contract.effects WIDER THAN old.effects)
  IF breaking AND item is published (MCP tool, LanguageParser)
    open issue; decision ← ASK maintainer
    IF decision ≠ approved THEN STOP

  FOR EACH clause IN new_contract
    IF clause.kind = pre        THEN test violation returns error, no panic
    IF clause.kind = post       THEN test holds on success paths
    IF clause.kind = invariant  THEN property_test(clause)
    IF clause.kind = effects    THEN test no writes for "read"

  update doc_comment(item), tools.ttc (IF tool), protocol spec (IF tool)
  RETURN compatibility_note(breaking, callers)
```

For the example: P1 is a total precondition, I1 is enforced by the private
field and a property test, `breaking` is false, nothing published changes.

## 7. Verification and quality

**Criteria.**
- Every new public item states its errors and guarantees.
- Every clause has an enforcement and a test, or is explicitly "doc only".
- No precondition on repository content is enforced by a panic.
- Changes to published contracts went through an issue.

**Evidence and limits.** Tests show the clauses hold on the inputs tried;
property tests widen that, fuzzing widens it further. Doc-only clauses have
no evidence.

**Common failures.**

| Failure | Signal |
|---|---|
| Hidden precondition | A caller-side check repeated in several callers |
| Panic as contract | `assert!` / `expect` on a path over repository content. The CI Clippy flags deny `unwrap`, `expect` and `panic!`; `assert!` is not among them, so review must catch it |
| Drift between TTC and code | `POST` says "returns X" and a test shows otherwise |
| Silent break | A published tool rejects input it used to accept, no issue |

### Checklist

- [ ] Callers listed with `find_callers` / `impact_analysis`
- [ ] Pre, post, invariants and effects written
- [ ] Enforcement chosen per clause; no panic on hostile input
- [ ] Compatibility decided; issue opened if breaking and published
- [ ] One test per clause; property test for invariants (H)
- [ ] Doc comment, TTC lines and protocol spec updated

## 8. Relation to other methodologies

- **[TDD](tdd.md)**: each clause is a test list item; preconditions give the
  error-path tests.
- **[Property-based](property-based.md)**: invariants and postconditions are
  the properties.
- **[DDD](domain-driven-design.md)**: value objects are where invariants
  live; `CatalogPath` above is one.
- **[Documentation-driven](documentation-driven.md)**: TTC lines and doc
  comments are both contract and documentation; write them first.
- **[Risk-driven](risk-driven.md)**: stored-format invariants are a common
  mitigation for data-loss risks.
- Conflict: DbC would let a supplier skip checks the caller owes; on hostile
  input this repository requires the supplier to check anyway. Resolve by
  stating the precondition as "any input" and the failure as an error value.
