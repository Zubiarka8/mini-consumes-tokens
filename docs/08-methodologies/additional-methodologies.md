# Additional methodologies: evaluation

Beyond the ten requested methodologies, these were evaluated against the
characteristics of this repository. Part of the [methodology guides](README.md).

## What the evaluation weighed

The repository's characteristics that matter for the choice **[Repo]**:

- Rust workspace of about twenty crates: a source model, one parser crate per
  language, an index over SQLite, an MCP server, a CLI with a dashboard.
- Parsers run over arbitrary, possibly hostile third-party source; no panics
  allowed on those paths.
- Users include AI agents, which consume tool descriptions and outputs.
- Measured quality and token cost are product features (`mct-eval`, token
  benchmarks).
- Stored user data that cannot be regenerated (review decisions).
- One maintainer, contributors that are often agents, many small PRs.
- Existing practice: corpus fixtures with snapshots, fuzz smoke runs, ADRs,
  design docs, an error registry.

A methodology was incorporated when it addresses a risk or need the ten
guides leave open and it can run on the existing tools without a new
dependency. It was merged into an existing guide when it is a technique of one
of the ten. It was discarded when its cost or its assumptions do not fit.

Source status: the two incorporated methodologies and characterization
testing were checked against the sources listed in the
[overview](README.md#sources). The others were assessed from their generally
known definitions; no source was read for them, and the verdicts do not
depend on details of those sources.

## Incorporated, with their own guide

| Methodology | Why it fits | Guide |
|---|---|---|
| Property-based and fuzz testing | Parsers and stores face inputs no example list covers; fuzz harnesses already exist for every language crate; contracts and corpus rules give ready-made properties | [property-based.md](property-based.md) |
| Evaluation-driven development | Ranking quality and token cost are what the product sells; the `mct-eval` gate and baseline exist, and the project forbids presenting estimates as measurements | [evaluation-driven.md](evaluation-driven.md) |

## Merged into an existing guide

| Methodology or technique | Where | Why not a separate guide |
|---|---|---|
| Characterization testing (Feathers) | [TDD: refactoring](tdd.md#refactoring-and-characterization-tests), [example-driven](example-driven.md) | It is the refactoring entry step of TDD; the corpus snapshots already characterize parsers |
| Specification by Example, Example Mapping | [Example-driven](example-driven.md) | They are the definition and the discovery technique of that guide |
| Readme Driven Development | [Documentation-driven](documentation-driven.md) | It is that guide's best-known form |
| Threat modeling | [Risk-driven](risk-driven.md) ("hostile input" and security categories), [SECURITY.md](../../SECURITY.md) | The project's threats are concentrated in one place (hostile source); a risk register covers them without a separate method |
| Type-driven development | [Design by Contract](design-by-contract.md) (preconditions as types) | In Rust it is the cheapest form of a precondition, not a separate process |
| Consumer-driven contract testing | [Design by Contract](design-by-contract.md), [ATDD](atdd.md) | The consumers (MCP clients) are not under the project's control; the server-side contract (TTC, protocol spec, parity tests) is what can be tested |

## Discarded

| Methodology | Reason | Revisit if |
|---|---|---|
| Feature-Driven Development (FDD) | Built around a team with a chief programmer, class owners and feature teams; here one maintainer and agents work from issues and the parser feature checklists, which already list features with IDs | The project gains several regular human contributors |
| Model-driven engineering, spec-as-source | Code generated from models or specs would replace the Rust code as the source; the repository treats code, tests and ADRs as the source (see the [SDD guide](sdd.md#1-definition-and-objective)) | Never planned |
| Hypothesis-driven development, A/B testing | Needs usage telemetry from real users; the tools run locally on private repositories, and collecting usage would be a privacy decision | The maintainer decides to collect opt-in usage data |
| Mutation testing (for example `cargo-mutants`) | Useful to judge test strength, but it is a new tool, and full runs over this many crates are long; the corpus and fuzzing cover the highest-risk code | A crate's tests are suspected weak; a one-off local run needs no adoption decision |
| Formal verification (model checkers, proof tools) | High cost for a code-intelligence tool; the riskiest concurrency (index writer, review store) is guarded by locks and ADRs | A concurrency defect in the writer or store escapes tests |
| Event Storming | A workshop technique for teams with domain experts; the domain here is the developers' own | — |
| Scrum, Kanban, Shape Up | Project management frameworks, not development methodologies; the request concerns how changes are designed and verified | — |
| Literate programming | Conflicts with Rust code as the primary source and with the docs vault structure | — |
| Cleanroom software engineering | Statistical usage testing and formal certification are disproportionate to the project's size | — |

## How this list changes

A new methodology is incorporated through the same steps: evaluate it here,
write its guide with the eight sections, add it to the
[selection guide](selection-guide.md) matrix and canonical order, and link it
from the [overview](README.md). Removing one keeps its row here with the
reason.
