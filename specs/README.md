# Specifications

Reusable requirements for the project's extension points, and one folder per
concrete addition that applies them. Written for people and for agents.
Why this directory exists, and how it relates to `docs/design/`, is in
[ADR-053](../docs/01-architecture/adrs/053-capability-specs.md).

## Two kinds of spec

| Kind | Where | Lifetime | Holds |
|---|---|---|---|
| Capability spec | `capabilities/<capability>/` | Kept and updated (spec-anchored, see [SDD](../docs/08-methodologies/sdd.md)) | Requirements every addition of that kind must meet, with an ID, a source and a check |
| Change spec | `changes/<capability>/YYYY-MM-DD-<slug>/` | Written before the work, closed with a status line (spec-first) | What one addition decides: the categories it applies, its examples, specific requirements, decisions, limits, plan, tasks and risks |

A change spec cites capability requirement IDs. It never copies their text.
When a change finds a requirement that every future addition needs, propose it
for the capability spec, in the same PR or a later one.

## Rules and recommendations

`specs/` adds no repository rule ([ADR-053](../docs/01-architecture/adrs/053-capability-specs.md)
is Proposed). It collects rules that already exist and adds recommendations.
The Source column of each requirement says which is which:

| Source names | Meaning |
|---|---|
| AGENTS.md or CONTRIBUTING.md | A repository rule. It applies whether or not a change spec exists |
| An ADR | A decision in force for the area that ADR covers |
| "Observed on `main`", a test, or ADR history | Current behavior or practice, written down so a change does not break it by accident |
| **[Rec]** | A recommendation of `specs/` that no repository rule states |

The change folder, its templates, the requirement IDs, the status line and the
[INDEX.md](INDEX.md) row are conventions of `specs/`, not repository rules. No
approval, review or file is required beyond what AGENTS.md and CONTRIBUTING.md
already require.

## Layout

```text
specs/
├── README.md                  this file
├── INDEX.md                   every spec, its ID prefix and its status
├── templates/                 copied into a change folder as needed
│   ├── spec.md
│   ├── examples.md
│   ├── plan.md
│   ├── tasks.md
│   └── risks.md
├── capabilities/
│   ├── language-support/
│   │   ├── spec.md                  common requirements and mixed formats
│   │   ├── programming-language.md  code languages (FN, TY, DA, RE, SE, QU, ST features)
│   │   ├── markup-language.md       markup and style languages (MK features)
│   │   └── other-format.md          manifests, project files, data resources
│   ├── library-support/
│   │   ├── spec.md                  manifests, library modules, coverage records
│   │   └── framework-support.md     conventions, entry points, routes, templates
│   └── code-analysis/
│       └── dead-code/
│           ├── spec.md
│           └── examples.md
└── changes/
    ├── language-support/
    ├── library-support/
    └── code-analysis/           created with the first analysis change
```

The language categories follow the two feature sets in
[features.md](../docs/02-crates/parsers/features.md) ("Code languages" and
"Markup and style languages") and the separate routing of non-source files in
`mct-index`. `other-format.md` is not called `other-language.md`, because those
files are not languages: a manifest or a scene file has no symbols of its own
until a parser or a manifest module gives it some.

## Adding a language, a library or an analysis change

1. Read [AGENTS.md](../AGENTS.md). It wins over everything here.
2. Open the capability spec (`capabilities/<capability>/spec.md`). For a
   language, also open the category file or files that apply. A mixed format
   needs more than one (see
   [Mixed formats](capabilities/language-support/spec.md#mixed-formats)).
3. Check the current coverage before choosing the work: the
   [parser checklists](../docs/02-crates/parsers/checklists/by-language.md),
   the [framework table](../CONTRIBUTING.md#frameworklibrary-coverage-beyond-the-language-table)
   and open PRs.
4. Create `changes/<capability>/YYYY-MM-DD-<slug>/` and copy `spec.md` into
   it, plus only the other templates the change needs (see [Sizes](#sizes)).
   List them on the `Files:` line of `spec.md`.
5. Fill in `spec.md` first: the capability requirements that apply, by ID; the
   specific requirements; examples; decisions; limits. Mark a field that does
   not apply `Not applicable: <reason>` instead of deleting it. Then the plan
   and tasks, if the change has them.
6. Implement with tests first ([TDD](../docs/08-methodologies/tdd.md)). Update
   the records the capability spec names (checklists, coverage tables) in the
   same PR.
7. Close the change spec: set its status line to `Implemented in #PR`,
   `Partly: <what>` or `Withdrawn: <why>`.

## Sizes

The [methodology guides](../docs/08-methodologies/README.md#sizes) define S, M
and H, and only say to *consider* a spec for M and H work. The table below is
**[Rec]**: what is usually worth writing, not a requirement.

| Size | Recommended change folder |
|---|---|
| S (one pattern, one or two files, a pinning test) | None. The PR description can name the requirement IDs it meets |
| M (a new library module, a new manifest format, a language feature group) | `spec.md`, with examples inline or in `examples.md`; `tasks.md` when there are more than three tasks |
| H (a new language crate, a new hook, a schema migration, a published MCP output change) | `spec.md` and `examples.md`, plus `plan.md`, `tasks.md` and `risks.md` as the work needs them |

Only one requirement in this table is a repository rule: the three
cross-cutting changes (trait, SQLite schema, published MCP signature) need an
issue first ([AGENTS.md](../AGENTS.md#cross-cutting-changes)).

How to combine files:

- `spec.md` is the only file every change folder has. The other templates link
  only to it, so a file you do not create leaves no broken link.
- `examples.md`, `plan.md`, `tasks.md` and `risks.md` can each be a section of
  `spec.md` (`## Examples`, `## Plan`, `## Tasks`, `## Risks`) when they are
  short.
- The `Files:` line of `spec.md` lists what the folder holds, so a reader knows
  what to open.

## Requirement IDs

| Prefix | Spec |
|---|---|
| `LS-nn` | [language support, common](capabilities/language-support/spec.md) |
| `LSX-nn` | [mixed formats](capabilities/language-support/spec.md#mixed-formats) |
| `LSP-nn` | [programming languages](capabilities/language-support/programming-language.md) |
| `LSM-nn` | [markup and style languages](capabilities/language-support/markup-language.md) |
| `LSO-nn` | [other formats](capabilities/language-support/other-format.md) |
| `LIB-nn` | [library support](capabilities/library-support/spec.md) |
| `LIBF-nn` | [framework support](capabilities/library-support/framework-support.md) |
| `DC-nn` | [dead code](capabilities/code-analysis/dead-code/spec.md) |

IDs are stable. Never renumber. A requirement that no longer holds stays with
`Withdrawn (YYYY-MM-DD): <why>` so links keep working. Inside a change spec,
use the repository's existing IDs: `FR-n`, `AC-n`, `R-n` and the parser feature
IDs (`FN01`, `MK03`, `LB02`), as the
[selection guide](../docs/08-methodologies/selection-guide.md#ids) lists them.

## What a spec does not hold

Each of these has one home already. A spec links to it.

| Information | Home |
|---|---|
| Project rules, commands, architecture | [AGENTS.md](../AGENTS.md), [CONTRIBUTING.md](../CONTRIBUTING.md) |
| Per-language feature status | [parser checklists](../docs/02-crates/parsers/checklists/by-language.md) |
| Framework and package coverage | [CONTRIBUTING framework table](../CONTRIBUTING.md#frameworklibrary-coverage-beyond-the-language-table), [library support](../docs/01-architecture/library-support.md), [by-library checklist](../docs/02-crates/parsers/checklists/by-library.md) |
| Decisions expensive to reverse | [ADRs](../docs/01-architecture/adrs/) |
| MCP tool contracts | [MCP protocol spec](../docs/01-architecture/mcp-protocol-spec.md), `crates/mct-mcp-server/src/tools.ttc` |
| Observed failures | [errors/REGISTRY.md](../errors/REGISTRY.md) |
| Code-level templates | [language crate base](../docs/06-templates/lang-crate-base.md), [library module template](../docs/06-templates/library-module-template.md) |

When a capability spec and one of these homes disagree, the home wins and the
spec is the one to fix.

## Checks

`python3 scripts/check-specs.py` checks only what the conventions in this
directory make unambiguous. It prints one `file:line: problem` line for each
failure and exits 1. Its tests are in `scripts/tests/test_check_specs.py`.

| Check | Convention it relies on |
|---|---|
| Every relative link and `#anchor` in `specs/**/*.md` resolves, with the exact case of each path component, and stays inside the repository. Links inside code blocks, inline code and HTML comments are not links | GitHub renders links that way |
| A requirement ID is defined once, as the first cell of a table row in a file under `capabilities/`, and in the file the [Requirement IDs](#requirement-ids) table names for its prefix. Every ID cited anywhere in `specs/`, comments included, is defined | [Requirement IDs](#requirement-ids) |
| `INDEX.md` links every file under `capabilities/` and every change folder | "Every spec in this directory" ([INDEX.md](INDEX.md)) |
| A change folder has a `spec.md` whose `Files:` line names exactly the `.md` files the folder holds. An optional file left out is fine as long as nothing links to it. A change folder is a `YYYY-MM-DD-<slug>/` folder, or a folder holding `.md` files other than `README.md`, under `changes/<capability>/`. The capability can be nested, as in `changes/code-analysis/dead-code/` | [Sizes](#sizes) |
| An optional template links only to `spec.md` | [Sizes](#sizes) |
| A change spec's `Status:` uses one of the forms on the template's status line, and its `INDEX.md` row shows the same state. For `Implemented in #PR` the row also shows the same PR number. The other forms take free text, which the row may shorten | [templates/spec.md](templates/spec.md) |

What it does not check, so a reviewer still does:

- whether a requirement is right, and whether its Source says what it claims;
- whether a test or command named in a Verify cell exists and checks the
  requirement;
- whether a capability spec still describes `main`, and its status line,
  which has no fixed vocabulary;
- IDs and links in files outside `specs/`, such as the methodology guides;
- anchors GitHub derives differently from the heading text (setext headings,
  emphasis written with underscores). The script approximates GitHub's rule.

It runs on its own, like `check-parser-checklists.py`, not in
`scripts/unix/check.sh` (the Rust gate, scoped by crate) or in CI. Adding it
to CI changes `.github/`, which the
[CI policy](../scripts/ci/ci_policy.toml) treats as its highest risk level,
so that is a separate decision. **[Rec]** Run it in a PR that touches
`specs/`, or renames a heading that `specs/` links to.

## For agents

- Read this file, then only the capability spec and category file the task
  needs. The category files are short so they fit next to the code.
- Explore `crates/` with the project's MCP tools or `mct-cli`, as AGENTS.md
  says, before writing a change spec.
- List the assumptions at the top of the change spec. Do not record a review
  that did not happen: the status stays `Draft` until someone reviews it.
- Write in English, like every file in the repository.
