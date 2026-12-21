# Axum storefront

A fictional shop that follows [`../../store.md`](../../store.md), written in Rust with Axum 0.8.9 on Tokio 1.52.3, MiniJinja 3.1.0 templates, cookie sessions with a per-session form token, SQLite through `rusqlite` 0.44.0 (bundled SQLite) with a SQL migration, and Bootstrap 5.3.9 bundled locally. Versions are pinned with `=` in `Cargo.toml` and fully in `Cargo.lock`; `rust-version` is 1.90 and the edition is 2024.

## Run

```sh
STORE_SEED_PASSWORD=12345678 cargo run -- --seed   # http://127.0.0.1:8080
cargo run                                          # later runs keep ./data
```

`--seed` loads the same catalog on every run (three categories, twelve products, two plans, four coupons, return policies v1 and v2, four users, one delivered order). Omit `STORE_SEED_PASSWORD` to get a generated all-digit password printed once; a value that is not 8 to 64 ASCII digits is refused. Re-running resets the demo passwords, so accounts from an older seed need no migration. Seeded users: `maria.manager@`, `sam.support@`, `alice@` and `bruno@storefront.example` (Bruno is a Plus member). Test cards: `4242 4242 4242 4242` succeeds, `4000 0000 0000 0002` is declined. Data lives in `./data` (ignored by git; confirmation emails are text files in `./data/mail`). `--data-dir=<path>` and `PORT` change the locations.

## Test

`cargo test` runs 24 functional tests. Each seeds its own SQLite file and drives the real router in process (`tower::ServiceExt::oneshot`, no sockets): catalog filters and pages, registration and login errors rendered on the page with `aria-describedby`/`aria-invalid` and kept input, role checks (guest redirect, 403, 404, stale form token), favorites per account, cart limits, the guest-cart merge capped at stock, each coupon message, checkout retry by idempotency key (unique per customer), decline rollback (stock, order rows, coupon use and cart untouched), cancellation, shipment moves, partial returns with pro rata refunds and restock, the return window of the stored policy version, seed repeatability and the password policy, local assets and the 404 page, password change (current password, digit policy, confirmation, other sessions ended), the manager-only coupon and policy administration (field errors, nothing written on rejection, a new coupon at checkout, a new policy version only on new orders) and price changes that leave placed orders alone. Defensive regressions: a failed `COMMIT` (a violated deferred foreign key) leaves no open transaction on the reused connection and the next transaction works; login reconciles the whole account cart with stock, so a sold-out line is removed and an over-stock line is capped; database failures answer 503 on checkout, order history and detail, the profile and the admin pages instead of an empty page or a 404; and an order whose confirmation file cannot be written stays committed, is recorded for an operator and is not charged again when the same form is submitted again.

Concurrency: `concurrent_checkouts_of_the_last_unit_sell_it_once` starts six threads, each with its own SQLite connection to the same file, behind a barrier. They all check out the last Fountain Pen. Exactly one wins, the others get "Not enough stock", keep their carts, and the stock movements sum to -1. Writes use `BEGIN IMMEDIATE`, so the database serializes them. The decline test is the rollback case.

## Layout

| Path | Role |
| --- | --- |
| `src/lib.rs` | Module list and the re-exports (`Db`, `StoreError`, `Money`, `User`, `AppState`, `router`) |
| `src/main.rs` | Command line: `--seed`, `--data-dir`, `PORT`; starts the server |
| `src/db.rs` | `Db` (one connection behind a mutex), migrations by `PRAGMA user_version`, `tx` with rollback, `StoreError` |
| `src/models.rs`, `src/rules.rs` | Row types, `Money`, status constants; field rules and the password hash (the browser applies the same rules in `static/js/store.js`) |
| `src/accounts.rs`, `catalog.rs`, `cart.rs`, `pricing.rs`, `inventory.rs`, `checkout.rs`, `orders.rs`, `returns.rs`, `seed.rs` | Domain functions that take the connection of the caller's transaction |
| `src/web/mod.rs` | Router, session middleware, `Ctx` extractor, rendering and rejection helpers |
| `src/promotions.rs` | Manager coupon and return-policy administration |
| `src/web/account.rs`, `shop.rs`, `orders.rs`, `admin.rs` | Route handlers |
| `templates/*.html` | MiniJinja templates; `macros.html` holds the field, add-to-cart and favorite macros |
| `migrations/001_storefront.sql`, `002_pending_confirmations.sql` | Schema, including `UNIQUE (user_id, idempotency_key)` on orders and one default address per user |
| `static/` | Bootstrap, `store.css`, `store.js`, product photos (credits in `img/photos/CREDITS.md`) |

## Behavior notes

- Stock changes only through `inventory::adjust`: the update refuses to go below zero and writes a movement (sale, cancellation, return, restock). Checkout locks nothing by hand: `BEGIN IMMEDIATE` takes the write lock, lines are processed in product order, the card is charged last, and a decline returns `Err`, which rolls the transaction back.
- Login starts a new session and deletes the old one. The guest cart (`g:<token>`) merges into the account cart (`u:<id>`) in the same transaction, capped at stock.
- Rejected forms answer 422 (a failed login answers 401 with one generic message) with the page rendered again: field errors next to their inputs, a `role="alert"` summary, kept non-sensitive input, and passwords and card numbers never echoed.
- A database failure is not an empty result and not a missing page: reads that fail answer 503 ("temporarily unavailable"), writes that fail with a database error answer 503, and only a rejected request is a 422 (or a 403 or 404 for a real permission or missing record). `StoreError::internal` carries the difference.
- The confirmation email is written after the order commits. If the write fails, the order stands: the failure is logged, a row goes to `pending_confirmations` for an operator, the customer sees a message that the order is placed and paid and must not be placed again, and the order page keeps a notice until the file exists. Submitting the same checkout form again returns the same order, retries the file and clears the notice, without a second purchase.
- A failed `COMMIT` is rolled back explicitly, and `Db::tx` also ends any transaction a previous failure left open before it begins.
- Handlers call SQLite synchronously behind a mutex. That is fine for a local demo; a real service would use a pool or `spawn_blocking`.
- The password hash is salted, iterated SHA-256 (a demo stand-in). Use Argon2 for anything real.

## Verification limits

- Built and tested with Rust 1.100.1 (`cargo test --locked`, `cargo clippy --all-targets`, isolated target directory). The `rust-version` of 1.90 was not tried on an older toolchain.
- **Browser sweep (Obscura 0.2.9, raw CDP).** The MCP browser tools block loopback addresses, so the sweep ran `obscura --allow-private-network serve` and a Node script over CDP (`Emulation.setDeviceMetricsOverride`, `Runtime.evaluate`, `Page.navigate`) against a freshly seeded data directory. 80 page measurements, that is 16 page states at each of 360, 768, 1024, 1440 and 1920 CSS px: guest `/`, a product page, `/cart`, `/login`, `/register`, `/membership`; customer `/cart`, `/checkout`, `/orders`, `/orders/1`, `/profile`, `/favorites`; manager `/admin/orders`, `/admin/products`, `/admin/returns`, `/admin/promotions`. It ran twice: on snapshot `415e6ba1` and again on the review-fix snapshot (below), and both runs printed 80 `SWEEP` lines. (An earlier text said 81: that count came from a `grep` that also matched one non-sweep line.) None had page-wide horizontal overflow (`scrollWidth` over `clientWidth`) or an image wider than the viewport. Text links in cards, tables and lists were under 30 px tall before the first sweep, so `static/css/store.css` gives them a 36 px target; what remains under 30 px is the 20 px "In stock" checkbox (inside a 36 px row with its label), inline links inside sentences, and the navbar brand.
- **Review-fix snapshot, changed visible behavior (fresh seeded data directory, Obscura 0.2.9):** with a regular file where the `mail` directory should be, an ordinary checkout as Alice at 360 px lands on `/orders/2` and shows "Your order #2 is confirmed and paid, but we could not save its confirmation email. Your order is safe: please do not order again. Support can resend the email.", plus a persistent warning on the order page, with no overflow. After dropping two tables of that throwaway database, `/admin/orders` and `/admin/products` answered status 503 with the "temporarily unavailable" message at 360 and 1440 px (no overflow), the guest catalog answered 503, and a guest asking for `/orders/999` was redirected to the login page. The same-form retry is covered by the functional test, not by the browser.
- **Flows checked at 360 px in the same run:** empty registration (three invalid fields, summary, focus on the first field, editing a field clears its error); a failed login (the generic message, email kept, password empty); a server-side add-to-cart rejection with client validation switched off (message in the field slot, `aria-invalid`, typed value kept, no overflow); an ordinary checkout as Alice (a malformed card rejected in the browser, then order 2 placed and confirmed, with the mail file written); an over-limit and a non-numeric return quantity, then a valid return of one mug, and its approval by the manager with the refund shown pro rata; password change rules in the browser; the coupon form rejected by the browser rules and, with client validation off, by the server (percentage and calendar date); an invalid restock; the 404 page and the guest redirect from an admin URL.
- **Not covered by that run:** the field-error slots were not inspected at 768, 1024 and 1920 px (only overflow and target sizes were measured there), keyboard order and visible focus rings were not tested, no screenshot was inspected, no browser other than Obscura was used, and Obscura reports geometry from its own layout engine rather than a production browser. The calendar check of the coupon date happens on the server only; the browser rule checks the shape.
- Formatting: `examples/.prettierignore` leaves `rust/` out of the Prettier run (only listed storefronts and `store.md` are formatted), and MiniJinja control tags would break Prettier's HTML parser, so the templates are not formatted by tool. Rust is formatted with `cargo fmt`.
- The example has no indexing test of its own, like the Kotlin, C# and Java storefronts: the indexing checks are in the shared checker (`examples/library-indexing/check.py`) and `examples/storefront-indexing-audit.md`.
- Context7 was not loaded in this session, so the official documentation below was used as the fallback source, version-matched where docs.rs offers it.

## Official documentation

- Axum 0.8.9: <https://docs.rs/axum/0.8.9/axum/> (routing, extractors, `middleware::from_fn_with_state`, `Form`, `Query`)
- Tokio: <https://docs.rs/tokio/1.52.3/tokio/>
- tower-http `ServeDir`: <https://docs.rs/tower-http/0.6.8/tower_http/services/struct.ServeDir.html>
- tower `ServiceExt::oneshot` (used by the tests): <https://docs.rs/tower/0.5/tower/trait.ServiceExt.html>
- rusqlite 0.44.0: <https://docs.rs/rusqlite/0.44.0/rusqlite/>
- MiniJinja 3.1.0: <https://docs.rs/minijinja/3.1.0/minijinja/>
- SQLite `BEGIN IMMEDIATE`: <https://www.sqlite.org/lang_transaction.html>
- Bootstrap 5.3: <https://getbootstrap.com/docs/5.3/> (provenance in `static/vendor/bootstrap-5.3.9/PROVENANCE.md`)
