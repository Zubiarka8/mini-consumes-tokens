# ASP.NET Core storefront

A fictional shop that follows [`../../store.md`](../../store.md), built with ASP.NET Core 9 MVC and Razor views (SDK pinned to 9.0.308 in `global.json`), Entity Framework Core 9.0.23 over SQLite with a SQL migration, cookie authentication with antiforgery tokens, and Bootstrap 5.3.9 bundled locally.

## Run

```sh
STORE_SEED_PASSWORD=12345678 dotnet run --project src/Storefront -- --Store:Seed=true   # http://localhost:5000 (see the console)
dotnet run --project src/Storefront                                                     # later runs keep ./data
```

`--Store:Seed=true` loads the same catalog on every run (three categories, twelve products, two plans, four coupons, return policies v1 and v2, four users, one delivered order). Omit `STORE_SEED_PASSWORD` to get a generated all-digit password printed once; a value that is not 8 to 64 ASCII digits is refused. Re-running resets the demo passwords. Seeded users: `maria.manager@`, `sam.support@`, `alice@` and `bruno@storefront.example`. Test cards: `4242 4242 4242 4242` succeeds, `4000 0000 0000 0002` is declined. Data lives in `./data` (ignored by git); confirmation emails are written to `./data/mail`. `--Store:DataDir=<path>` moves it.

## Test

`dotnet test tests/Storefront.Tests` runs 40 functional tests, each on its own seeded SQLite file: registration and login rules with visible, accessible errors, authorization (login redirect, 403, 404, CSRF), catalog filters, favorites, cart limits and guest merge, coupons, member pricing, checkout retry and decline rollback, shipment moves, partial returns, and parallel checks: the last stock units, the last coupon redemption, one order per idempotency key, one cancellation, one return decision, parallel restocks, and stock equal to the sum of its movements; and for the cart, parallel adds that keep every increment and stay within stock, and a login merge that is all-or-nothing and retryable.

## Layout

| Path | Role |
| --- | --- |
| `src/Storefront/Controllers/` | MVC controllers with literal attribute routes (`/cart/add`, `/admin/orders/{id:int}/advance`); form records carry the validation attributes |
| `src/Storefront/Services/` | Business rules: `Cart`, `Pricing`, `Checkout`, `Orders`, `Returns`, `Accounts`, `Catalog`, `Inventory`, `Seed`, `WriteGate` |
| `src/Storefront/Models/`, `Data/` | Entities, `StoreDb`, and `Migrator`, which applies `Migrations/V*.sql` once each |
| `src/Storefront/Web/` | `StoreController` base, `LayoutDataFilter`, `FieldModel` |
| `src/Storefront/Views/` | Razor layout, shared partials (`_Field`, `_Summary`, `_Card`) and pages |
| `src/Storefront/wwwroot/` | `css/store.css`, `js/store.js`, photos and `vendor/bootstrap-5.3.9` |

C# has no re-export module, so the contract's re-export check does not apply. Admin covers orders (search, status filter, shipment advance), products (search, restock), return approve and reject, and read-only coupon and policy lists. Support sees orders only; the rest is Manager. A guest cart lives in the session, a signed-in cart in the database. There is no password-change page, so that rule has no screen.

## Concurrency

SQLite has no row locks. Every multi-row write goes through `WriteGate`: one process-wide lock plus one transaction. Inside it a service reloads what it needs by id and checks stock, coupon limits and states there, so a stale entity decides nothing. Checkout reserves products in id order and charges last, and a decline rolls everything back. The table also has `CHECK (Stock >= 0)`. The limit: one process. A server database would use `SELECT ... FOR UPDATE` in the same id order.

## Assets

Photos, credits and `placeholder.svg` are the ones used by the Laravel and Spring storefronts (Wikimedia Commons, see [`src/Storefront/wwwroot/img/photos/CREDITS.md`](src/Storefront/wwwroot/img/photos/CREDITS.md)); `bootstrap.min.css` is the unmodified 5.3.9 file with its [provenance](src/Storefront/wwwroot/vendor/bootstrap-5.3.9/PROVENANCE.md); `store.js` is shared with Spring and applies the same field rules in the browser.

## Official documentation

ASP.NET Core 9: <https://learn.microsoft.com/aspnet/core/?view=aspnetcore-9.0> (MVC, Razor, routing, authentication, antiforgery, testing). EF Core 9: <https://learn.microsoft.com/ef/core/>. Bootstrap 5.3: <https://getbootstrap.com/docs/5.3/>. Context7 exposed no tools in this worker session, so these publisher pages and the framework's own behavior were the reference; the version-matched pages were not fetched. One behavior found by a test: a Razor `<form method="post" action="...">` gets no antiforgery token unless `asp-antiforgery="true"` is set.

## Verification limits

`dotnet build` and the 40 tests pass (three consecutive runs). With Obscura (`serve` plus a CDP viewport override) the guest, customer and manager pages listed in the audit were loaded at 360, 768, 1024, 1440 and 1920 px: no page-wide overflow, no image past the viewport, no table outside a scroll container, desktop navigation at 1024 and up, and at 360 the toggle opened the five guest links. At 360 an empty registration showed the summary and field messages, focus moved to the first field, editing cleared the message, a short password showed the digit rule and a valid one signed in. Not browser-checked: placing an order, the return form and approvals (the tests cover them), touch target sizes and keyboard order. See [`../../storefront-indexing-audit.md`](../../storefront-indexing-audit.md) for indexing results.
