# Vue storefront example

A fictional shop ("Larder & Ledger") that follows the [storefront contract](../../store.md),
built with Vue single-file components, Vue Router, Pinia and Vite.
It talks to a local JSON API backed by SQLite through Node's built-in
[`node:sqlite`](https://nodejs.org/docs/latest-v24.x/api/sqlite.html), so the backend has no
extra dependencies.
[`python/django`](../../python/django) is the reference implementation.

## Run it

Needs Node 22.13 or newer (tested on 24.12; Node prints an experimental warning for `node:sqlite`).

```sh
cd examples/javascript-typescript/vue
npm install
# 8-64 digits; or STORE_DEMO_PASSWORD=…; else 10 digits are generated and printed once
npm run seed -- --password '04681357'
npm run dev                                     # http://localhost:5173: API and Vite in one process
```

Demo users (all with the seeded password): `maria.manager@storefront.example` (manager),
`sam.support@storefront.example` (support), `alice@storefront.example` (customer, with a
delivered order) and `bruno@storefront.example` (Plus member).
The database lives in `data/store.db` (ignored by Git; override with `STORE_DB`).
Seeding is repeatable.

Production build: `npm run build && npm start` serves `dist/` and the API from the same Node
process.

Simulated payments: any 16-digit card succeeds except `4000 0000 0000 0002`, which declines.
Confirmation emails go to the `mail_outbox` table.

## Layout

| Path                                                                            | Role                                                                                                             |
| ------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| `server/db.js`                                                                  | Connection, numbered migrations (`PRAGMA user_version`), `BEGIN IMMEDIATE` transactions                          |
| `server/errors.js`                                                              | `AppError` and its subclasses, mapped to HTTP status codes                                                       |
| `server/accounts.js`                                                            | Registration, scrypt passwords, sessions, roles, profile, addresses with one default                             |
| `server/catalog.js`, `server/inventory.js`                                      | Search, filters, pagination, images with placeholder, favorites, stock movements, restock                        |
| `server/cart.js`, `server/promotions.js`, `server/payments.js`                  | Guest and account carts with merge, memberships, coupons, pricing, simulated gateway                             |
| `server/checkout.js`, `server/orders.js`, `server/returns.js`, `server/mail.js` | Idempotent checkout, order access, shipments, cancellation, partial returns, local mail                          |
| `server/services.js`                                                            | Re-export module used by the HTTP layer and tests                                                                |
| `server/http.js`, `server/main.js`, `server/seed.js`                            | JSON routes and cookies, server entry (Vite middleware or `dist/`), seed command                                 |
| `shared/money.js`                                                               | Price formatting shared by server and client                                                                     |
| `src/router`, `src/stores`, `src/composables`, `src/api`                        | Routes with auth/role guards, session and cart stores, data-loading and catalog-filter composables, fetch client |
| `src/views`, `src/components`                                                   | Pages (catalog, product, cart, checkout, orders, account, membership, admin, 403, 404) and shared components     |

Customers only see their own orders (others answer 404); support and managers see all orders and
advance shipments; only managers restock and decide returns.
Anonymous visits to protected pages redirect to `/login?next=…`, and the API answers 401.
Mutating requests must be JSON, and session cookies are `HttpOnly; SameSite=Lax`.

## Product photos

Reused from the Django example: freely licensed Wikimedia Commons photos with authors and
licenses in [`public/photos/CREDITS.md`](public/photos/CREDITS.md), linked from the page footer.
The product page gallery uses plain links (`?image=N`; out-of-range values show the first photo).
The copper saucepan has no photo and uses `public/icon.svg` with descriptive alt text; a broken
image also falls back to it.

## Styling

[Bootstrap 5.3.9](https://getbootstrap.com/docs/5.3/) is pinned exactly.
`src/main.js` imports `bootstrap/dist/css/bootstrap.min.css` from `node_modules` before
`src/style.css`, so Vite bundles both locally, with no CDN.
Only the CSS is used: `AppHeader.vue` binds the collapse's `show` class to a `ref` with
`:class`, so the Bootstrap JS bundle is not loaded.
The menu closes on every route change.

- Navigation: dark `navbar navbar-expand-lg` with `nav-link`s and a skip link
  (`visually-hidden-focusable`).
  Below 992 px the links sit behind the toggler (`aria-expanded`, `aria-controls`).
- Cards: product and membership cards use `card`, `card-img-top` and `card-body`.
  `ProductImage` keeps `width`/`height` attributes, a 4:3 ratio with `object-fit: cover`, and
  lazy loading.
- Forms and tables: `form-label`, `form-control`, `form-select`, `form-check`, `btn` variants,
  and `table` inside `table-responsive`.
- The app's old `row` layout class is now `actions`, because Bootstrap's `.row` is a grid row
  with negative margins.
- `src/style.css` keeps only the card grid, gallery, filter and action rows, status messages,
  totals list and a 72 rem cap on `.container`.

## Responsive check

`tests/obscura-smoke.mjs` (not part of `npm test`) drives the production build through Obscura
over CDP.

```sh
STORE_DB=/tmp/vue-smoke.db npm run seed -- --password 04681357 && npm run build
STORE_DB=/tmp/vue-smoke.db PORT=8791 npm start
node tests/obscura-smoke.mjs http://127.0.0.1:8791 04681357   # needs `obscura` on PATH
node tests/obscura-forms.mjs http://127.0.0.1:8791 04681357   # 360 px form error feedback
```

- **Purchase flow at 360 CSS px, through the real UI:**
  1. The menu is hidden behind the toggler, and the toggler opens it (`aria-expanded="true"`).
  2. The menu's "Log in" link routes to `/login`, and the menu closes.
  3. Logging in as `alice@storefront.example` through the form shows her name in the header.
  4. "Add to cart" on `/products/enamel-mug` makes the header read `Cart (1)`.
  5. After the width pass, `/checkout` has the default address preselected.
     The card field gets the simulated `4242 4242 4242 4242`, "Place order" lands on
     `/orders/:id`, and that page fits 360 px.
- **Widths 360, 768, 1024, 1440 and 1920 CSS px**, on `/`, `/products/enamel-mug`, `/favorites`,
  `/cart`, `/checkout`, `/account`, `/orders` and `/membership`, all signed in.
  Each page and width is checked for:
  - no page-level horizontal overflow;
  - toggler and collapsed menu below 992 px, inline menu from 992 px;
  - `main` at most 1152 px wide;
  - text at least 12 px;
  - header and `main` controls at least 32 px tall, except checkboxes and radios;
  - images inside the viewport, and tables inside a scroller;
  - a visible focus style on the first button;
  - six or more catalog cards, and the cart line present.
- **Result:** all 40 page checks and all 9 flow steps pass.
  Run on 2026-12-16 with Vue 3.5.47 and Vite 6.4.6.

Limits:

- Obscura is not Chromium, so font rasterization and long-tail CSS can differ.
- Values are set from script and fire `input` events for `v-model`, and buttons are clicked with
  `click()`.
  Real key presses, Tab order and the skip link were not driven, and the focus probe only shows
  that a focus style exists.
- No screenshots are kept.
- Not covered by the browser run:
  - `/orders/:id` at widths other than 360 px;
  - `/register`, `/admin` and address editing;
  - `/login` signed out at the wider widths;
  - the declined card, cancel and return flows (the HTTP tests cover those).

## Dependency audit

`npm audit` reports 0 vulnerabilities after two exact-pin raises within the same minor versions:

- **Vite 6.0.0 to 6.4.6** clears the dev-server advisories, including cross-origin requests,
  `server.fs.deny` bypasses, WebSocket file read and Windows `launch-editor` issues.
  It also clears GHSA-67mh-4wv8-2f99, through esbuild 0.24, now 0.25.
- **Vue 3.5.13 to 3.5.47** clears GHSA-g2v6-rqmx-r4w6, an `@vue/server-renderer` attribute-name XSS.
  This app does not server-render, but the package ships with `vue`.

`@vitejs/plugin-vue` 5.2.1 accepts Vite 6.
A fresh `npm ci` from the updated lockfile, then build and tests, passes.

## Forms and error feedback

Login and registration follow the
[`store.md`](../../store.md#forms-validation-and-error-feedback) rules.
The rules live in `shared/validation.js`, imported by both the Vue views and
`server/accounts.js`, so the browser and the API reject the same input with the same text.

- **Why it changed:** before, the login form relied on native `required`/`type="email"` validation.
  A real browser only showed a tooltip and sent nothing, so nothing appeared on the page.
  Obscura does not run native constraint validation at all: `checkValidity()` returns true for
  empty required fields.
  Both forms now use `novalidate` and render their own messages.
- **Field rules:**

  | Field | Rule |
  Message
  |
  | ----------------------- | --------------------------------------------------------- |
  ----------------------------------------------------------------------------------------------------------------

  |
  | Email | required, at most 254 characters, `name@domain.tld` shape | "Enter
  your email address." / "Enter an email address like name@example.com."
  |
  | Password | required, 8-64 ASCII digits | "Use
  digits 0-9 only, with no letters, spaces or symbols." / "Use at least 8 digits." / "Use at
  most 64 digits." |
  | Name (sign-up, profile) | required, at most 80 characters | "Enter
  your name."
  |

- **Password policy:** these rules apply to registration and to login (local demo policy).
  The input is `type="password"` with `inputmode="numeric"`, and the value stays a string, so
  `00012345` keeps its zeros.
  The app has no password-change form, and registration has no confirmation field.
- **Credentials:** a well-formed unknown email and a wrong password both get HTTP 400 `"Email or
password is incorrect."` with no field details.
  The email is kept and the password is cleared.
- **Duplicate email:** a duplicate email at sign-up gets HTTP 409, with the message on the email
  field.
- **Markup:** `src/components/FormField.vue` renders the label, input, hint and error, with
  `aria-invalid` and `aria-describedby` pointing at the error id.
  `useAction` puts the summary in a `role="alert"` paragraph and focuses the first invalid field.
  `clearField` drops a field's error as soon as it is edited, and drops the summary once no
  field error is left.
  Network failures show "Cannot reach the store.
  Check your connection and try again."
- **Older accounts:** the seed refuses a non-digit password ("Demo password: Use digits 0-9
  only…") and generates 10 digits by default.
  A database seeded before this change still holds the old letter passwords.
  Re-run `npm run seed -- --password <digits>`, which resets every demo user's password.
  Accounts you registered yourself with a non-digit password can no longer log in; delete
  `data/store.db` and seed again.
- **Browser check:** `tests/obscura-forms.mjs` runs at 360 CSS px against the production build,
  using the same server as `tests/obscura-smoke.mjs` (`node tests/obscura-forms.mjs <url>
<seeded password>`).
  It submits:
  - an empty login, then a malformed email with letters in the password;
  - a valid-shaped unknown account, then a wrong password, then the correct one;
  - a registration with letters, then 7 digits, then `00012345`.

  It asserts the visible error text, `aria-invalid`, the `aria-describedby` link, focus on the
  first invalid field, stale errors clearing on edit, the email being kept and the password
  cleared, and success after correction.

- **API regressions:** `tests/api.test.mjs` adds two tests.
  One covers malformed, empty, unknown, wrong and valid login.
  The other covers letters, spaces, a sign, Arabic-Indic digits, 7 and 65 digits, leading zeros,
  and a case-insensitive duplicate on registration.
  `tests/store.test.mjs` checks the seed policy.
- **Address form (`/account`):** uses the same pattern, through `validateAddress`.
  Every field is required and at most 100 characters; the postal code is 2 to 10 letters,
  digits, spaces or hyphens; the country is a two-letter code in capitals.
  The API answered 200 and saved `postal_code: "!!", country: "ZZZZ"` before this change.
  Now it answers 400 with per-field details and saves nothing (API test).
  The 360 px browser test covers a bad postal code, then the corrected address saving.
- **Every other writable form** now uses the same pattern (`novalidate`, `FormField` or the same
  `aria-*` markup, a `role="alert"` summary, focus on the first invalid field), with the rule
  shared from `shared/validation.js`:

  | Form | Rule (browser and API)

  | Field |
  | ----- |

  ***

  | ----------------------------- |
  | Profile name | required, at most 80 characters
  | `name` |
  | Add to cart, cart line | whole number; at least 1 (0 removes a cart line); stock and
  members-only answers land on the same field | `quantity` / the line's input |
  | Coupon | empty means none; otherwise up to 32 letters, digits or
  hyphens; each database rejection keeps its own message | `coupon` |
  | Checkout and membership card | 16 digits, spaces allowed; a decline (402) is shown on the
  card field and in the alert | `card_number` |
  | Return request | reason required, at most 500 characters; each line a whole
  number up to what is left; at least one line | `reason`, `item-<id>` |
  | Admin restock | slug in `lowercase-with-hyphens` form; quantity 1 to 1000; an
  unknown slug (404) lands on the slug field | `slug`, `quantity` |
  | Admin order filter | search at most 100 characters; status from the shipment list
  | `q`, `status` |

- **Malformed direct API calls that used to change data:** `PUT /api/cart/:slug` with `""` or
  `null` removed the line (`Number("")` is 0); `POST /api/cart` with a negative quantity lowered
  an existing line; `POST /api/admin/returns/:id` with any decision other than `approve`
  rejected the return.
  They now answer 400 and change nothing.
  A non-array `lines` on a return request answered 500 and now answers 400; a non-string
  shipment note or checkout key is refused.
  Only an explicit `0` removes a cart line, and a missing quantity on add still means 1.
- **Checkout idempotency** is unchanged: a malformed or declined card rolls the transaction
  back, so the same form key places exactly one order once the card is corrected (API test).
- **Evidence:** the API test "malformed direct API calls change nothing and name the field"
  covers every case above and checks the cart, orders, returns, return status, membership and
  stock are unchanged.
  `tests/obscura-forms.mjs` submits each form invalid and then corrected at 360 CSS px, 49
  checks in total, and `tests/obscura-smoke.mjs` still passes.
- **Limits:** the cart quantity input saves on `change`, so the browser test fires `change`
  directly.
  A numeric JSON card number (not a string) is treated as missing.
  Shipment advance, cancel and favorite buttons take no typed input and only rely on server checks.

## Tests

From this directory, after `npm install`:

```sh
# functional tests: services (tests/store.test.mjs) and HTTP (tests/api.test.mjs), 19 tests
npm test
npm run build              # Vite production build, also the compile check for the SFCs
# needs `cargo build --bin mct-cli`
MCT_CLI=../../../target/debug/mct-cli node --test indexing.test.mjs
```

The functional tests use an in-memory database and cover accounts, catalog filters, favorites,
cart stock and members-only checks, guest cart merge, coupon rejections, member pricing,
checkout decline and idempotent retry, inventory movements, authorization (401/403/404),
shipment transitions, cancellation and a partial return.
There is no separate lint or type-check step: the project is plain JavaScript and adding ESLint
or `vue-tsc` would add dependencies the example does not need.

`indexing.test.mjs` indexes a temporary copy and asserts exact rows for definitions with
signatures, a module global shadowed by a parameter (`currency` in `shared/money.js`), resolved
calls within and across files, the `AppError` hierarchy, import edges (including
`server/services.js` and lazy route imports) and SFC template event handlers.

### Known indexing gaps

Asserted as they behave today; the intended result is in the test:

- Calls through a namespace import of the re-export module (`store.getOrder` in
  `server/http.js`) are unresolved; intended: resolved to `server/orders.js:52`.
- Calls inside template interpolations (`{{ formatMoney(...) }}`) are not recorded; only the
  import is.
  Template event handlers (`@click="toggle"`) do resolve.
- Named imports of `useResource` are ambiguous between the function and the same-named module
  `useResource.js`; the call sites themselves resolve.

## Official documentation

Pinned in `package.json` and `package-lock.json`: Vue 3.5.47, Vue Router 4.5.0, Pinia 2.3.0,
Vite 6.4.6, Bootstrap 5.3.9, `@vitejs/plugin-vue` 5.2.1.
Vue, Vue Router and Pinia publish only "latest" docs; Vue 3.5 and Router 4.5 are current there,
while the Pinia site documents v3, so check the v2 branch for differences.

- Vue: [guide](https://vuejs.org/guide/introduction.html), [SFC `<script
setup>`](https://vuejs.org/api/sfc-script-setup.html),
  [composables](https://vuejs.org/guide/reusability/composables.html), [class and style
  bindings](https://vuejs.org/guide/essentials/class-and-style.html), [form input
  bindings](https://vuejs.org/guide/essentials/forms.html), [3.5.47
  changelog](https://github.com/vuejs/core/blob/v3.5.47/CHANGELOG.md)
- Vue Router 4: [navigation
  guards](https://router.vuejs.org/guide/advanced/navigation-guards.html), [lazy loading
  routes](https://router.vuejs.org/guide/advanced/lazy-loading.html)
- Pinia: [core concepts](https://pinia.vuejs.org/core-concepts/), [v2 source and
  docs](https://github.com/vuejs/pinia/tree/v2)
- Bootstrap 5.3: [Vite guide](https://getbootstrap.com/docs/5.3/getting-started/vite/),
  [navbar](https://getbootstrap.com/docs/5.3/components/navbar/),
  [cards](https://getbootstrap.com/docs/5.3/components/card/),
  [forms](https://getbootstrap.com/docs/5.3/forms/overview/), [responsive
  tables](https://getbootstrap.com/docs/5.3/content/tables/#responsive-tables),
  [breakpoints](https://getbootstrap.com/docs/5.3/layout/breakpoints/), [visually
  hidden](https://getbootstrap.com/docs/5.3/helpers/visually-hidden/)
- Context7 CLI (`npx ctx7`): `/vuejs/docs` for `:class` object syntax and `v-model` on native
  inputs, and `/twbs/bootstrap/v5.3.8` for the navbar collapse markup (5.3.9 is not indexed; it
  is a patch release with the same markup).
  The other links above are the publishers' sites.
- Vite 6: [middleware
  mode](https://v6.vite.dev/config/server-options.html#server-middlewaremode), [building for
  production](https://v6.vite.dev/guide/build.html)
- Node.js 24: [`node:sqlite`](https://nodejs.org/docs/latest-v24.x/api/sqlite.html),
  [`node:test`](https://nodejs.org/docs/latest-v24.x/api/test.html),
  [`crypto.scrypt`](https://nodejs.org/docs/latest-v24.x/api/crypto.html#cryptoscryptsyncpassword-salt-keylen-options)
