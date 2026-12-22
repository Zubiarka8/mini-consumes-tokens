# Angular storefront example

A fictional shop ("Larder & Ledger") that follows the [storefront contract](../../store.md),
built with Angular 19 standalone components, the Angular router and signals, bundled by the
Angular application builder (esbuild) with Bootstrap 5.3.9. It talks to the same local JSON API
as the [Vue example](../vue): a Node server on Node's built-in
[`node:sqlite`](https://nodejs.org/docs/latest-v24.x/api/sqlite.html), copied into `server/` and
`shared/`. [`python/django`](../../python/django) is the reference implementation.

## Run it

Needs Node 22.13 or newer (tested on 24.12; Node prints an experimental warning for `node:sqlite`).

```sh
cd examples/javascript-typescript/angular
npm install
# 8-64 digits; or STORE_DEMO_PASSWORD=…; else 10 digits are generated and printed once
npm run seed -- --password '04681357'
npm run build                                   # writes dist/browser
npm start                                       # http://localhost:5173: API and built app
```

Demo users (all with the seeded password): `maria.manager@storefront.example` (manager),
`sam.support@storefront.example` (support), `alice@storefront.example` (customer, with a
delivered order) and `bruno@storefront.example` (Plus member). The database lives in
`data/store.db` (ignored by Git; override with `STORE_DB`). Seeding is repeatable and resets demo
passwords, so accounts with an older non-digit password are fixed by re-seeding.
Simulated payments: any 16-digit card succeeds except `4000 0000 0000 0002`, which declines.
Confirmation emails go to the `mail_outbox` table.

## Layout

| Path                                  | Role                                                                                            |
| ------------------------------------- | ----------------------------------------------------------------------------------------------- |
| `server/`, `shared/`                  | API, SQLite migrations, seed and the validation rules shared with the browser (as in Vue)       |
| `src/main.ts`, `src/app/app.config.ts`| `bootstrapApplication` and the providers (`provideRouter` with route-parameter input binding)   |
| `src/app/app.routes.ts`               | Routes: eager catalog, lazy `loadComponent` pages, `authGuard` with role data, 403 and 404      |
| `src/app/core/`                       | Injectable services (`ApiService`, `SessionService`, `CartService`), `authGuard`, `Action`      |
| `src/app/shared/`                     | Header, form field, status, product card, image, gallery and favorite button components         |
| `src/app/pages/`                      | One component per page; the larger ones use `templateUrl`, the small ones inline templates      |
| `src/app/products/`, `src/counter.*`  | The earlier generic fixtures, kept for indexing coverage (`/demo/products` route)               |
| `public/photos/`                      | Product photos with [`CREDITS.md`](public/photos/CREDITS.md) (provenance and licenses)          |

Dependency injection uses `inject()` in services, components and the guard. Forms use `novalidate`
and render their own messages (`aria-invalid`, `aria-describedby`, a `role="alert"` summary, focus
on the first invalid field); the same rules run in the API.

## Tests

```sh
npm test                                            # API and store tests on in-memory SQLite
MCT_CLI=/path/to/mct-cli node --test indexing.test.mjs tests/catalog.test.mjs
```

Browser checks (not part of `npm test`; need `obscura` on PATH), against a seeded database:

```sh
STORE_DB=/tmp/ng.db npm run seed -- --password 04681357 && npm run build
STORE_DB=/tmp/ng.db PORT=8791 npm start &
node tests/obscura-smoke.mjs http://127.0.0.1:8791 04681357   # 5 widths x 8 pages + checkout flow
node tests/obscura-forms.mjs http://127.0.0.1:8791 04681357   # invalid then corrected forms, 360 px
```

Last run: smoke passed at 360, 768, 1024, 1440 and 1920 CSS px for catalog, product, favorites,
cart, checkout, account, orders and membership (no page-wide overflow, controls at least 32 px,
min font 14 px), plus the 360 px checkout flow; the forms check passed for login, register,
profile, address, product and cart quantity, coupon, checkout and membership cards, returns, admin
filter and restock. Angular renders after the event task, so `fill` in the forms check waits
100 ms before reading the page.

## Indexing check

`indexing.test.mjs` copies the project to a temporary directory, indexes it and asserts exact rows
(run with `mct-cli 0.4.0`; no `target/debug/mct-cli` was available, so set `MCT_CLI`).
Covered: function and method signatures with defaults, a global shadowed by a parameter, calls
resolved in a file and across files, the `ApiError` hierarchy, imports through the re-export
module and routes file, and `templateUrl` edges from components to their HTML.

`_.reduce(lines, ...)` in `priceLines` is `external` (the library's call), while the two native
`.reduce` calls stay `unresolved`; `find_callers priceLines` still resolves to the project function.

Known gaps, asserted as they behave today:

- `inject(CartService)` is not a relation; only the import of the service is recorded.
- Lazy `loadComponent: () => import(...)` routes are not import edges of `app.routes.ts`.
- `catalog.component.html` and `order-detail.component.html` fail to parse (`@let` and
  `@if (...; as x)` control-flow syntax) and contribute no symbols.
- A method name shared by two services (`load`) is an ambiguous receiver call.
- Template expressions and bindings (`(click)`, `[value]`) are not linked to class members.

## Underscore

`priceLines` in `server/promotions.js` sums the cart subtotal with `_.reduce(lines, (sum, line) => ..., 0)`
(`import _ from "underscore"`). Behavior is identical to `lines.reduce(...)`: nothing changes in the
browser. The native `.reduce` calls in `cart.service.ts` and `utils/catalog.ts` stay as the control for the
index. `underscore` is a server dependency only; the Angular bundle does not import it.

## Images

Photos are the Wikimedia Commons files shared with the Vue example, recorded in
[`public/photos/CREDITS.md`](public/photos/CREDITS.md); every image has alt text from the seed
and falls back to `/icon.svg` on a load error.

## Official documentation

Pinned: Angular 19.2.25 (`@angular/core`, `router`, `forms`, `platform-browser`), Angular CLI and
`@angular/build` 19.2.27, TypeScript 5.7.3, Bootstrap 5.3.9. Context7 was not queried; the
templates compile under `strictTemplates`, and the APIs below were taken from the publisher docs.

- [Angular 19 documentation](https://v19.angular.dev/overview)
- [Components](https://v19.angular.dev/guide/components),
  [control flow and `@let`](https://v19.angular.dev/guide/templates/control-flow),
  [signals](https://v19.angular.dev/guide/signals),
  [dependency injection](https://v19.angular.dev/guide/di)
- [Router](https://v19.angular.dev/guide/routing), including
  [lazy loading](https://v19.angular.dev/guide/routing/define-routes#lazily-loaded-components) and
  [route guards](https://v19.angular.dev/guide/routing/route-guards)
- [Application builder](https://v19.angular.dev/tools/cli/build-system-migration)
- [Bootstrap 5.3](https://getbootstrap.com/docs/5.3/getting-started/introduction/)
- `underscore` 1.13.8 (npm `stable` tag, 2026-02-19, MIT; 1.13.9 was published the day this was added and was not
  used): [`_.reduce`](https://underscorejs.org/#reduce), [package](https://www.npmjs.com/package/underscore),
  [source](https://github.com/jashkenas/underscore). Context7 was unavailable in this session, so the official site
  is the source.
