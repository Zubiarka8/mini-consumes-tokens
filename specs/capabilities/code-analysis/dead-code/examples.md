# Dead-code examples

Each example names the requirement it shows and the record it comes from.
File names are the ones the source documents use. Where a source gives no
file name, the example says *(illustrative)*.

| # | Project state | Result | Requirement | Record |
|---|---|---|---|---|
| 1 | A function nothing calls or references | Candidate | DC-01 | `mct-cli` test `dead_code_report_writes_a_csv_row_for_an_unreferenced_function` |
| 2 | Two functions named `load` in different files; a call to `load` the parser cannot pin to one *(illustrative)* | Neither is a candidate: the ambiguous reference counts for both | DC-02 | [MCP tools reference](../../../../docs/07-agents/mcp-tools-reference.md) |
| 3 | A project method `map`, and `_.map(…)` where `_` is imported from `lodash` *(illustrative)* | `_.map` is external, so it does not count for the project's `map` | DC-02, LIB-07 | CONTRIBUTING framework table, Lodash row |
| 4 | Laravel `app/Listeners/NotifyWarehouse.php` with `handle(OrderPlaced $e)`, and `composer.json` declaring `laravel/framework` 11+ | Candidate with `possible entry point (laravel, event-listener-discovery)` | DC-06, LIBF-02 | [ADR-027](../../../../docs/01-architecture/adrs/027-possible-entry-points.md) |
| 5 | The same listener named in `Event::listen(OrderPlaced::class, AuditOrder::class)` | Not a candidate: it is referenced | DC-02 | ADR-027 |
| 6 | Example 4, but `composer.json` declares Laravel 10 or nothing | Candidate without the note | DC-06, LIB-03 | ADR-027 read-time requirement |
| 7 | A Next.js App Router `page` default export, and `package.json` declaring `next` 13+ | Candidate with `possible entry point (…, app-router-file-convention)` | DC-06 | ADR-027; `crates/mct-lang-js-ts/tests/dead_code.rs` |
| 8 | An Actix Web handler with `#[actix_web::get("/api/notes")]` | Not counted; listed among the declared entry points with its reason | DC-05 | [ADR-038](../../../../docs/01-architecture/adrs/038-declared-join-points.md) |
| 9 | A GDScript `class_name` script attached only in a `.tscn` scene | Not a candidate: the scene's reference resolves through the file-name alias | DC-03 | [ADR-051](../../../../docs/01-architecture/adrs/051-language-parser-hooks.md); `crates/mct-lang-gdscript/tests/showcase.rs` |
| 10 | A Vue `<script setup>` handler used only as `@click="save"` in the template | Not a candidate: the template read is a `references` | DC-03, LSX-03 | [library support](../../../../docs/01-architecture/library-support.md) |
| 11 | An HTML element with an id that nothing links to | Not a candidate: markup is never reported | DC-04 | `MK03` |
| 12 | A GDScript engine callback such as `_ready` | Not checked: it is a method | DC-01 | by-feature checklist `QU01` |
| 13 | A candidate marked `false-positive`; its code is unchanged | Hidden; shown with `include_reviewed: true` and `actionable: false` | DC-08, DC-09 | [ADR-023](../../../../docs/01-architecture/adrs/023-mcp-dead-code-reviews.md) |
| 14 | Example 13 after the function body changes | Visible again; the decision is `needs-reevaluation` | DC-08 | [reviewed dead-code design](../../../../docs/design/2026-10-22-mcp-reviewed-dead-code-design.md) §8 |
| 15 | The review store cannot be read | Every candidate shown; `review_store: degraded` | DC-10 | MCP protocol spec |

## Counter-examples: what not to write in a change spec

- "The listener is live because Laravel discovers it." The source does not
  prove it (ADR-027). Write "candidate with a possible-entry-point note".
- "No candidates, so the language has no dead code." Check the `QU01` row:
  the language may not check that kind.
- "The test removes the false positive" when the test asserts current
  behavior. Name the relation that the change adds instead.
