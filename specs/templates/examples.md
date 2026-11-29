# Examples: <what is added>

<!-- Concrete inputs and what the index must hold afterwards. Each row becomes
     a test, or points to the corpus file that holds it. Mark rows that are
     not taken from a real file as (illustrative). -->

Spec: [spec.md](spec.md)

## Positive examples

| # | Input (file and snippet) | Expected symbols (kind, name, parent) | Expected relations (kind, from → to, evidence) | Requirement | Test |
|---|---|---|---|---|---|
| 1 | `src/app.ext`: `<snippet>` | `function main` | `calls main → helper (path)` | LS-xx / FR-n | `tests/parse.rs::name` |

## Negative examples

<!-- Inputs that must not produce something: an unresolvable target that
     stays ambiguous, a similar form without framework evidence, a link that
     is not an import, data that stays data. -->

| # | Input | Must not produce | Why | Test |
|---|---|---|---|---|
| 1 | `<snippet>` | `calls x → y` | target not provable (LS-10) | |

## Malformed input

| # | Input | Expected | Test |
|---|---|---|---|
| 1 | `tests/corpus/malformed/<file>` | `ParseError::Syntax` | `corpus.rs` |

## Not modeled, asserted as current behavior

<!-- A limit by design, asserted with a `Known limit:` comment that points to
     the module doc. Never assert a bug as correct. -->

| # | Input | Current output | Module doc |
|---|---|---|---|
