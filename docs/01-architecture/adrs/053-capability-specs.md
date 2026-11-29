# ADR-053: Capability specs and change specs in `specs/`

## Status
Proposed (2026-11-29).

## Context
- Adding a language, a library or a framework repeats the same requirements every time: one parser per extension, a parse that never runs input, no panics, records in the parser checklists, a not-modeled list. They are spread over AGENTS.md, CONTRIBUTING.md, the templates in `docs/06-templates/`, `docs/01-architecture/library-support.md` and several ADRs. A contributor or agent has to collect them again for each addition.
- The [methodology guides](../../08-methodologies/README.md#where-artifacts-live) put one spec per change in `docs/design/` and said they add no new directories. A design doc per addition would copy the shared requirements each time, and copies drift.
- Parsers differ: code languages and markup languages have different feature sets ([features.md](../../02-crates/parsers/features.md)), manifests are routed by file name in `mct-index`, and some files mix several categories (`.vue`, `.astro`, `project.godot`).

## Decision
- **D1** A new top-level `specs/` directory holds two kinds of spec. Capability specs (`specs/capabilities/<capability>/`) hold the requirements every addition of that kind meets, each with a stable ID, a source and a check. They are kept current (spec-anchored). Change specs (`specs/changes/<capability>/YYYY-MM-DD-<slug>/`) hold what one addition decides, cite capability IDs and never copy them (spec-first).
- **D2** Language support is split by category: programming language, markup and style language, other format, and mixed formats as a section of the common spec. A change applies every category its files contain.
- **D3** A capability spec links to the existing home of each kind of information (checklists, coverage tables, ADRs, the MCP protocol spec) and never keeps its own copy. When they disagree, the home wins and the spec is fixed.
- **D4** Specs for other changes stay in `docs/design/` and plans stay in `docs/plans/`. A change spec in `specs/changes/` keeps its own `plan.md` and `tasks.md`.
- **D5** Requirement ID prefixes: `LS`, `LSX`, `LSP`, `LSM`, `LSO`, `LIB`, `LIBF`, `DC`. Inside a change spec the existing IDs (`FR-n`, `AC-n`, `R-n`, feature IDs) stay as they are.

## Consequences
- An addition starts from a short list of IDs to meet instead of five documents to reread. A missed requirement shows up as an ID that is neither applied nor marked not applicable.
- Two places hold specs. The rule in D4 decides which one; the methodology guides point to both.
- The capability specs describe `main` on 2026-11-29 and add no new mandatory rule. A requirement marked **[Rec]** is a recommendation until AGENTS.md or CONTRIBUTING.md adopts it.
- The specs drift if a PR changes behavior without updating them. The status line and the "home wins" rule limit the damage. `scripts/check-specs.py` checks links, anchors, requirement IDs, `INDEX.md` rows and change folders; it cannot tell whether a requirement still matches the code ([checks](../../../specs/README.md#checks)).

## Alternatives rejected
- One design doc per addition in `docs/design/`: repeats the shared requirements in every doc.
- Requirements inside CONTRIBUTING.md: it would grow past what a contributor reads before a first PR, and the category split does not fit its checklist.
- A `SPEC.md` and `tasks/` at the root, as the generic skills default to: no place for the shared requirements, and a second format next to `docs/design/`.

## Verification
Links in `specs/` were checked with a local link check when the directory was added. `python3 scripts/check-specs.py` now repeats that check and the structural ones; run on the commit that added this directory (`2b8fe290`), it reports the link from `tasks.md` to an omitted `plan.md` that the dry run below found by hand, and three more links of the same kind. No change spec exists yet. The first language or library addition that uses the templates is the test of D1 and D2.

On 2026-11-29 the templates were walked through once with an illustrative M change (reading `Directory.Packages.props` for C#), kept outside the repository and not planned work. It found a link from `tasks.md` to an omitted `plan.md`, an examples table that only fit parser output, parser-only fields marked required, and a requirement range that hid IDs from a search. The templates were changed for each. Citing every applicable ID showed six that the dry run had neither applied nor marked not applicable, which is the check D1 relies on. A real change is still the test of D1 and D2.
