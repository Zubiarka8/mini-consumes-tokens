# React storefront example

A fictional shop, Pearleye Supply, that follows the shared [storefront
contract](../../store.md), with [`python/django`](../../python/django) as the reference.
The UI is React 19 with React Router 7 on Vite 6.4.6.
The backend is a small Node 24 server: `node:http` for the JSON API and `node:sqlite` for a
persistent database with migrations.
Node runs the server's TypeScript directly through type stripping, so there is no backend build
step.
Payments, shipping and email are simulated in process.

## Run it

Needs Node 24 or newer (`node:sqlite` is still marked experimental there, so the scripts hide
its warning).

```sh
npm install
# or STORE_DEMO_PASSWORD=…; without either, a password is generated and printed once
npm run seed -- 'choose-a-password'
# API on http://127.0.0.1:8787, database in data/store.sqlite3
npm run api
npm run dev                            # UI on http://localhost:5173, proxies /api to the server
```

`npm start` builds the UI into `dist/` and serves both the UI and the API from the Node server.
`STORE_DB` and `PORT` change the database path and the port.

Demo accounts (all `@storefront.example`, same password): `maria.manager` (manager),
`sam.support` (support), `alice` (customer, with a delivered order you can return from), `bruno`
(customer with the Plus membership).
The test card is `4242 4242 4242 4242`, and `4000 0000 0000 0002` is declined.
Coupons: `WELCOME10`, `PLUS15` (members), `BIG20` (subtotal 100 and up), `EXPIRED5`.

## Layout

| Path                                      | Role                                                                                                           |
| ----------------------------------------- | -------------------------------------------------------------------------------------------------------------- |
| `server/db.ts`                            | Opens SQLite, applies versioned migrations, provides the nested `transaction` helper and `HttpError`           |
| `server/accounts.ts`                      | scrypt passwords, sessions, role guard, addresses with exactly one default                                     |
| `server/catalog.ts`                       | Search, filters, sort, pagination, favorites, and `moveStock`, the only code that writes stock                 |
| `server/cart.ts`                          | Guest carts (cookie token) and account carts, stock and members-only checks, merge on login                    |
| `server/promotions.ts`                    | Membership plans, coupon rules (each rejection has its own message), pricing                                   |
| `server/payments.ts`                      | `SimulatedGateway` class: charge and refund                                                                    |
| `server/orders.ts`                        | Idempotent checkout, cancellation, shipment state machine, partial returns and refunds, email outbox           |
| `server/services.ts`                      | Re-export module used by the HTTP layer, the seed command and the tests                                        |
| `server/http.ts`, `server/main.ts`        | Route table with per-route permission checks; static hosting of `dist/`                                        |
| `server/seed.ts`                          | Repeatable seed: 3 categories, 12 products, 2 plans, 4 coupons, policies v1 and v2, 4 users, 1 delivered order |
| `src/App.jsx`                             | Routes; `RequireUser` sends anonymous visitors to login and shows 403 for the wrong role                       |
| `src/hooks/`                              | `useSession` (context), `useApi` (loading, error, reload), `useSubmit` (form pending and error state)          |
| `src/pages/`, `src/components/`           | Catalog, product gallery, favorites, cart, checkout, orders, membership, account, admin, status pages          |
| `src/Counter.tsx`, `src/CounterLabel.tsx` | Quantity stepper; kept from the original fixture for its cross-file JSX render relation                        |

Money is stored in integer cents.
SQLite has no row locks, so checkout takes the database write lock with `BEGIN IMMEDIATE` and
reserves stock in product-id order.
The card is charged last, inside the transaction, so a decline rolls everything back.
The confirmation email goes to the `outbox_emails` table after commit.
Writes must be JSON, and the session cookie is `HttpOnly; SameSite=Lax`, so cross-site form
posts are rejected.

## Photos

The product photos are the Django example's Wikimedia Commons files, copied into
`public/photos/` with their [`CREDITS.md`](public/photos/CREDITS.md).
The seed reads the credits from that file.
The product page shows each photo's credit, and the footer links to the full list.
Products without photos (Copper Saucepan) and images that fail to load use `public/placeholder.svg`.

## Styling

[Bootstrap 5.3.9](https://getbootstrap.com/docs/5.3/) is pinned exactly in `package.json`.
`src/main.jsx` imports `bootstrap/dist/css/bootstrap.min.css` from `node_modules`, so Vite
bundles it locally, with no CDN.
Only the CSS is used: the navbar collapse is Bootstrap markup whose `show` class comes from
React state in `Layout.tsx`, so the Bootstrap JS bundle is not loaded.
The menu closes on every route change.

- Navigation: dark `navbar navbar-expand-lg` with `nav-link`s.
  Below 992 px the links sit behind the toggler (`aria-expanded`, `aria-controls`).
- Cards: product and membership cards use `card`, `card-img-top` and `card-body`.
  Images keep a 4:3 ratio with `object-fit: cover`, and catalog images load lazily.
- Forms and tables: `form-label`, `form-control`, `form-select`, `form-check`, `btn` variants,
  and `table` inside `table-responsive`.
- `src/App.css` keeps only what Bootstrap has no component for: the auto-fill card grid, gallery
  thumbnails, filter row, quote list, shipment badge colors, and a 72 rem cap on `.container`.

## Responsive check

`tests/obscura-smoke.mjs` (not part of `npm test`) drives the production build served by `npm
run api` through Obscura over CDP.

```sh
STORE_DB=/tmp/react-smoke.sqlite3 npm run seed -- smoke-pass && npm run build
STORE_DB=/tmp/react-smoke.sqlite3 PORT=8790 npm run api
node tests/obscura-smoke.mjs http://127.0.0.1:8790 smoke-pass   # needs `obscura` on PATH
```

- **Key flow at 360 CSS px, through the real UI:**
  1. The menu is hidden behind the toggler, and the toggler opens it (`aria-expanded="true"`).
  2. The menu's "Log in" link routes to `/login`, and the menu closes.
  3. Logging in as `alice@storefront.example` through the form shows her name in the header.
  4. "Add to cart" on `/products/enamel-mug` makes the header read `Cart (1)`.
  5. After the width pass, the checkout form with the simulated card `4242 4242 4242 4242` lands
     on the new order page, which fits 360 px.
- **Widths 360, 768, 1024, 1440 and 1920 CSS px**, on `/`, `/products/enamel-mug`, `/favorites`,
  `/cart`, `/checkout`, `/account`, `/orders` and `/membership`, all signed in.
  Each page and width is checked for:
  - no page-level horizontal overflow;
  - toggler and collapsed menu below 992 px, inline menu from 992 px;
  - `main` at most 1152 px wide;
  - text at least 12 px;
  - header and `main` controls at least 32 px tall;
  - images inside the viewport, and tables inside a scroller;
  - a visible focus style on the first button;
  - six or more catalog cards, and the cart line present.
- **Result: all 40 page checks and all 8 flow steps pass.** The first run found three faults,
  all fixed:
  - Seven inline links overflowed at 768 px. The collapse breakpoint moved from `md` to `lg`.
  - The container grew to 1320 px.
  - The −/+ quantity buttons were under 32 px. They now use `btn btn-outline-secondary`.

Limits:

- Obscura is not Chromium, so font rasterization and long-tail CSS can differ.
- Form values are set from script and the buttons are clicked with `click()`.
  Real key presses and tab order were not driven, and the focus probe only shows that a focus
  style exists.
- No screenshots are kept.
- Not covered by the browser run: `/orders/:number` at widths other than 360 px, `/account`
  address editing, `/admin`, `/login` signed out at the wider widths, and the cancel and return
  actions.

## Tests

```sh
# tsc over server, UI and tests (this project's only lint step)
npm run typecheck
# from the repository root, for the indexing test
cargo build -p mct-cli
# flow tests + indexing test; MCT_CLI=… points at another binary
npm test
```

`tests/store.test.ts` covers seeding, search and filters, registration and login, addresses,
favorites, cart stock and members-only rules, guest cart merge, coupon rejections, member
pricing, checkout retry with one charge, declined-card rollback, shipment transitions and
cancellation, partial return refunds and restock.
It also starts the HTTP server to check 401, 403 and ownership rules.
`indexing.test.mjs` indexes a temporary copy of the project and asserts exact rows.

Known indexing gaps, asserted as they behave today:

- Long signatures are cut at a fixed width, so `placeOrder`'s return annotation is missing from
  its row.
  Short ones such as `useApi(...): Resource<T>` keep it.
- A named import such as `import { Layout } from './components/Layout'` gives one resolved
  import row and one `ambiguous` row whose candidates are the module and the component.
- `extends Error` is recorded as `unresolved`, because the base is a built-in.
  The project has no internal class hierarchy.
- React has no templates, so JSX `renders` relations (`App` → `Layout`, `Counter` →
  `CounterLabel`) stand in for template links.

## Dependency audit

`npm audit` reported 0 vulnerabilities after Vite was raised from 6.0.0 to 6.4.6 (exact pin,
same major; `@vitejs/plugin-react` 4.3.4 accepts it). 6.0.0 was flagged for dev-server
advisories only: cross-origin requests to the dev server (GHSA-vg6x-rcgg-rjx6, and
GHSA-67mh-4wv8-2f99 through esbuild 0.24, now 0.25.12), `server.fs.deny` bypasses, WebSocket
file read and Windows `launch-editor` issues.
The production build does not ship the dev server.
Keep `npm run dev` bound to localhost; a new advisory needs a new `npm audit`.

## Official documentation

Context7 was not reachable while this was written, so these are the publishers' sites.
React and React Router publish only "latest" docs, which cover the pinned majors.

- React 19: <https://react.dev/reference/react>
- React Router 7 (declarative mode): <https://reactrouter.com/start/declarative/routing>
- Bootstrap 5.3: [Vite guide](https://getbootstrap.com/docs/5.3/getting-started/vite/),
  [navbar](https://getbootstrap.com/docs/5.3/components/navbar/),
  [cards](https://getbootstrap.com/docs/5.3/components/card/),
  [forms](https://getbootstrap.com/docs/5.3/forms/overview/),
  [tables](https://getbootstrap.com/docs/5.3/content/tables/#responsive-tables),
  [breakpoints](https://getbootstrap.com/docs/5.3/layout/breakpoints/).
  Navbar collapse markup checked through the Context7 CLI (`npx ctx7 docs
/twbs/bootstrap/v5.3.8`, the newest 5.3 indexed; 5.3.9 is a patch release with the same
  markup).
- Vite 6: <https://v6.vite.dev/config/server-options#server-proxy>,
  [security](https://github.com/vitejs/vite/security/advisories)
- Node.js 24 `node:sqlite`: <https://nodejs.org/docs/latest-v24.x/api/sqlite.html>
- Node.js 24 TypeScript type stripping: <https://nodejs.org/docs/latest-v24.x/api/typescript.html>
- Node.js 24 test runner: <https://nodejs.org/docs/latest-v24.x/api/test.html>
- TypeScript 5.9 `erasableSyntaxOnly`: <https://www.typescriptlang.org/tsconfig/#erasableSyntaxOnly>
