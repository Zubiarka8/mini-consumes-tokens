# Capability: dead-code candidates

Status: Draft, not reviewed yet (2026-11-29). Describes `main` on that date.
Examples: [examples.md](examples.md).

## Objective

List top-level symbols that nothing in the indexed project references, so a
person or agent knows where to look for unused code. The result is a
heuristic: a candidate is a place to check with `find_references` or
`impact_analysis`, never proof that the code is unused.

## Where it is exposed

| Surface | Entry | Contract |
|---|---|---|
| MCP | `find_dead_code` | [MCP protocol spec](../../../../docs/01-architecture/mcp-protocol-spec.md#review-aware-mcp-dead-code-findings); `PRE`/`POST`/`EFFECTS` in `crates/mct-mcp-server/src/tools.ttc` |
| CLI | `mct-cli dead-code` | CSV, one row per candidate: file, name, kind, language, start and end line (`mct-cli dead-code --help`) |
| Dashboard | Dead-code view of `mct-cli web` | [web dashboard](../../../../docs/01-architecture/web-dashboard.md) |

The three share one scan (`scan_dead_code`) and one review-suppression policy
([ADR-023](../../../../docs/01-architecture/adrs/023-mcp-dead-code-reviews.md)).

## Requirements

### What a candidate is

| ID | Requirement | Source | Verify |
|---|---|---|---|
| DC-01 | A candidate is a top-level symbol of a checked kind (function, class, struct, enum, trait, interface, type alias) with zero indexed references. Which kinds a language reports is recorded per language as `QU01`; methods are not checked. | [MCP tools reference](../../../../docs/07-agents/mcp-tools-reference.md), `tools.ttc`, by-feature checklist `QU01` | `QU01` tests per language |
| DC-02 | A reference counts only for the symbol it resolves to. A reference resolved to another symbol, or marked external, does not count. An ambiguous reference counts for every same-named candidate. | [MCP tools reference](../../../../docs/07-agents/mcp-tools-reference.md) | Index-level dead-code tests |
| DC-03 | A use the parser can see is a relation. A language or library change that misses a use creates a false candidate; the change spec states how its uses reach the index. | `LS-15`; GDScript alias rule in [ADR-051](../../../../docs/01-architecture/adrs/051-language-parser-hooks.md) | A test that the used symbol is not a candidate |
| DC-04 | Markup and style languages give no candidates. | `MK03` | Dead-code test over a markup file |
| DC-05 | A symbol that declares a join point (a declared route) is not counted as a candidate. Its reason is reported apart: `declared_entry_points_total` and up to 20 reasons, within the output budget. | [ADR-038](../../../../docs/01-architecture/adrs/038-declared-join-points.md), MCP protocol spec | `crates/mct-mcp-server` join-point fixture |
| DC-06 | A convention entry point keeps the candidate, with the same id and review state, and adds a `possible_entry_point` note when its package requirement holds at read time. The note never says the framework loads the symbol. The MCP column, the CSV column and the dashboard field appear only when some candidate has a note. | [ADR-027](../../../../docs/01-architecture/adrs/027-possible-entry-points.md) | `crates/mct-mcp-server/tests/possible_entry_points.rs`; `crates/mct-index/tests/entry_points.rs` |
| DC-07 | File roles (`production`, `test`, `fixture`, `generated`) affect resolution: a production relation that names its target by name alone has no candidate target in a fixture. | [MCP protocol spec](../../../../docs/01-architecture/mcp-protocol-spec.md), issue #634 | Role: unit tests in `crates/mct-index/src/file_role.rs`. Resolution rule: name the test in the change spec |

### Reviews and output

| ID | Requirement | Source | Verify |
|---|---|---|---|
| DC-08 | Only a `false-positive` or `dismissed` decision whose identity and exact code fingerprint both match hides a candidate. Changed code makes the decision `needs-reevaluation` and the candidate visible. A missing or empty hash hides nothing. | [ADR-023](../../../../docs/01-architecture/adrs/023-mcp-dead-code-reviews.md), [reviewed dead-code design](../../../../docs/design/2026-10-22-mcp-reviewed-dead-code-design.md) §8 | `crates/mct-mcp-server/tests/review_decisions.rs` |
| DC-09 | Filtering happens before `limit` (default 50) and `offset`. `include_reviewed: true` shows hidden rows with `actionable: false`. | MCP protocol spec | `review_decisions.rs` |
| DC-10 | An unreadable review store hides nothing and is reported as `review_store: degraded`. | ADR-023, MCP protocol spec | `review_decisions.rs` |
| DC-11 | Both formats (`toon` default, `text`) report `status` (`no_candidates`, `all_suppressed`, `candidates`), `detected`, `actionable`, `suppressed`, `review_store`, `returned`, `truncated` and `next_offset`. Rows give identity and review label, never notes or history. | MCP protocol spec | MCP tests |
| DC-12 | `max_tokens` (512..16000, default 4000) bounds the rendered response, not the scan. Pagination describes the current result; callers restart it after a reindex or a review change. | MCP protocol spec, ADR-023 | MCP tests |
| DC-13 | The tool is read-only (`EFFECTS read`), so `batch` accepts it. | `tools.ttc`, CONTRIBUTING TTC format | `catalog.rs`, `ttc` tests |

## Boundaries

- Always: treat a candidate as a heuristic in docs, tool text and examples.
- Ask first: a new output field or parameter of `find_dead_code` (published
  MCP signature), a new table, column or migration (SQLite schema), or a new
  or changed `LanguageParser` hook. These are the cross-cutting changes of
  [AGENTS.md](../../../../AGENTS.md#cross-cutting-changes): open an issue
  first. A new exclusion rule needs that issue when it makes one of them, as
  the declared join points of DC-05 did: they are stored through migrations 20
  and 21 ([ADR-038](../../../../docs/01-architecture/adrs/038-declared-join-points.md),
  issues #561 and #566).
- **[Rec]** A new exclusion rule that makes none of those changes, and only
  hides candidates through existing storage and fields, still changes what
  every caller sees, so discuss it in an issue before the PR. No repository
  rule requires that issue.
- Never: report a framework convention as proof that code runs; hide a
  candidate without a matching decision; delete code on the strength of a
  candidate alone.

## What a change spec adds

An analysis change lives in `specs/changes/<capability>/` (create
`changes/code-analysis/` with the first one). A language or library change
covers dead code inside its own change spec: which uses become relations,
which conventions become hints or join points, and which known false
candidates remain. A manifest change also says which `possible_entry_point`
notes its dependencies show or hide (DC-06), because a manifest-only edit
changes the output without reparsing source
(`crates/mct-index/tests/entry_points.rs`,
`editing_only_the_manifest_changes_whether_the_hint_is_shown`).

## Commands

```sh
mct-cli --root . dead-code                       # CSV report
mct-cli --root . call --tool find_dead_code      # MCP tool once, from the CLI
scripts/unix/check.sh -p mct-mcp-server
scripts/unix/check.sh -p mct-index
```
