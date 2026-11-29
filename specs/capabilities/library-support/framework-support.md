# Capability: framework support

Status: Draft, not reviewed yet (2026-11-29). Applies with the
[library support requirements](spec.md) `LIB-01`–`LIB-13`.

A framework calls application code by convention or by declaration: it loads
files by name, routes requests to handlers, renders components from
templates, or wires classes it discovers. The source often holds no call for
these links, so the index needs framework-specific evidence or must say it has
none.

## Patterns on `main`

| Pattern | How it is recorded | Examples | Source |
|---|---|---|---|
| Convention entry point | A possible-entry-point note on a `find_dead_code` candidate; the candidate stays a candidate | Next.js file conventions, Astro pages, endpoints and middleware, Laravel listener discovery, cffi `@ffi.def_extern()` | [ADR-027](../../../docs/01-architecture/adrs/027-possible-entry-points.md) |
| Declared route (join point) | The handler leaves the dead-code candidates; a literal client use of the endpoint is a `calls` to the handler | Actix Web, axum, Express, Flask, FastAPI, Spring, ASP.NET, Symfony, gin and others | [ADR-038](../../../docs/01-architecture/adrs/038-declared-join-points.md) |
| Route to controller | `calls` from the route file to the controller method | Laravel `Route::get(…, [C::class, 'm'])`, resources | [library support, Laravel](../../../docs/01-architecture/library-support.md#laravel) |
| Template tag | `renders` or `references` from the file's module | Vue and Astro component tags, JSX tags, Blade `<x-name>` | CONTRIBUTING framework table |
| File named by configuration | `imports` pinned to the resolved path and language | Angular `templateUrl` and `styleUrls`, Laravel `withRouting`, `view('a.b')` | [library support](../../../docs/01-architecture/library-support.md) |
| Callback passed by reference | `references` to the method or function | PySide6 slots, CustomTkinter `command=`, Kivy `bind` | [library support, Python](../../../docs/01-architecture/library-support.md#python-libraries) |

## Requirements

| ID | Requirement | Source | Verify |
|---|---|---|---|
| LIBF-01 | A framework pattern is recognized only with evidence that the file uses the framework: an import from the framework's package (Angular `@Component` from `@angular/core`), a mention of the framework in the file (route declarations), or a package requirement checked at read time. Never by a path or a method name alone. | ADR-027 "alternatives rejected", ADR-038, CONTRIBUTING Angular row | A test where the same shape without the evidence gives nothing |
| LIBF-02 | A convention entry point is evidence, not liveness. It is an `EntryPointHint` with framework, rule, evidence and, when the convention depends on a version, a `PackageRequirement` with `min_major`. The wording says "possible" and never says the framework loads the symbol. | [ADR-027](../../../docs/01-architecture/adrs/027-possible-entry-points.md) | `crates/mct-index/tests/entry_points.rs`; the parser's rule tests |
| LIBF-03 | A declared route resolves to exactly one function of the same file. An imported, inline or duplicated handler, a computed path, or a route without a method gives no declaration. | [ADR-038](../../../docs/01-architecture/adrs/038-declared-join-points.md) | Join-point tests |
| LIBF-04 | A template tag is recorded under the name the framework resolves it to (`<my-button>` as `MyButton` in Vue). Built-in and intrinsic tags (`<Transition>`, DOM tags) are excluded. | [library support](../../../docs/01-architecture/library-support.md), CONTRIBUTING React and Vue rows | Parser tests |
| LIBF-05 | A path a framework reads from configuration or a call resolves against the documented base (the component's file, the application root derived from the file's own path) and is pinned to the target's path and language. | [library support](../../../docs/01-architecture/library-support.md) (Angular, Laravel) | Index integration test |
| LIBF-06 | What the source cannot determine stays unrecorded and is listed: string actions, computed names, auto-discovery the configuration can move, run-time opt-outs. | [library support, Laravel](../../../docs/01-architecture/library-support.md#laravel) | Review; `#[ignore]` or `Known limit:` tests |
| LIBF-07 | Generated framework directories are not excluded by a path guess, because a path cannot prove which framework a project uses. The coverage record documents the `.mctignore` lines instead. | [library support, Laravel](../../../docs/01-architecture/library-support.md#laravel), ADR-027 | Review |
| LIBF-08 | The root a rule uses comes from the file's own path (the prefix before `app/Listeners/`, before `src/`). It is never guessed from an ancestor; a monorepo application without its own manifest gets no note. | [ADR-027](../../../docs/01-architecture/adrs/027-possible-entry-points.md) | `entry_points.rs` monorepo case |
| LIBF-09 | Adding a convention rule to ADR-027 or a declaration form to ADR-038 amends that ADR in the same PR (a dated "added" line). | ADR-027 and ADR-038 history | ADR diff |

## Examples a change spec must give

- each convention or declaration form and the symbol it marks;
- the same form without the framework evidence, giving nothing;
- a version below the requirement, hiding the note;
- one undeterminable case from LIBF-06 and how it shows up in `find_dead_code`.
