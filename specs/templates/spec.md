# Change: <what is added>

<!-- Copy into specs/changes/<capability>/YYYY-MM-DD-<slug>/ with only the
     other templates the change needs (specs/README.md#sizes).
     Fields marked * apply to every change. A field marked "(when …)" applies
     only in that case: otherwise keep its heading and write one line,
     "Not applicable: <reason>", so a reviewer can tell a choice from an
     omission. Delete these comments when you fill it in.
     Cite capability requirements by ID; never copy their text. -->

Date:* YYYY-MM-DD
Status:* Draft | Reviewed by <who> on <date> | Implemented in #PR | Partly: <what> | Withdrawn: <why>
Capability:* language-support | library-support | code-analysis/<name>
Inputs:* #issue, related ADRs, prior change specs, or "none"
Files:* spec.md <!-- add each file this folder holds: examples.md, plan.md, tasks.md, risks.md. The other files link only to spec.md, so a file you do not create leaves no broken link. Plan, tasks or risks may be a section of this file instead. -->

## Assumptions*

1. <assumption> (how it was checked, or "not checked yet")

## Objective*

<What becomes possible, for whom, and why. Three sentences at most.>

## Classification*

<!-- Language support: the category of the language and of each section of a
     mixed format. Library support: the responsibility changed (declared
     packages, application source, library relationships) and the kind of
     module (manifest format module, test-only pin, production extraction,
     namespace object). Code analysis: the surface changed (MCP tool, CLI,
     dashboard). -->

| Part | Category, responsibility or surface | Requirement file |
|---|---|---|
| <the language, a section such as `<script setup>`, a manifest, a tool> | <programming / markup / other format / mixed; or the responsibility; or the surface> | <link> |

## Capability requirements applied*

<!-- Every ID of the capability and category files that applies. An ID left
     out needs a reason, so a reviewer can tell a choice from an omission.
     Write each ID in full, not as a range ("LIB-03, LIB-04", not
     "LIB-03 to LIB-04"), so a search for an ID finds it. -->

| ID | How this change meets it | Verify |
|---|---|---|
| LS-01 | <extensions claimed; checked that no other parser owns them> | <test or command> |

Not applicable: <ID> (<reason>), …

## Specific requirements

<!-- Requirements that hold only for this addition. FR-n functional, NFR-n
     non-functional. A requirement every future addition needs can be proposed
     for the capability spec, in this PR or a later one. -->

- FR-1 <statement>
- NFR-1 <statement with a number>

## Feature status (when the change moves a parser or library feature)

<!-- One line per feature ID that changes (features.md: FN…, MK…, ST…, LB…),
     with the status the checklists will record: done, partial (which forms),
     not done, not applicable (why). Changes that touch no parser or library
     feature, such as most analysis changes, write "Not applicable". -->

| Feature | Status after the change | Note |
|---|---|---|
| FN01 | done | |

## Examples*

<!-- A few rows can stay here as a table. More go in examples.md; then add it
     to the Files line and link it: [examples.md](examples.md). -->

## Decisions

<!-- Choices made and the alternatives rejected. A decision expensive to
     reverse also gets an ADR in docs/01-architecture/adrs/. -->

- D1 <decision>. Alternatives: <…>. Why: <…>.

## Known limits*

<!-- What the change does not model, with the reason. The same list goes into
     the coverage record. Upstream grammar rejections are kept apart from bugs. -->

- Not modeled: <construct> (<reason>)
- Upstream rejection: <construct> (<repro>, <upstream issue>)

## Dead-code consequences (when the change adds, removes or changes symbols, relations, entry-point hints, join points, the dependencies a manifest yields, or the evidence relations resolve with)

<!-- Which uses become relations, which conventions become hints or join
     points, which false candidates remain (DC-03, DC-05, DC-06).
     A manifest change can change the output without storing a symbol or a
     relation: a `possible_entry_point` note is shown only while the
     dependency its rule requires is in `dependencies` with a major not below
     `min_major` (an unreadable major keeps it), evaluated at read time
     (ADR-027, DC-06). Name the rules whose
     requirement reads that manifest file and say which notes appear or
     disappear, including for a malformed file (LSO-03). Project
     configuration stored as resolution evidence (LSO-08) can change where
     references resolve, and so which symbols are candidates (DC-02).
     Write "Not applicable: <reason>" only when none of these holds, for
     example a manifest file that no rule's requirement names. -->

## Boundaries*

- Always: <rules this change follows>
- Ask first: <decisions that need the maintainer; the three cross-cutting changes in AGENTS.md need an issue>
- Never: <out of scope or forbidden>

## Success criteria*

- AC-1 <observable statement> (verify: <test path::name or command>)

## Records to update*

<!-- Keep the lines that apply and delete the rest. The source says whether a
     line is a repository rule or a convention of specs/. -->

- [ ] Parser checklists by feature and by language, with totals; `python3 scripts/check-parser-checklists.py` (AGENTS.md, when a parser or tool feature is added)
- [ ] `README.md` language table and `internal/checklist.md` (AGENTS.md and CONTRIBUTING, for a new language)
- [ ] CONTRIBUTING framework table (CONTRIBUTING, for any framework behavior change)
- [ ] `docs/01-architecture/library-support.md` and the by-library checklist (library support map, for a new format module or library pattern)
- [ ] `specs/INDEX.md` change row (specs/ convention)

## Commands*

```sh
scripts/unix/check.sh -p <crate>
```

## Open questions*

- <question> (blocks AC-n) | None
