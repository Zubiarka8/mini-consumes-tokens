# Examples: <what is added>

<!-- Concrete inputs and what the index must hold afterwards. Each row becomes
     a test, or points to the corpus file that holds it. Mark rows that are
     not taken from a real file as (illustrative). Keep the sections that
     apply and delete the others. -->

Spec: [spec.md](spec.md)

## Positive examples

<!-- "Expected index content" is what the change produces: symbols (kind,
     name, parent) and relations (kind, from → to, evidence) for a parser;
     dependencies (name, version as written) for a manifest; candidates,
     notes or fields for an analysis. -->

| # | Input (file and snippet) | Expected index content | Requirement | Test |
|---|---|---|---|---|
| 1 | `src/app.ext`: `<snippet>` | `function main`; `calls main → helper (path)` | LS-xx / FR-n | `tests/parse.rs::name` |

## Negative examples

<!-- Inputs that must not produce something: an unresolvable target that
     stays ambiguous, a similar form without framework evidence, a link that
     is not an import, data that stays data, a file the reader must skip. -->

| # | Input | Must not produce | Why | Test |
|---|---|---|---|---|
| 1 | `<snippet>` | `calls x → y` | target not provable (LS-10) | |

## Malformed input

<!-- A language parser returns `ParseError::Syntax` (corpus `malformed/`).
     A manifest format module returns no dependencies and never panics. -->

| # | Input | Expected | Test |
|---|---|---|---|
| 1 | `tests/corpus/malformed/<file>` | `ParseError::Syntax` | `corpus.rs` |

## Not modeled, asserted as current behavior

<!-- A limit by design, asserted with a `Known limit:` comment that points to
     the module doc. Never assert a bug as correct. -->

| # | Input | Current output | Module doc |
|---|---|---|---|
