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
When a change finds a requirement that every future addition needs, it moves
that requirement into the capability spec in the same PR.

## Layout

```text
specs/
├── README.md                  this file
├── INDEX.md                   every spec, its ID prefix and its status
├── templates/                 copied into a change folder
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
    └── library-support/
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
4. Copy `templates/` into `changes/<capability>/YYYY-MM-DD-<slug>/`. Keep only
   the files the change's size needs (see [Sizes](#sizes)).
5. Fill in `spec.md` first: the capability requirements that apply, by ID; the
   specific requirements; examples; decisions; limits. Then `plan.md` and
   `tasks.md`.
6. Implement with tests first ([TDD](../docs/08-methodologies/tdd.md)). Update
   the records the capability spec names (checklists, coverage tables) in the
   same PR.
7. Close the change spec: set its status line to `Implemented in #PR`,
   `Partly: <what>` or `Withdrawn: <why>`.

## Sizes

The [methodology guides](../docs/08-methodologies/README.md#sizes) define S, M
and H. A change folder is worth writing for M and H work.

| Size | Change folder |
|---|---|
| S (one pattern, one or two files, a pinning test) | None. The PR description names the requirement IDs it meets |
| M (a new library module, a new manifest format, a language feature group) | `spec.md` and `examples.md`; `tasks.md` when there are more than three tasks |
| H (a new language crate, a new hook, a schema migration, a published MCP output change) | Every template, and an issue first for the cross-cutting changes in [AGENTS.md](../AGENTS.md#cross-cutting-changes) |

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

## For agents

- Read this file, then only the capability spec and category file the task
  needs. The category files are short so they fit next to the code.
- Explore `crates/` with the project's MCP tools or `mct-cli`, as AGENTS.md
  says, before writing a change spec.
- List the assumptions at the top of the change spec. Do not record a review
  that did not happen: the status stays `Draft` until someone reviews it.
- Write in English, like every file in the repository.
