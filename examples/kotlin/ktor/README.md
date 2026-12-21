# Ktor storefront

A fictional shop that follows [`../../store.md`](../../store.md), written in Kotlin with Ktor 3.6.3 (Netty engine), FreeMarker templates, cookie sessions with a per-session form token, SQLite through `sqlite-jdbc` 3.55.0.0 with a SQL migration, and Bootstrap 5.3.9 bundled locally. Kotlin 2.5.0 and Gradle 9.9.4 are pinned in `build.gradle.kts` and the wrapper; the bytecode targets Java 21 and was built and tested on a newer JDK (see Verification limits).

## Run

```sh
STORE_SEED_PASSWORD=12345678 ./gradlew run --args="--seed"   # http://localhost:8080
./gradlew run                                                 # later runs keep ./data
```

`--seed` loads the same catalog on every run (three categories, twelve products, two plans, four coupons, return policies v1 and v2, four users, one delivered order). Omit `STORE_SEED_PASSWORD` to get a generated all-digit password printed once; a value that is not 8 to 64 ASCII digits is refused. Re-running resets the demo passwords. Seeded users: `maria.manager@`, `sam.support@`, `alice@` and `bruno@storefront.example`. Test cards: `4242 4242 4242 4242` succeeds, `4000 0000 0000 0002` is declined. Data lives in `./data` (ignored by git, confirmation emails in `./data/mail`); `--data-dir=<path>` and `--port=<n>` change them.

## Test

`./gradlew test` runs 26 functional tests, each on its own seeded SQLite file through Ktor's `testApplication`: catalog filters and pages, registration and login errors rendered on the page, role checks (guest redirect, 403, 404, missing or stale form token), favorites, cart limits and the guest-cart merge capped at stock, coupon messages, member pricing, checkout retry by idempotency key (keys are unique per customer, with the migration that rebuilds `Orders`) and decline rollback, cancellation, shipment moves, partial returns with pro rata refunds, approval and rejection, the return window of the stored policy version, restock, and parallel checks (the last two tents, 20 parallel cart adds, five parallel retries of one key, five parallel cancellations) with stock always equal to the sum of its movements.

## Layout

| Path | Role |
| --- | --- |
| `src/main/kotlin/example/storefront/Main.kt`, `Services.kt` | `main`, the `Application.storefront` module and the service wiring |
| `.../web/` | Route groups as `Route.xxxRoutes()` extension functions (handlers are lambdas), `Support.kt` with sessions, form token, error pages and the shared model |
| `.../service/` | Business rules: `Cart`, `Pricing`, `Checkout`, `Orders`, `Returns`, `Accounts`, `Catalog`, `Inventory`, `Seed`, `Validation` |
| `.../data/` | `Db` (one SQLite connection behind a lock, plus the migration runner) and the models |
| `src/main/resources/templates/` | FreeMarker `layout.ftl` (page and form macros) and one template per page |
| `src/main/resources/static/` | `css/store.css`, `js/store.js` (shared with the Spring and ASP.NET storefronts), photos and `vendor/bootstrap-5.3.9` |

Kotlin has no re-export module, so that part of the contract does not apply. A guest cart lives in the session, a signed-in cart in the database. A rejected form is re-rendered with status 422 (401 for bad credentials); a rejected cart, cancel or admin action redirects back with a visible message and writes nothing. There is no password-change page, so that rule has no screen.

## Idempotency keys

The form key is stored unchanged and `Orders` has `UNIQUE (UserId, IdempotencyKey)`, so a retry looks up the signed-in customer's own order and the same text from another customer is a different key. Any length is accepted, as before. Migration `V2__scope_idempotency_by_customer.sql` rebuilds `Orders` with that constraint, copying every id, key and owner unchanged, so order lines, tracking events and return requests keep pointing at the same orders. The runner turns foreign keys off for the rebuild (the pragma has no effect inside a transaction), runs `foreign_key_check` before committing, and turns them on again. A test builds a V1 database with lookalike and 300-character keys and checks keys, owners, dependent rows, the constraint and a second start.

## Concurrency

SQLite has no row locks. `Db` serialises every read and write behind one process-wide lock and runs each multi-row change in one transaction, so a service decides stock, coupon limits and states on current data. Checkout reserves products in id order, charges last, and a decline rolls everything back; `Stock >= 0` is also a table check. The limit is one process; a server database would use `SELECT ... FOR UPDATE` in the same id order.

## Assets

Photos, credits and `placeholder.svg` are the ones used by the other storefronts (Wikimedia Commons, see [`src/main/resources/static/img/photos/CREDITS.md`](src/main/resources/static/img/photos/CREDITS.md)); `bootstrap.min.css` is the unmodified 5.3.9 file with its [provenance](src/main/resources/static/vendor/bootstrap-5.3.9/PROVENANCE.md).

## Official documentation

Ktor: <https://ktor.io/docs/server-create-a-new-project.html> (routing, sessions, FreeMarker, status pages, testing with `testApplication`); Ktor publishes only "latest" pages, so no version-matched URL exists for 3.6.3. Kotlin: <https://kotlinlang.org/docs/home.html>. Gradle 9.9.4: <https://docs.gradle.org/9.9.4/userguide/userguide.html>. Apache FreeMarker: <https://freemarker.apache.org/docs/>. sqlite-jdbc: <https://github.com/xerial/sqlite-jdbc>. Bootstrap 5.3: <https://getbootstrap.com/docs/5.3/>. Context7 exposed no tools in this worker session (a ToolSearch for it found nothing), so versions were read from Maven Central metadata and the APIs were checked by compiling and running the tests; the publisher pages above were not fetched. Three behaviors found by running: Ktor 3 sessions need `@Serializable` on the session class (kotlinx.serialization plugin); a FreeMarker macro named like a model variable shadows it (the token is `csrfToken` because of the `csrf` macro); and Kotlin properties named `isX` appear to FreeMarker as `x`.

## Verification limits

`./gradlew test` passes (26 tests; the first 23 three times on JDK 25, the 26 once from a clean archive on Microsoft OpenJDK 21.0.9). With Obscura 0.2.9 (`serve` plus a raw CDP script with a viewport override) 17 pages (guest, customer and manager) were loaded at 360, 768, 1024, 1440 and 1920 px: no page-wide overflow, no image past the viewport, no table outside a scroll container, no button, link or input under 30 px tall; the toggler shows below 1024 px and five links show from 1024 px. At 360: an empty registration showed the summary and three field messages with focus on the first field and editing a field cleared its message; letters in the password showed the digit rule; a wrong password showed the generic message and kept the email; the toggler opened the five guest links; a real checkout (bad card number, then a valid card) created order 2; a return of three mugs was refused and one mug was requested; the manager approved it. Not verified: touch target size above 30 px, keyboard order and focus rings, screenshots (no image was inspected), the pages' look beyond these measurements, and a browser other than Obscura. `/checkout` at the five widths redirected to the empty cart because the order had just been placed. The Obscura run used the 23-test build on JDK 25; the final build and tests ran on JDK 21. See [`../../storefront-indexing-audit.md`](../../storefront-indexing-audit.md) for indexing results.
