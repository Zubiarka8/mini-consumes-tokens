# Development methodologies: implementation plan

**Goal:** one guide per requested methodology, a selection guide that combines
them per task, and links from the existing entry points, so a person or an
agent can choose and apply a methodology without outside explanation.

**Location:** `docs/08-methodologies/` (the next free section of the docs
vault). Templates live inside each guide; the vault index, `AGENTS.md` and
`CONTRIBUTING.md` only link to them.

**Base:** branch `docs/development-methodologies`, stacked on
`docs/agents-md-rules` (PR #687), because that PR moves the agent rules into
`AGENTS.md`. Merge #687 first.

## Findings that shaped the plan

- Existing practices to reuse, not replace: design docs with `FR-n` IDs
  (`docs/design/`), ADRs with a Verification section, the issue-first rule for
  cross-cutting changes, the bug-fix-needs-a-failing-test rule, TTC
  `PRE`/`POST`/`EFFECTS` tool contracts, the parser contract, the language
  corpus and `expected.snap`, the `mct-eval` baseline gate, the parser
  checklists with stable feature IDs, `errors/REGISTRY.md`, fuzz smoke runs and
  the acceptance record for the dashboard.
- Gaps: no written rule for choosing between those practices, no spec
  template, no shared ID scheme across issue, design doc, ADR, tests and PR, no
  risk register format, and a glossary that misses terms the code uses
  (finding, review decision, fingerprint).
- Contradiction: the generic skills save specs and plans to `SPEC.md` and
  `tasks/`; this repository uses `docs/design/` and `docs/plans/`. The guides
  use the repository locations.

## Tasks

- [x] T1 Entry point `README.md`: conventions (evidence labels, roles, sizes),
  guide list, "not every methodology on every task".
- [x] T2 `selection-guide.md`: selection pseudocode, five integrated flows,
  traceability IDs, three dry runs on tasks of different size.
- [x] T3 Guides for SDD, TDD, BDD, ATDD and requirements-driven development.
- [x] T4 Guides for Design by Contract, example-driven, documentation-driven,
  risk-driven development and DDD.
- [x] T5 `additional-methodologies.md` plus the two incorporated guides
  (property-based and fuzz testing, evaluation-driven development).
- [x] T6 Links from `AGENTS.md`, `CONTRIBUTING.md`, `docs/00-system/00-index.md`.
- [x] T7 Verification: every guide has the eight sections, pseudocode and an
  example; every relative link resolves; no file outside the docs changed.

- [x] T8 Second audit: approvals and gates that no repository rule requires
  now say "record who reviewed it, or not reviewed yet" (rule in the
  overview); issue-first limited to the three cross-cutting changes; the
  merge rule attributed to the tracker, not AGENTS.md; source claims for
  fuzzing and nightly verified.

Acceptance for each guide: the eight sections in the same order (definition,
applicability, process, artifacts, example, pseudocode, verification,
relations), a repository-specific example with invented data marked, and
pseudocode marked as illustrative.

## Open questions for the maintainer

- Whether to adopt a committed check for the guide structure (today a one-off
  script run during review; see the selection guide's "Pending decisions").
- Whether to add `proptest` as a dev-dependency (the property-based guide works
  without it).
