# Change: <what is added>

<!-- Copy this folder's templates into specs/changes/<capability>/YYYY-MM-DD-<slug>/.
     Fields marked * are required. Delete the comments when you fill it in.
     Cite capability requirements by ID; never copy their text. -->

Date:* YYYY-MM-DD
Status:* Draft | Reviewed by <who> on <date> | Implemented in #PR | Partly: <what> | Withdrawn: <why>
Capability:* language-support | library-support | code-analysis/<name>
Inputs:* #issue, related ADRs, prior change specs

## Assumptions*

1. <assumption> (how it was checked, or "not checked yet")

## Objective*

<What becomes possible, for whom, and why. Three sentences at most.>

## Classification*

<!-- Language support: the category of the language and of each section of a
     mixed format. Library support: the responsibility changed and the kind of
     module (test-only pin, production extraction, namespace object). -->

| Part | Category or kind | Requirement file |
|---|---|---|
| <the language, or a section such as `<script setup>`> | <programming / markup / other format / mixed> | <link> |

## Capability requirements applied*

<!-- Every ID of the capability and category files that applies. An ID left
     out needs a reason, so a reviewer can tell a choice from an omission. -->

| ID | How this change meets it | Verify |
|---|---|---|
| LS-01 | <extensions claimed; checked that no other parser owns them> | <test or command> |

Not applicable: <ID> (<reason>), …

## Specific requirements

<!-- Requirements that hold only for this addition. FR-n functional, NFR-n
     non-functional. A requirement every future addition needs goes into the
     capability spec instead, in the same PR. -->

- FR-1 <statement>
- NFR-1 <statement with a number>

## Feature status*

<!-- One line per feature ID of the category (features.md), with the status
     the checklists will record: done, partial (which forms), not done, not
     applicable (why). -->

| Feature | Status after the change | Note |
|---|---|---|
| FN01 | done | |

## Examples*

See [examples.md](examples.md).

## Decisions

<!-- Choices made and the alternatives rejected. A decision expensive to
     reverse also gets an ADR in docs/01-architecture/adrs/. -->

- D1 <decision>. Alternatives: <…>. Why: <…>.

## Known limits*

<!-- What the change does not model, with the reason. The same list goes into
     the coverage record. Upstream grammar rejections are kept apart from bugs. -->

- Not modeled: <construct> (<reason>)
- Upstream rejection: <construct> (<repro>, <upstream issue>)

## Dead-code consequences*

<!-- Which uses become relations, which conventions become hints or join
     points, which false candidates remain (DC-03, DC-05, DC-06). -->

## Boundaries*

- Always: <rules this change follows>
- Ask first: <decisions that need the maintainer; cross-cutting changes need an issue>
- Never: <out of scope or forbidden>

## Success criteria*

- AC-1 <observable statement> (verify: <test path::name or command>)

## Records to update*

- [ ] Parser checklists by feature and by language, totals, `check-parser-checklists.py`
- [ ] <README language table, internal/checklist.md, CONTRIBUTING framework table, library-support.md, by-library checklist, corpus progress>
- [ ] `specs/INDEX.md` change row

## Commands*

```sh
scripts/unix/check.sh -p <crate>
```

## Open questions*

- <question> (blocks AC-n) | None
