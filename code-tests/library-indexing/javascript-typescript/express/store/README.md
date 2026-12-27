# Express storefront

A fictional shop built with Express 5.3 and EJS templates on Node: accounts with roles, catalog
search and filters, credited product photos with a gallery, favorites, guest and member carts,
memberships, coupons, idempotent checkout, shipment tracking, cancellations, partial returns and
refunds. Payments, shipping and email are simulated in process.
It implements the shared contract in [`store.md`](../../../store.md) (reference:
[`python/django/store`](../../../python/django/store)) and doubles as an indexing fixture for MCT.
It has its own domain layer and form rules under `src/`, behind the server-rendered Express layer
(routers, controllers, middleware, EJS views) and a small JSON API.

## Run it

Node 24 or newer (uses the built-in `node:sqlite`).

```sh
cd code-tests/library-indexing/javascript-typescript/express/store
npm ci --ignore-scripts
npm run seed -- --password 04681357   # 8-64 digits; repeatable, resets the demo data
npm start                             # http://localhost:3000
```

The database is `data/store.db`, or the path in `STORE_DB`; migrations run when it opens.
Without `--password` the seed uses `STORE_DEMO_PASSWORD`, or prints a generated 10-digit password
once. `PORT` and `SHUTDOWN_TIMEOUT_MS` are optional; `SIGTERM` and `SIGINT` close the server.
A password that is not 8 to 64 ASCII digits is refused, so an older seed with a non-digit
password must be re-seeded (the seed resets demo passwords).
Node prints an `ExperimentalWarning` for `node:sqlite`; it is harmless.

## Demo users and roles

| Email                              | Role                  | Can                                                |
| ---------------------------------- | --------------------- | -------------------------------------------------- |
| `maria.manager@storefront.example` | Manager               | `/admin`: restock, return approval, coupons        |
| `sam.support@storefront.example`   | Support               | View any order, advance shipments                  |
| `alice@storefront.example`         | Customer              | Owns a delivered sample order that can be returned |
| `bruno@storefront.example`         | Customer, Plus member | Discount, free shipping, members-only products     |

Test card `4242 4242 4242 4242`; a card ending in `0002` is declined.

## Layout

| Path                           | Responsibility                                                                                                                                  |
| ------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| `src/app.js`                   | `createApp(db)`: view engine, static files, session middleware, routers, 404/500                                                                |
| `src/routes/*.js`              | One router per area; each route passes an imported controller function                                                                          |
| `src/controllers/*.js`         | Read the form or query, call the domain, render a view or redirect (303)                                                                        |
| `src/middleware/`              | Session and cart loading, login and role guards, error pages                                                                                    |
| `src/domain/*.js`              | `node:sqlite` store, migrations, accounts, catalog, cart, checkout, orders, returns                                                             |
| `src/domain/services.js`       | Re-export module the controllers and tests import from                                                                                          |
| `src/api/*.js`                 | JSON API under `/api`: router factories, body validation and JSON errors                                                                        |
| `src/domain/productService.js` | Service factory the API receives, over the class in `productRepository.js`                                                                      |
| `src/config.js`                | Port, database path and shutdown timeout from the environment                                                                                   |
| `src/shared/`                  | Field rules and money formatting, also served to the browser                                                                                    |
| `views/`, `views/partials/`    | EJS pages; `field.ejs` and `summary.ejs` render labelled inputs and error summaries                                                             |
| `public/js/forms.js`           | Browser-side validation with the same rules as the server                                                                                       |
| `public/js/quantity-field.js`  | jQuery plugin `$.fn.quantityField`: minus and plus buttons around quantity inputs (progressive enhancement, capped by `data-max`)               |
| `public/js/stock-check.js`     | Optional "Check stock now" button on the product page: `$.getJSON` of read-only `GET /stock/:slug` (`stockLevel` in `src/routes/products.js`)   |
| `public/js/cart-stock.js`      | Optional "Check stock now" button on the cart: `axios.get` of the same read-only `GET /stock/:slug`; it only reports and never changes the cart |
| `src/server.js`                | Starts the server, or seeds with `seed`                                                                                                         |

Checkout takes SQLite's write lock (`BEGIN IMMEDIATE`), reserves stock in product-id order and
charges last, so a declined card rolls everything back. A hidden idempotency key makes a resubmitted
form return the first order without a second charge.

## JSON API

`GET /api/products` (`q`, `category`, `page`), `GET /api/products/:slug` and
`GET /api/products/:slug/images` are public. `POST /api/products` needs a signed-in manager and an
`application/json` body with `slug`, `name`, `description`, `category` and `price_cents`; the new
product has no stock until a restock. Errors are JSON `{ error, details }`, and a 500 hides the
cause.

## Forms and errors

Every form has `novalidate` and renders its own messages: each field error has an id referenced by
the input's `aria-describedby` and the input gets `aria-invalid="true"`; a `role="alert"` summary
announces the failure and focus moves to the first invalid field. Editing a field clears its error,
non-sensitive input is kept, and password and card fields are cleared. The server applies the same
rules (`src/shared/validation.js`, loaded by the browser from `/shared/`), answers 4xx and writes
nothing. Login format problems are field errors; an unknown account and a wrong password both get
"Email or password is incorrect." with the same status. Passwords are 8 to 64 ASCII digits.

## Styling and images

[Bootstrap 5.3.9](https://getbootstrap.com/docs/5.3/) is pinned in `package.json` and served from
`node_modules` at `/vendor/bootstrap` (no CDN); `public/css/site.css` only frames photos.
Photos are freely licensed images from Wikimedia Commons shared with the other storefronts, with
authors and licenses in [`public/photos/CREDITS.md`](public/photos/CREDITS.md). Gallery pages use
`?image=N`; a product without photos falls back to `/icon.svg` with alt text.
Prettier formats the JavaScript, CSS and Markdown. It has no EJS support, so the templates were
formatted directly: start tags with several attributes put one attribute per line, and a check
rendered 30 pages before and after and found identical output apart from whitespace between
table and list elements. A few lines of inline text with `<%= %>` values stay long on purpose.

## Tests

```sh
npm test                                  # domain and HTTP tests (in-memory database)
MCT_CLI=../../../../../target/debug/mct-cli npm run test:index
```

Build the CLI first with `cargo build -p mct-cli` at the repository root. The HTTP tests start the
app on an ephemeral port and cover protected redirects, field and generic login errors, registration,
cart merge, favorites, checkout retry and decline, ownership and roles, a partial return and
restock validation.

`tests/obscura-smoke.mjs` (not part of `npm test`) drives a running server through Obscura at 360,
768, 1024, 1440 and 1920 CSS px: `/`, `/products`, `/products/enamel-mug`, `/cart`, `/checkout`,
`/account`, `/orders`, `/favorites` and `/membership` signed in as Alice (no horizontal overflow,
collapsed navigation below 768 px, `main` at most 1320 px, fonts at least 12 px, controls at least
32 px, images inside the viewport, a visible focus style). At 360 px it also submits empty, letter-only
and malformed login and registration values, checks the visible messages, ARIA attributes, focus and
kept input, corrects them and signs in.

```sh
STORE_DB=/tmp/express-smoke.db npm run seed -- --password 04681357
STORE_DB=/tmp/express-smoke.db PORT=4331 npm start
node tests/obscura-smoke.mjs http://127.0.0.1:4331 04681357   # needs `obscura` on PATH
```

Limits: admin pages, checkout submission and the order forms are covered by the HTTP tests, not by
the browser check; the focus probe calls `focus()` from script; Obscura is not Chromium.

## Known indexing gaps

The last test in `indexing.test.mjs` pins how these behave today; a fix in MCT makes it fail on
purpose. Routes pass handlers as values (`cartRouter.get("/", showCart)`), so the route-to-handler
link is the resolved import edge, not a call.

| Case                                                                            | Today                                                           | Intended                                   |
| ------------------------------------------------------------------------------- | --------------------------------------------------------------- | ------------------------------------------ |
| `placeOrder` called through `export *` in `src/domain/services.js`              | `unresolved`                                                    | Resolved to `src/domain/checkout.js:18`    |
| `include('partials/...')` and `res.render('...')` to `views/**/*.ejs`           | No edge; `.ejs` is an unregistered `other` file                 | Template link from handler or view         |
| `class AppError extends Error`                                                  | `unresolved`                                                    | `external` (built-in)                      |
| `$.getJSON(`/stock/${…}`)` in `checkStock` to `GET /stock/:slug`                | `resolved` call to `stockLevel` (handler in the same file only) | Same                                       |
| `axios.get(`/stock/${…}`)` in `readStock` to `GET /stock/:slug`                 | `resolved` call to `stockLevel` (second caller next to jQuery)  | Same                                       |
| `$('input').quantityField()` in `public/js/quantity-field.js`                   | `ambiguous` (one candidate, `jQuery.fn`)                        | Same: jQuery objects are not proven        |
| `_.map(rows, …)` in `src/domain/catalog.js` (`listProducts`)                    | `external` (Lodash namespace call)                              | Same: never linked to project code         |
| `slugs.map(…)` in `listFavorites` (native array, the control)                   | `unresolved`                                                    | Same: receiver type is not proven          |
| `express()` and `router.get(...)` member calls                                  | `unresolved`                                                    | `external` to `express`                    |
| `products.gallery(…)` through the injected service object (`src/api/images.js`) | `unresolved`                                                    | Resolved to `src/domain/productService.js` |
| `repository.insert(…)` on the injected class                                    | `ambiguous` (receiver, one candidate)                           | Resolved                                   |
| `getProduct` and other names imported through `export *`                        | Listed as external imports                                      | Internal                                   |

## Official documentation

Pinned: `express` 5.3.0, `ejs` 3.1.10, `bootstrap` 5.3.9, `jquery` 3.7.1 (plugin contract: <https://learn.jquery.com/plugins/basic-plugin-creation/>) (exact versions in `package-lock.json`).
`lodash` 4.18.1 (published 2026-04-01, MIT): [`_.map` in the 4.18.1 documentation](https://lodash.com/docs/4.18.1#map), [the 4.18.1 release notes](https://github.com/lodash/lodash/releases/tag/4.18.1) and the [npm package](https://www.npmjs.com/package/lodash/v/4.18.1).
Looked up on the publishers' sites.

`axios` 1.22.0 (latest release when added, MIT, exact pin; the browser bundle `dist/axios.min.js` is served locally at `/vendor/axios`, no CDN). Sources: [`axios.get` and error handling](https://github.com/axios/axios/blob/v1.22.0/README.md), [Axios documentation](https://axios-http.com/docs/intro) and the [npm package](https://www.npmjs.com/package/axios/v/1.22.0). By default Axios rejects a response outside 2xx and resolves with `response.data`, which `public/js/cart-stock.js` relies on.

`public/js/cart-stock.js` is loaded only on a cart with lines. Its "Check stock now" button calls `axios.get(`/stock/${encodeURIComponent(slug)}`)` for each line (same origin, read-only, the route the product page already uses) and reports which lines ask for more than is in stock. It changes nothing: the native quantity, update, remove and checkout forms are unchanged and checkout still validates stock on the server, so without JavaScript nothing is lost. One check runs at a time (`aria-disabled`, still focusable) and the result is in a `role="status"` region. Each request has a 5 second Axios `timeout`: a stalled one is rejected, the status says `Could not check stock. Your cart is unchanged.` and the button works again for a retry ([Axios request config and error handling](https://axios-http.com/docs/req_config)).

`listProducts` in `src/domain/catalog.js` builds the product list with `_.map(rows, (row) => decorate(db, row, user))` (`import _ from "lodash"`). It sits where rows become product objects, and behavior is identical to `rows.map(...)`: nothing changes in the browser. `listFavorites` keeps the native `slugs.map(...)` as the ordinary control for the index.

- [Express 5 API reference](https://expressjs.com/en/5x/api.html),
  [routing](https://expressjs.com/en/guide/routing.html),
  [using template engines](https://expressjs.com/en/guide/using-template-engines.html),
  [writing middleware](https://expressjs.com/en/guide/writing-middleware.html) and
  [error handling](https://expressjs.com/en/guide/error-handling.html)
- [EJS](https://ejs.co/) tags and `include`
- [Bootstrap 5.3 forms](https://getbootstrap.com/docs/5.3/forms/overview/),
  [navbar](https://getbootstrap.com/docs/5.3/components/navbar/) and
  [cards](https://getbootstrap.com/docs/5.3/components/card/)
- [Node 24 `node:sqlite`](https://nodejs.org/docs/latest-v24.x/api/sqlite.html)
