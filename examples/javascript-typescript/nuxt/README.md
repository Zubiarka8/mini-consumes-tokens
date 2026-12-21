# Nuxt storefront indexing example

A fictional shop (Mudskipper Supply) built with Nuxt 4.7.1 that implements the shared
[storefront contract](../../store.md) end to end, plus exact `mct-cli` indexing checks.
Payments, shipping and email are simulated in process; every record is fictional and deterministic.

## Run it

Node 24.15 or newer: Nuxt 4.7.1 packages declare `^22.22.3 || ^24.15.0 || >=26.0.0` (on 24.12 `npm
ci` warns `EBADENGINE`; build and tests still passed).
The app uses the built-in `node:sqlite` and Node's TypeScript type stripping.

```sh
cd examples/javascript-typescript/nuxt
npm ci
# or STORE_SEED_PASSWORD; without either, 10-digit passwords are generated and printed once
npm run seed -- --password 00123456
npm run build
npm start                             # http://localhost:3000
```

`npm run dev` works too.
The database lives in `.data/store.sqlite` (override with `STORE_DB_PATH`); `npm run seed` recreates
it.

Seeded accounts: `customer@example.test` (customer with a delivered sample order),
`member@example.test` (Plus member),
`support@example.test` (support) and `manager@example.test` (manager).
Test card: any 12 to 19 digits; numbers ending in `0002` are declined.

## What is implemented

| Area                                                                                                                                                                                             | Where                                                     |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------- |
| Persistence: SQLite with numbered migrations, `BEGIN IMMEDIATE` transactions, `CHECK` constraints (stock never negative, one default address, one active policy)                                 | `server/lib/db.ts`                                        |
| Accounts: unique email, scrypt hashes, sessions in an httpOnly cookie, addresses with exactly one default, roles                                                                                 | `server/lib/accounts.ts`, `server/middleware/session.ts`  |
| Catalog: 3 categories, 12 products (out-of-stock and members-only), search on name and description, category, in-stock and sort filters, pagination                                              | `server/lib/catalog.ts`, `app/pages/index.vue`            |
| Photos: 21 local Wikimedia Commons photos with alt text and credit, gallery via `?image=N`, placeholder fallback                                                                                 | `public/photos/CREDITS.md`, `app/pages/products/[id].vue` |
| Favorites per account; guests get a login action                                                                                                                                                 | `app/components/FavoriteButton.vue`                       |
| Inventory: every change is a stock movement (sale, cancellation, return, restock)                                                                                                                | `server/lib/inventory.ts`                                 |
| Cart: guest (cookie) and account carts, stock and members-only checks, merge on login capped at stock                                                                                            | `server/lib/cart.ts`                                      |
| Membership plans (discount, free shipping) joined with a simulated payment; coupons (percent or fixed, window, minimum, members-only, usage limit, once per customer, one message per rejection) | `server/lib/pricing.ts`                                   |
| Checkout: one transaction, stock reserved in product-id order, charge last, decline rolls back, idempotency key per form, confirmation email to a local outbox after commit                      | `server/lib/orders.ts`, `app/pages/checkout.vue`          |
| Orders, cancellation before dispatch with stock release and refund, shipments pending → packed → in transit → delivered with tracking events and number                                          | `server/lib/orders.ts`                                    |
| Partial returns per line, inside the window of the policy version stored on the order, refund pro rata to discounts minus restocking fee, approval restocks                                      | `server/lib/orders.ts`                                    |
| Admin: order search and filters, shipment actions (support and manager), return approval, restock, coupon rules, versioned return policies (manager)                                             | `app/pages/admin/*`                                       |
| Authorization: route middleware redirects anonymous users to login; another customer's order is 403; error page for 403/404                                                                      | `app/middleware/auth.ts`, `app/error.vue`                 |

Nuxt layout: pages, components and composables in `app/`; API routes in `server/api` use
auto-imported helpers from
`server/utils` (`store.ts` is the re-export module, `http.ts` maps domain errors to HTTP errors).
The domain code in `server/lib`
uses explicit imports only, so the Node tests import it directly.

### Validation

Every form follows `examples/store.md`: `shared/validation.ts` holds the field rules, imported by
the pages
(`#shared/validation`) and by `server/lib` (relative import, so the Node tests still load it).
Forms use `novalidate`;
`useFormErrors()` puts each message next to its field (`FieldError`, `<id>-error`), sets
`aria-invalid` and
`aria-describedby`, shows a `role="alert"` summary, focuses the first invalid field, and clears a
field's message when it is
edited (the summary goes with the last one).
Covered forms: login, register, profile, membership card, address, product
and cart quantities, checkout address/card/coupon, return request, admin restock, coupons and
policies.

Demo passwords are 8 to 64 ASCII digits kept as strings (`00012345` is valid; letters, spaces,
signs, full-width or
Arabic-Indic digits, JSON numbers and 65 digits are rejected), masked with `inputmode="numeric"`;
the confirmation must
match.
Login format problems are field errors; an unknown account or a wrong password both get 401 "Email
or password is
incorrect." and the password field is cleared.
Seeded accounts already use digit passwords; `npm run seed` resets them.

The server returns 400 with `data.field` and `data.fields` (every failing field) and writes nothing.
Malformed direct calls
that used to change data are now rejected: cart `set` with `""`/`null` removed the line, `true`
restocked 1, an empty policy
window created a 0-day policy, `active: "false"` / `approve: "yes"` toggled a coupon or rejected a
return, and non-string
profile or address values were stored as `[object Object]`.
Checkout idempotency and business rules are unchanged.

## Form checks in Obscura (360 CSS px)

`npm run build && node tests/obscura-forms.mjs` (needs `obscura` on PATH) seeds a temp database,
starts the build and
submits invalid then corrected values.
Verified on 2026-12-17 with Obscura 0.2.9: all 41 checks pass on login, register,
account (address, profile, membership), product, cart, checkout (malformed, unknown then corrected
coupon, short and
declined card, order placed) and admin (restock, policies, coupons).
The earlier client-side 500 on `/register` and
`/account` ("Cannot read properties of undefined (reading 'replace')") was Obscura's missing
`HTMLInputElement.defaultValue`, which Vue's `v-model` reads on `type=text` inputs (same crash on
the previous commit);
the script installs a spec-shaped polyfill only where the property is missing (see the Obscura
limits below).
Running these steps also found that an unknown coupon blanked the checkout: Nuxt resets `useFetch`
data on error, so
the page now checks a code with its own request and applies it only when the server accepts it.

## Tests

```sh
# 18 tests: catalog, store workflows, validation; API tests run when .output exists
npm test
MCT_CLI=/path/to/mct-cli npm run test:index       # 8 indexing tests
```

`tests/store.test.mjs` covers authorization, cart merge, favorites, coupons, membership, checkout
decline and retry,
inventory, shipment transitions, cancellation, partial returns and validation.
`tests/api.test.mjs` starts the built server on a
temporary seeded database.

### Indexing checks

`indexing.test.mjs` copies the project to a temporary directory without `node_modules`, `.nuxt`,
`.output`, `.data` or
`*.sqlite`, indexes it there and asserts exact rows for signatures with return annotations, a method
in `CouponValidator`,
a module global shadowed by a parameter (`pageSize`), resolved cross-file calls from `checkout`,
auto-imports resolved by
unique name with no import edge, page → component `renders` links, the `StoreError` hierarchy,
import edges of the
`server/utils/store.ts` re-export module, and unresolved Nuxt/h3 globals.

Known gaps, asserted as they behave today:

- Auto-imported calls link straight to the definition in `server/lib` by name; the hop through the
  re-export module is not modelled (it shows as a `references` row from `store.ts`).
- The shadowing parameter `pageSize` is a `variable` without signature or default value.
- `extends Error` stays unresolved (built-in parent).

### Gaps against store.md

The [forms section](../../store.md#forms-validation-and-error-feedback) is only partly met:

- Only the register form renders field-local errors (`is-invalid`, `aria-describedby`).
  Login, account profile and addresses, checkout, returns and the admin coupon and policy forms show
  one summary message, or rely on native constraints.
- No form sets `novalidate`, so empty or malformed fields can be stopped by browser tooltips; no
  input gets `aria-invalid="true"`, and focus does not move to the first invalid field.
- Clearing a field error on edit is not implemented or tested.
- The password rule accepts any length of 8 or more digits; the 64-digit maximum is not enforced.
- Browser evidence for invalid submissions at 360 px covers register only.

## Browser evidence

Checked on the built app (`node .output/server/index.mjs`) with Obscura 0.2.9 over CDP at 360, 768,
1024, 1440 and 1920 CSS px.
Pages: catalog, product details, cart, checkout, account, orders, order detail, favorites, admin,
admin coupons, admin
policies and login (60 page/width pairs).
Each pair had no page-wide horizontal overflow, every image loaded and stayed inside
its container, no main-area control under 44 px tall, tables inside `.table-responsive`, and the
navbar toggler only below 1024 px.
At 360 px these interactions passed: nav toggle (`aria-expanded`); unknown coupon rejected, `PLUS15`
applied (total 32.13 EUR);
declined card message; order placed and redirect to the order page; partial return of one Enamel Mug
(refund 12.60 EUR);
register with `abc12345` shows the server message on the field, then `00012345` registers.

Obscura limits (not app bugs): Obscura 0.2.9 has no `HTMLInputElement.defaultValue`, which Vue's
`v-model` reads on text
inputs, so the check injects a test-only shim defining it.
Obscura also does not implement `pattern` constraint validation
or report `inputMode`, so the browser-side password pattern block and the numeric keyboard are
verified only in markup, not in a browser.
Not verified in any browser: keyboard tab order and visible focus (Bootstrap defaults are kept) and
real touch input.

## Official documentation

Versions pinned in `package.json` / `package-lock.json`: Nuxt 4.7.1, Bootstrap 5.3.8.
Nuxt publishes docs per major only
(`/docs/4.x`); Context7's closest indexed release was v4.6.4, and its source docs are linked too.

- Nuxt 4: [server directory](https://nuxt.com/docs/4.x/guide/directory-structure/server), [route
  middleware](https://nuxt.com/docs/4.x/guide/directory-structure/app/middleware),
  [defineNuxtRouteMiddleware](https://nuxt.com/docs/4.x/api/utils/define-nuxt-route-middleware),
  [useFetch](https://nuxt.com/docs/4.x/api/composables/use-fetch),
  [useRequestFetch](https://nuxt.com/docs/4.x/api/composables/use-request-fetch),
  [useState](https://nuxt.com/docs/4.x/api/composables/use-state), [error
  handling](https://nuxt.com/docs/4.x/getting-started/error-handling),
  [auto-imports](https://nuxt.com/docs/4.x/guide/concepts/auto-imports), [docs source at
  v4.6.4](https://github.com/nuxt/nuxt/tree/v4.6.4/docs)
- Bootstrap 5.3: [navbar](https://getbootstrap.com/docs/5.3/components/navbar/), [forms
  validation](https://getbootstrap.com/docs/5.3/forms/validation/),
  [tables](https://getbootstrap.com/docs/5.3/content/tables/),
  [grid](https://getbootstrap.com/docs/5.3/layout/grid/)
- Vue 3: [form input bindings](https://vuejs.org/guide/essentials/forms.html)
- Node.js 24: [`node:sqlite`](https://nodejs.org/docs/latest-v24.x/api/sqlite.html),
  [`node:test`](https://nodejs.org/docs/latest-v24.x/api/test.html), [type
  stripping](https://nodejs.org/docs/latest-v24.x/api/typescript.html)
