# Gin storefront

A fictional shop that follows [`../../store.md`](../../store.md), written in Go with Gin 1.12.0, `html/template`, cookie sessions with a per-session form token, SQLite through the pure-Go `modernc.org/sqlite` 1.64.0 with embedded SQL migrations, and Bootstrap 5.3.9 bundled locally (no CDN, provenance in `static/vendor/bootstrap-5.3.9/PROVENANCE.md`). Versions are pinned in `go.mod` and `go.sum`; the module needs Go 1.26. The design, assets and SQL schema follow [`../../rust/axum`](../../rust/axum/); the Go code is new.

## Run

```sh
STORE_SEED_PASSWORD=12345678 go run . --seed   # http://127.0.0.1:8080
go run .                                       # later runs keep ./data
```

`--seed` loads the same data on every run (three categories, twelve products, two plans, four coupons, return policies v1 and v2, four users, one delivered order). Without `STORE_SEED_PASSWORD` an all-digit password is generated and printed once; a value that is not 8 to 64 ASCII digits is refused. Re-seeding resets the demo passwords, so older accounts need no migration. Users: `maria.manager@`, `sam.support@`, `alice@` and `bruno@storefront.example` (Bruno is a Plus member). Test cards: `4242 4242 4242 4242` succeeds, `4000 0000 0000 0002` is declined. Data lives in `./data` (git-ignored, mail files in `./data/mail`); `--data-dir` and `PORT` change the locations.

## Test

```sh
MCT_CLI=/path/to/mct-cli go test ./...   # 9 store tests, 16 web tests, 1 indexing test
node tests/client-rules.mjs              # the browser rules of static/js/store.js
```

Web tests drive the real Gin router over `httptest` with a cookie jar. They cover failed login (one generic 401 for an unknown account and a wrong password, email kept, password never echoed), field errors with `aria-describedby`/`aria-invalid` and kept input, the digit password policy, cart rejections, guest-cart merge capped at stock, guest redirect, 403, 404 and stale form tokens, role limits (support cannot reach manager pages), ordinary checkout with a bad card, a bad coupon and a decline, same-form retry, cancellation and shipment moves, password change (the other session is ended), coupon and policy administration (nothing written on rejection, a new coupon works at checkout, a new policy applies to new orders only), a partial return with approval, the responsive shell, one-digit price fractions (`12.5` is 1250 cents, `0.5` is 50) persisted for prices and coupon minimums, a membership card rejection bound to its own input (`aria-invalid`, `aria-describedby`, summary entry), alert summaries on the catalog, product and favorites pages, and a rejected add from Favorites that renders Favorites again with the field error. Store tests cover seed repeatability and the password refusal, six goroutines racing for the last unit (one wins, losers keep carts, movements sum to -1), rollback after a decline (stock, order rows, coupon use, pending mail and cart untouched), idempotency per customer (the same key is allowed for another customer), pro rata refund minus the restocking fee and restock, the window of the policy version stored on the order, confirmation mail failure (the order stands, a retry or a restart delivers it, no second order) and the capped merge.

## Layout

| Path | Role |
| --- | --- |
| `main.go` | Command line: `--seed`, `--data-dir`, `PORT` |
| `internal/models` | Row types, `Money`, role and status constants |
| `internal/store` | Domain rules and SQLite: `db.go` (`DB`, `Querier`, `Tx`, migrations), `exports.go` (type aliases, the re-export module), accounts, catalog, cart, pricing, checkout, orders, returns, promotions, confirmation, seed |
| `internal/web` | Gin router, session and CSRF middleware, role guards, handlers and `templates/*.html` (`parts.html` holds the field, cart and favorite parts) |
| `static/` | Bootstrap, `store.css`, `store.js` (same rules and messages as `internal/store/rules.go`), photos (`img/photos/CREDITS.md`) |

## Behavior notes

- Stock changes only through `store.Adjust`, which refuses to go below zero and writes a movement. Writes use `BEGIN IMMEDIATE` (`_txlock=immediate`), so concurrent checkouts are serialized; lines are processed in product order and the card is charged last, so a decline rolls the transaction back.
- Idempotency: `UNIQUE (user_id, idempotency_key)`; a repeated form returns the first order and re-runs the mail delivery.
- Confirmation mail: the retry row is inserted in the purchase transaction, the file is written to a temporary name, synced, renamed and the directory synced, and the row is deleted afterwards. If that fails the order stands, the customer sees "confirmed and paid, but we could not save its confirmation email", and the next retry or the restart delivers it. Simpler than Axum's: a matching file is not re-verified, it is rewritten.
- Rejected forms answer 422 (a failed login 401) and render the page again; database failures answer 503.
- The password hash is salted, iterated SHA-256 (a demo stand-in). Use Argon2 or bcrypt for anything real.

## Verification limits

- Go 1.26.4, `go vet`, `go test ./...` on the working tree and on a clean `git archive` copy (see the change report for the commit). Not run with the race detector or on another OS or Go version.
- **Browser (Obscura, raw CDP, `obscura --allow-private-network serve`):** guest `/`, a product page, `/cart`, `/login`, `/register` and `/membership` at 360, 768, 1024, 1440 and 1920 CSS px: 30 measurements, none with page-wide horizontal overflow or an image wider than the viewport. At 360 px an empty registration submit showed the summary, the message "Enter your email address.", `aria-invalid="true"`, `aria-describedby="email-error"` and moved focus to the first invalid field.
- **Targeted fixes (Obscura CDP at 360 px, fresh seeded data, port 18081):** a declined membership card showed the field error and the summary, set `aria-invalid`, focused the card input, and editing the value cleared both; a server rejection ("Only 5 in stock.") from Favorites kept the Favorites page with the typed `9`, the error, the summary and focus; a client rejection and its correction on Favorites, the catalog and a product page showed and then cleared the summary; no horizontal overflow in any of them.
- **Form parity fixes (Obscura CDP at 360 px, fresh data, port 18082):** the return form with the first line blank and the second set to 1 submitted and was accepted; with both blank the first line showed "Choose at least one item to return." with focus and summary; restock 100 was accepted and 100001 showed "Enter a whole number from 1 to 100000."; approving a return in one request and then rejecting it from the stale page re-rendered the returns page with the summary "That return was already decided." (path `/admin/returns/1/reject`). A stale shipment move is covered by a functional test only, not in the browser.
- **Not verified in a browser:** signed-in pages, ordinary checkout and returns, the failed-login page and admin pages (covered by the functional tests only), keyboard order and focus rings, target sizes, screenshots, any browser other than Obscura. The MCP browser tools block loopback addresses.
- Indexing: `tests/indexing_test.go` copies the project to a temporary directory, adds a scope fixture there only, indexes the copy and asserts exact rows. Limits as they behave today: 5 of 18 templates fail the HTML parser and the other 13 give only a module row and a few element rows, `{{template}}` links are not edges, Gin routes are not symbols and handlers or middleware passed as method values (`a.cartAdd`, `a.csrf`) have no references, module-local imports have no edge, a parameter and a local are both kind `variable`, a use of a package constant is not a reference row, and `find_tests` also lists helpers in `_test.go` files. Reproduce on a temporary archive: `git archive HEAD examples | tar -x -C "$(mktemp -d)"`, then `MCT_CLI=<mct-cli> go test ./tests/` in `examples/go/gin` and `python3 -I examples/library-indexing/check.py <mct-cli>`. See [`../../storefront-indexing-audit.md`](../../storefront-indexing-audit.md#gin).
- Context7 was not available in this session; the official documentation below was the fallback source, version-matched through pkg.go.dev where it offers it.

## Official documentation

- Gin 1.12.0: <https://pkg.go.dev/github.com/gin-gonic/gin@v1.12.0> and <https://gin-gonic.com/docs/> (routing, groups, middleware, `PostForm`, `Static`)
- Go `html/template`: <https://pkg.go.dev/html/template>, `net/http/httptest`: <https://pkg.go.dev/net/http/httptest>, `embed`: <https://pkg.go.dev/embed>
- `modernc.org/sqlite` 1.64.0: <https://pkg.go.dev/modernc.org/sqlite@v1.64.0> (DSN `_pragma` and `_txlock`)
- SQLite `BEGIN IMMEDIATE`: <https://www.sqlite.org/lang_transaction.html>
- Bootstrap 5.3: <https://getbootstrap.com/docs/5.3/>
