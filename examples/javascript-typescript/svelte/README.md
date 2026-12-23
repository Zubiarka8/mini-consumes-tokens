# Svelte / SvelteKit storefront

The [storefront contract](../../store.md) built with SvelteKit 3 and Svelte 5: accounts and roles, a
catalog with search, filters, sorting and pagination, product pages with a credited photo gallery,
favorites, guest and account carts, membership plans, coupons, a simulated checkout, order history,
shipping and partial returns.
Everything is fictional and runs locally.

## Stack

| Piece          | Choice                                                                                                                                                                                               |
| -------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Framework      | SvelteKit 3.5.0, Svelte 5.60.2, Vite 8.4.1 (`package.json`, pinned exactly; `package-lock.json` committed)                                                                                           |
| Styling        | Tailwind CSS 4.3.5 through `@tailwindcss/vite` 4.3.5, bundled locally by Vite. Tokens and shared classes (`btn`, `input`, `panel`, `data-table`, …) live in `src/app.css` as `@theme` and `@utility` |
| Persistence    | Node's built-in `node:sqlite` (`DatabaseSync`), file `data/store.db` or `STORE_DB`. Versioned migrations in `src/lib/server/db.js`; no extra dependency                                              |
| Payments, mail | `SimulatedGateway` in process; mail goes to the `outbox` table                                                                                                                                       |

Svelte idioms used: `$props`, `$state`, `$derived` in components; a `.svelte.js` rune module for
toasts; form actions with `use:enhance`; `load` functions; GET forms for filters and coupons;
`hooks.server.js` for sessions; `+error.svelte` for 403/404.

Library code is imported through `#lib`, a `package.json` `imports` entry, because the index reads
that map; SvelteKit's `$lib` alias lives in generated config the index does not read.

## Layout

- `src/lib/server/` domain modules: `accounts`, `products`, `favorites`, `inventory`, `cart`,
  `membership`, `coupons`, `pricing`, `checkout`, `orders`, `shipping`, `returns`, `payments`,
  `mail`, `errors`, `seed`; `index.js` re-exports them; `web.js` is the SvelteKit glue (guards,
  cookies, shared actions).
- `src/routes/` pages: catalog, `products/[id]`, login, register, logout, account, favorites, cart,
  membership, orders, `orders/[id]`, admin, `admin/coupons`, `admin/coupons/[id]`, `admin/policies`.
- `static/photos/` product photos with provenance in `static/photos/CREDITS.md` (same files as the
  Django example).
  The linen tea towel has no photo on purpose and shows `static/placeholder.svg`.

Coupons and return policies (managers only; support and customers get 403):

- **Coupons** are created and edited at `/admin/coupons`.
  The server validates the code (3 to 32 letters, digits, `-` or `_`, stored upper case, unique
  regardless of case), percent (1 to 100) or fixed amount in euros, real calendar dates with the end
  on or after the start (inclusive, UTC), a minimum subtotal of €0.00 or more, and an optional usage
  limit that cannot drop below the redemptions so far.
  Edits apply to future checkouts only; placed orders keep the discount they were charged.
- **Return policies** are versioned at `/admin/policies`.
  Publishing creates the next version and makes it active; an older version can be re-activated.
  Versions are never edited: migration 2 adds triggers that reject changes to a version's terms and
  deletion of a version used by orders, plus a unique index so only one version is active.
  Each order stores the version active when it was paid, so returns on older orders keep their
  window and restocking fee.

Rules worth knowing: checkout runs in one `BEGIN IMMEDIATE` transaction, reserves stock in product
id order with guarded updates, charges last (a decline rolls back), and replays the first order for
a repeated idempotency key.
SQLite locks the whole database for writers, so the fixed order matters less than on a row-locking
database but is kept.
Another customer's order answers 404.

## Run

Node 24 or newer.

```sh
npm install
# or STORE_SEED_PASSWORD; without either, a password is generated and printed once
npm run seed -- <password>
npm run dev                    # http://localhost:5173
npm run build && npm run preview
```

Seed users: `customer@example.test`, `other@example.test` (customers), `support@example.test`,
`manager@example.test`.
`npm run build` ends with "Could not detect a supported production environment".
That notice is expected: `@sveltejs/adapter-auto` finds no hosting platform,
so the build is complete but `npm run preview` is the way to serve it.
Format with `npx prettier --check .` (Prettier and its Svelte plugin are pinned in `package.json`).

Card `4000 0000 0000 0002` is declined; any other 12 to 19 digits pay.

## Tests

```sh
# domain functional tests (19) and toast motion tests (2)
npm test
# index assertions (defaults to ../../../target/debug/mct-cli)
MCT_CLI=/path/to/mct-cli node --test indexing.test.mjs
# responsive smoke, needs `obscura` and a seeded `npm run preview -- --port 5188`
node tests/obscura-smoke.mjs http://localhost:5188 <password>
# 360 px admin and customer flow on a freshly seeded STORE_DB
node tests/obscura-admin-flow.mjs http://localhost:5188 <password> <db-file>
```

`tests/obscura-admin-flow.mjs` runs at 360 CSS px and fills and submits the real forms: a customer
and a support user get 403 on coupon and policy admin.
The manager is rejected for an end date before the start date and for a duplicate code, then creates
`MOBILE15`, edits `SAVE5` to €8 off from €20, and is rejected for an invalid policy and for one
identical to the active policy before publishing v3 (21 days, 5%).
The customer is told an unknown coupon does not exist, applies the edited `SAVE5` and checks out
with it.
They are rejected for an empty return, then return one notebook from the seed order under its v2
terms (refund €11.61 after the 10% fee).
The manager approves it and the customer sees the refund.
Every screen is checked for page-level horizontal overflow and controls under 32 px.
The script then reads the database file to confirm the coupons, both orders' policy versions, the
refund and the restock were stored.

The smoke script starts its own `obscura serve` on a random port and checks 360, 768, 1024, 1440 and
1920 px on the catalog, a product, cart, account, orders and an order: no horizontal overflow,
mobile menu below 768 px, main width capped at 1152 px, fonts at least 12 px, controls at least 32
px tall, images inside the viewport, tables in a scroller, styles applied.
It then pays for the cart through the real form.
Run it against the production build: in dev, `use:enhance` checks `form.method`, which Obscura's DOM
does not reflect.
Obscura also appends to the current query string when submitting a GET form with no `action`, so the
cart's coupon form sets `action="/cart"` explicitly.

## GSAP toast motion

The status toast in `src/routes/+layout.svelte` fades and slides in with GSAP 3.15.1 (`gsap`, exact pin
and lockfile entry) through the `popIn` action in `src/lib/motion.js`. The live region
(`role="status"`, `aria-live="polite"`) and the five-second timer are unchanged, so the message is
announced and works with no animation. The tween runs inside `gsap.matchMedia()` only for
`(prefers-reduced-motion: no-preference)`; with `reduce` the toast appears at once. On destroy
`mm.revert()` kills a running tween and restores inline styles. A message replaced while the toast is
visible is not re-animated (same element). `tests/motion.test.mjs` covers both preferences and the
cleanup with a stubbed `matchMedia`; it does not render a DOM.

## Indexing results and gaps

`indexing.test.mjs` copies the sources (without `node_modules`, `.svelte-kit`, `data`) to a temp
directory and asserts exact rows:

- `load` resolves `listProducts`, `listCategories` and `favoriteIds` through `#lib`.
- `placeOrder` keeps its signature with defaults and resolves calls into four other modules.
- The module-level `db` in `db.js` is shadowed by a local in `openDatabase` and by `db` parameters
  everywhere.
- `CouponError → ValidationError → DomainError` hierarchy; `src/lib/server/index.js` re-export
  edges; the `$state` call.
- `saveCoupon` resolves in-file calls (`parseCouponForm`, `getCoupon`) and cross-file ones
  (`insert`); `publishPolicy` keeps its destructured defaults and resolves `activatePolicy`; the
  `admin/coupons` route's `listCoupons`, imported through the re-export module, lands on its
  definition.

`src/lib/motion.js` calls GSAP: `gsap.matchMedia` and `gsap.from` are `external`, `mm.add` and
`mm.revert` are `unresolved` member calls, and `import gsap` is recorded without a target.

A control written only into the test's temporary copy calls the GSAP 2 aliases: `TweenMax.to`,
`TweenLite.to` and `TimelineLite.exportRoot` are `external` with no target, while `new TimelineMax()`
(gsap 2.1.3 has no static call on `TimelineMax`) and `new TimelineLite()` are `unresolved`.

Known gaps, asserted as they behave today:

- `use:popIn` in `+layout.svelte` is not a call edge: `.svelte` files are unregistered, so `find_callers popIn`
  lists only the unit tests.
- `class DomainError extends Error` resolves `Error` to the ambient `App.Error` interface in
  `src/app.d.ts` instead of the JavaScript built-in.
- `.svelte` files are listed as unregistered (`other`), so component imports, props and template
  links are not indexed.
- Calls on `node:sqlite` statements (`prepare`, `get`, `run`) stay unresolved.

## Official documentation

Context7 was not available in this session; links point to the publishers' sites.
Svelte and SvelteKit publish only "latest" docs; they matched the pinned 3.5.0 / 5.60.2 APIs used
here (checked against the installed package sources).

- SvelteKit: [docs](https://svelte.dev/docs/kit), [form
  actions](https://svelte.dev/docs/kit/form-actions), [load](https://svelte.dev/docs/kit/load),
  [hooks](https://svelte.dev/docs/kit/hooks), [errors](https://svelte.dev/docs/kit/errors),
  [`$app/state`](https://svelte.dev/docs/kit/$app-state)
- Svelte 5: [runes](https://svelte.dev/docs/svelte/what-are-runes),
  [`$state`](https://svelte.dev/docs/svelte/$state),
  [`$derived`](https://svelte.dev/docs/svelte/$derived),
  [`$props`](https://svelte.dev/docs/svelte/$props)
- Tailwind CSS v4: [Vite install](https://tailwindcss.com/docs/installation/using-vite), [theme
  variables](https://tailwindcss.com/docs/theme), [custom
  utilities](https://tailwindcss.com/docs/adding-custom-styles#adding-custom-utilities)
- GSAP 3.15.1: [`gsap.from()`](https://gsap.com/docs/v3/GSAP/gsap.from()),
  [`gsap.matchMedia()`](https://gsap.com/docs/v3/GSAP/gsap.matchMedia()) (reduced-motion
  conditions and `revert()`), [installation](https://gsap.com/docs/v3/Installation/); Svelte
  [actions](https://svelte.dev/docs/svelte/use). Context7 was unavailable; the `matchMedia` and `from`
  signatures were checked in the installed `gsap/types`.
- Node.js 24: [`node:sqlite`](https://nodejs.org/docs/latest-v24.x/api/sqlite.html), [test
  runner](https://nodejs.org/docs/latest-v24.x/api/test.html)
