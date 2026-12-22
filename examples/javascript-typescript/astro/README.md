# Astro storefront

A fictional shop built with Astro 5.1 on Node: accounts with roles, catalog search and filters,
credited product photos with a gallery, favorites, guest and member carts, memberships, coupons,
idempotent checkout, shipment tracking, cancellations, partial returns and refunds.
Payments, shipping and email are simulated in process.
It implements the shared contract in [`../../store.md`](../../store.md) (reference:
[`python/django`](../../python/django)) and doubles as an indexing fixture for MCT.

## Run it

Node 24 or newer (uses the built-in `node:sqlite` and TypeScript type stripping).
Tested with Node 24.12.

```sh
cd examples/javascript-typescript/astro
npm install
npm run seed -- --password "choose-a-local-password"   # repeatable; resets the data
npm run dev                                            # http://localhost:4321
# or the production build:
npm run build && HOST=127.0.0.1 PORT=4321 npm start
```

The database is `store.sqlite` in the working directory, or the path in `STORE_DB_PATH`.
Migrations run when the database is opened.
Without `--password` the seed uses `STORE_DEMO_PASSWORD`, or prints a generated password once.
Node prints an `ExperimentalWarning` for `node:sqlite`; it is harmless.

## Demo users and roles

| Email                        | Role                  | Can                                                         |
| ---------------------------- | --------------------- | ----------------------------------------------------------- |
| `maria.manager@example.test` | Manager               | Everything in `/admin`: restock, shipments, return approval |
| `sam.support@example.test`   | Support               | View any order, advance shipments                           |
| `alice@example.test`         | Customer              | Owns a delivered sample order that can be returned          |
| `bruno@example.test`         | Customer, Plus member | 10% off, free shipping, members-only products and `PLUS15`  |

Coupons: `WELCOME10` (10%), `PLUS15` (members), `BIG20` (20 off from 100), `EXPIRED5` (expired).
Cards ending in `0002` are declined; any other 12–19 digit number is accepted.

## Layout

| Path                                             | Responsibility                                                                                             |
| ------------------------------------------------ | ---------------------------------------------------------------------------------------------------------- |
| `src/lib/db.ts`                                  | `node:sqlite` connection, append-only migrations, `transaction()`                                          |
| `src/lib/accounts.ts`, `permissions.ts`          | Users, scrypt passwords, sessions, addresses with one default; role and ownership checks                   |
| `src/lib/catalog.ts`, `inventory.ts`             | Search, filters, sort, pagination, gallery, favorites; stock moves with a reason                           |
| `src/lib/cart.ts`, `promotions.ts`               | Guest and account carts, merge on login; plans, coupons, price quotes                                      |
| `src/lib/checkout.ts`, `payments.ts`, `mail.ts`  | One-transaction checkout with idempotency key, simulated gateway, local outbox                             |
| `src/lib/orders.ts`, `shipping.ts`, `returns.ts` | Order access and cancellation, `ShipmentFlow` state machine, versioned return policy and pro rata refunds  |
| `src/lib/store.ts`                               | Re-export module the pages import from                                                                     |
| `src/lib/seed.ts`, `scripts/seed.ts`             | Deterministic seed and its command                                                                         |
| `src/middleware.ts`                              | Loads the session user, redirects anonymous users away from protected routes                               |
| `src/pages/`                                     | Routes; forms post back to the page that renders them (`Astro.request.formData()`), then redirect with 303 |
| `src/pages/api/favorites.ts`                     | Endpoint behind the progressively enhanced favorite button (JSON with JavaScript, redirect without)        |
| `src/components/`                                | `Layout`, `ProductCard`, `FavoriteButton`, `Notice`, `Greeting`                                            |

The whole site renders on demand (`output: 'server'` with `@astrojs/node` in standalone mode)
because every page reads the database.
Checkout takes SQLite's write lock (`BEGIN IMMEDIATE`), reads cart lines in product id order,
reserves stock, and charges last, so a declined card rolls everything back.
The hidden idempotency key makes a resubmitted form return the first order without a second charge.
The confirmation email goes to the `outbox` table after commit.

## Styling

[Bootstrap 5.3.9](https://getbootstrap.com/docs/5.3/) (pinned exactly in `package.json`).
`Layout.astro` imports the compiled CSS and the JS bundle from `node_modules`, so Vite bundles
both locally; no CDN.
The JS bundle only drives the collapsing navigation on small screens.
`src/styles/global.css` covers what Bootstrap does not: photo framing and gallery thumbnails.

## Responsive check

`tests/obscura-smoke.mjs` (not part of `npm test`) drives the production build through Obscura
over CDP at 360, 768, 1024, 1440 and 1920 CSS px.
It signs in as `alice@example.test` through the login endpoint, adds the Enamel Mug to the cart,
then checks `/`, `/products`, `/products/enamel-mug`, `/cart`, `/checkout`, `/account`,
`/orders`, `/favorites` and `/membership` at each width: no horizontal overflow, the Bootstrap
toggler and collapsed menu below 768 px (`navbar-expand-md`) and the inline menu from 768 px,
`main` at most 1320 px, text at least 12 px, interactive controls at least 32 px tall, images
inside the viewport, tables in a scroller, a visible focus style (box shadow or outline) on the
first button, and the signed-in header.

```sh
STORE_DB_PATH=/tmp/astro-smoke.sqlite npm run seed -- --password smoke-pass && npm run build
STORE_DB_PATH=/tmp/astro-smoke.sqlite HOST=127.0.0.1 PORT=4391 npm start
node tests/obscura-smoke.mjs http://127.0.0.1:4391 smoke-pass   # needs `obscura` on PATH
```

The first run found `btn-sm` favorite buttons and the `p-0` cart "Remove" link under 32 px; both
now use the default Bootstrap button size, and all 45 page and width checks pass.
Limits: the focus probe calls `focus()` from script, so it shows the style exists rather than
proving keyboard order; Obscura is not Chromium, so font rasterization and long-tail CSS can
differ; no screenshots are kept, and admin pages and the checkout submission are not covered
here (`test:server` covers the routes).

## Tests

```sh
npm test                    # 14 domain tests and 2 favorites-gate tests
# 5 HTTP tests against the built server and a temporary database
npm run build && npm run test:server
MCT_CLI=../../../target/debug/mct-cli npm run test:index
```

Build the CLI first with `cargo build -p mct-cli` at the repository root.
The indexing test copies the project to a temporary directory (without `node_modules`, `dist`
and databases), indexes the copy and checks exact definitions, signatures, shadowing scopes,
calls, hierarchy and import edges.

## Known indexing gaps

The last test in `indexing.test.mjs` pins how these behave today; a fix in MCT makes it fail on
purpose.

| Case                                                                             | Today        | Intended                             |
| -------------------------------------------------------------------------------- | ------------ | ------------------------------------ |
| Call through the re-export module (`checkout.astro` → `store.ts` → `placeOrder`) | `unresolved` | Resolved to `src/lib/checkout.ts:31` |
| `class StoreError extends Error`                                                 | `unresolved` | `external` (built-in)                |
| `db.prepare(...)` on `node:sqlite`'s `DatabaseSync`                              | `unresolved` | `external` to `node:sqlite`          |

## Modernizr feature gate

The favorites toggle in `src/components/FavoriteButton.astro` posts with `fetch` and updates the
button in place. That script now registers its `submit` listener only when `Modernizr.fetch` is
true (`canToggleInPlace` in `src/lib/favorites-client.ts`). Without it, or without JavaScript, the
form keeps its plain POST and redirect, so saving a favorite works either way. Before this change a
browser lacking `fetch` would have had its submit cancelled and then thrown.

Modernizr 3.13.1 (MIT) is a pinned `devDependency` with a lockfile entry. Its `markdown-it` ^13.0.2 and `linkify-it` 4.0.1 had open `npm audit` advisories, so `package.json` carries `overrides: { modernizr: { markdown-it: 14.3.4 } }` (which brings `linkify-it` 5.0.4); these packages only run when the bundle is regenerated, never in the browser or the server, and the regenerated bundle is byte for byte the same. The browser bundle is a
custom build with the single `network/fetch` detect, committed as `src/vendor/modernizr-custom.js`
(about 1.2 kB, ignored by Prettier). Regenerate it with `npm run build:modernizr`
(`scripts/build-modernizr.mjs`, which calls `modernizr.build`); the output must not change unless the
pin does. Astro bundles the file, whose side effect sets `window.Modernizr`; no CSS classes are set
and no other detection is added (the page has none of its own).

`tests/favorites-client.test.ts` covers the helper and runs the committed bundle in a `vm` sandbox
with and without a stubbed `fetch`. Obscura check against the production build: with its real
`fetch`, saving toggled the button in place (a page marker survived); with `fetch` removed through
`Page.addScriptToEvaluateOnNewDocument` (a simulation, not a real old browser) the form posted,
the page reloaded and the saved state was correct. A real JavaScript-disabled run was not done;
that path is the same plain form post.

## Images

Product photos are freely licensed images from Wikimedia Commons, shared with the Django
example; authors and licenses are in [`public/photos/CREDITS.md`](public/photos/CREDITS.md).
The product page gallery uses `?image=N`; out-of-range values show the first photo.
The copper saucepan has no photo and falls back to `/icon.svg` with descriptive alt text.

## Official documentation

Pinned: `astro` 5.1.0, `@astrojs/node` 9.0.0, `bootstrap` 5.3.9, `modernizr` 3.13.1 (dev) (`package.json`, exact versions
in `package-lock.json`).
Astro links point at the archived v5 docs site; Astro does not publish per-minor docs.

- [On-demand rendering](https://v5.docs.astro.build/en/guides/on-demand-rendering/),
  [routing](https://v5.docs.astro.build/en/guides/routing/) and
  [endpoints](https://v5.docs.astro.build/en/guides/endpoints/)
- [Build HTML forms in Astro pages](https://v5.docs.astro.build/en/recipes/build-forms/) and
  [middleware](https://v5.docs.astro.build/en/guides/middleware/)
- [Scripts and event handling](https://v5.docs.astro.build/en/guides/client-side-scripts/),
  [`@astrojs/node`](https://v5.docs.astro.build/en/guides/integrations-guide/node/) and the [API
  reference](https://v5.docs.astro.build/en/reference/api-reference/)
- [Bootstrap 5.3 with Vite](https://getbootstrap.com/docs/5.3/getting-started/vite/),
  [navbar](https://getbootstrap.com/docs/5.3/components/navbar/),
  [cards](https://getbootstrap.com/docs/5.3/components/card/) and
  [forms](https://getbootstrap.com/docs/5.3/forms/overview/)
- [Node 24 `node:sqlite`](https://nodejs.org/docs/latest-v24.x/api/sqlite.html) and [TypeScript
  type stripping](https://nodejs.org/docs/latest-v24.x/api/typescript.html)
- Modernizr 3.13.1: [documentation](https://modernizr.com/docs), [custom
  build](https://modernizr.com/download), [`fetch` detect
  source](https://github.com/Modernizr/Modernizr/blob/v3.13.1/feature-detects/network/fetch.js) and
  [package](https://www.npmjs.com/package/modernizr/v/3.13.1). Context7 was unavailable; the detect
  name, the `build` config shape and the MIT license were checked in the installed package.
