# Storefront contract

Shared requirements for every storefront example. [`python/django/store`](python/django/store) is the reference implementation; copy its behavior, not its code.

## Scope

A fictional shop that runs locally through the framework's normal entry points. Payments, shipping and notifications are simulated in process. All data is fictional and deterministic.

## Roles

| Role     | Permissions                                                               |
| -------- | ------------------------------------------------------------------------- |
| Guest    | Browse, search, cart, register, log in                                    |
| Customer | Own profile, addresses, favorites, orders, cancellations and returns only |
| Support  | View any order; advance shipments                                         |
| Manager  | Full admin: catalog, stock, shipments, return approval, coupons, policies |

Another customer's record returns 403 (or 404); anonymous access to protected pages redirects to login.

## Workflows

- **Accounts:** registration with unique email, login/logout, profile, addresses with exactly one default.
- **Catalog:** categories; search on name and description; category, in-stock and sort filters; pagination. Cards show photo, title, price and short description and link to a product page with gallery, description, price, stock and quantity.
- **Images:** bundled locally with recorded provenance, alt text and a placeholder fallback.
- **Favorites:** add and remove from catalog and product pages; signed-in users have a favorites page; stored per account; guests see a login action.
- **Inventory:** stock never negative; every change is a stock movement with a reason (sale, cancellation, return, restock).
- **Cart:** guest and signed-in carts; add with stock and members-only checks and visible feedback; update, remove, empty; guest cart merges into the account cart on login, capped at stock.
- **Membership:** plans with discount and free shipping; join with a simulated payment; members-only products and coupons.
- **Coupons:** percent or fixed; validity window, minimum subtotal, members-only, usage limit, once per customer; each rejection has its own message.
- **Checkout:** one transaction; lock stock rows in a fixed order; reserve stock; charge last; a decline rolls back. A per-form idempotency key makes retries return the first order without a second charge. Confirmation email goes to a local backend after commit.
- **Orders:** history, detail, cancellation (only before dispatch) with stock release and full refund.
- **Shipping:** pending → packed → in transit → delivered, or cancelled before transit; invalid moves rejected; every move is a tracking event; a tracking number appears in transit.
- **Returns:** partial returns per line, only after delivery and inside the window of the policy version stored on the order; refunds are pro rata to discounts, minus the policy's restocking fee, never above what was paid; approval restocks.
- **Admin:** search and filters, restock, shipment actions, return approve/reject.

## Seed data

A repeatable command creates the same catalog (three categories, twelve products including out-of-stock and members-only items), two membership plans, the four coupons, return policies v1 (inactive) and v2 (active), the four role users and one delivered sample order. Passwords come from an argument or environment variable, otherwise are generated and printed once; never commit real credentials. Seeded passwords follow the demo password policy below: a non-compliant value is refused, and a generated one is all digits.

## Quality bar

- Persistence with migrations; validation at forms and models; transactions around multi-row changes.
- Real pages with empty, error and status states, plus 403 and 404 pages.
- Distinct modules with cross-file imports and a re-export module, classes and methods, parameters with defaults, return annotations, module globals shadowed by locals or parameters.
- Functional tests for success and rejection paths, authorization, cart merge, favorites, checkout retry, inventory, shipment transitions and partial return.

## Forms, validation and error feedback

Every form shows what went wrong on the page itself. A rejected submission keeps the form open, and the browser and the server apply the same rules.

- **Visible errors:** a malformed or empty field gets an explicit message next to it, written into the page. Do not rely on browser validation tooltips: they are easy to miss, and some embedded browsers never show them. Use `novalidate` or the framework's equivalent, and render the messages yourself.
- **Accessible markup:** each field error has an id that the input's `aria-describedby` points to, and the input gets `aria-invalid="true"`. A short summary in a `role="alert"` region announces the failure, and focus moves to the first invalid field.
- **Stale messages:** editing a field clears its error. The summary goes once no field error is left, and a new submission replaces any earlier message.
- **Kept input:** non-sensitive input such as name and email stays after a rejection. A password field is cleared after a credentials failure.
- **Login:** format problems are field errors. A valid-shaped email with an unknown account, or a wrong password, gets one generic message ("Email or password is incorrect.") with the same status. It never says which part was wrong or whether the account exists.
- **Demo password policy (local example only):** sign-up and any password change accept 8 to 64 ASCII digits (`0-9`), kept as a string so leading zeros survive. Letters, spaces, signs, separators and non-ASCII digits are rejected with a message naming the rule. The input is masked (`type="password"`) with `inputmode="numeric"`, and a confirmation field, where present, must match. Accounts from an older seed with a non-digit password are re-seeded (the seed command resets demo passwords); each app README says how it handles them. This is a demo convenience, not a recommendation for real systems.
- **Server rules:** field, domain and business rules (stock, quantities, coupon windows, address ownership, return quantities, role and ownership checks) run on the server too. A rejected request gets a structured 4xx answer with per-field details where a field is at fault, and writes nothing. Generic network and server failures show a fallback message instead of failing silently.
- **Evidence:** browser tests submit invalid values at 360 CSS px and assert the visible text, then correct the input and succeed. API or functional tests cover malformed, unknown, wrong and valid cases.

## Styling and responsive layout

- **Styling library:** use a UI styling library that fits the stack, such as Tailwind CSS or Bootstrap. Pin its exact version in the manifest or lockfile and bundle it locally (no CDN). Apply it visibly in the shared layout, navigation, product cards and forms. Custom CSS only fills gaps.
- **Mobile-first layouts:** every page works on phones, tablets, and small and large monitors. Navigation collapses on narrow screens; grids, galleries and forms reflow; wide screens keep a deliberate maximum content width instead of stretching text edge to edge.
- **Acceptance at 360, 768, 1024, 1440 and 1920 CSS px** for navigation, catalog and product details, cart, checkout, and account and order pages:
  - no page-wide horizontal overflow; wide tables scroll inside their own container or reflow;
  - images scale to their container and keep their aspect ratio;
  - text stays readable, and controls work by touch (comfortable target size) and by keyboard (visible focus, logical order).
- **Evidence:** verify in a real browser (Obscura where available) and record each width and screen checked in the app README or the change report. When a browser check is blocked, list the exact screens and interactions left unverified instead of claiming coverage.

## Indexing checks

Each example has an indexing test that copies the project to a temporary directory, indexes it and asserts exact rows for:

- function and method definitions with location, signature and return annotation;
- the same name in different scopes (a global and shadowing parameters);
- resolved calls within a file and across files;
- class hierarchy;
- import edges, including the re-export module;
- template links from views, where supported.

Unsupported cases are asserted as they behave today, with the intended result in the test and the README, instead of claiming coverage.

## Storefront inventory

Each storefront lives at `<language>/<library>/store/`.

### JavaScript and TypeScript

- Angular (not yet published)
- Astro (not yet published)
- [Express](javascript-typescript/express/store/)
- Next.js (not yet published)
- Nuxt (not yet published)
- React (not yet published)
- Svelte (not yet published)
- Vue (not yet published)

### Python

- [Django](python/django/store/)
- [Flask](python/flask/store/)

### PHP

- Laravel (not yet published)

### Java

- Spring Boot (not yet published)

### C#

- ASP.NET Core (not yet published)

### Kotlin

- Ktor (not yet published)

### Rust

- Axum (not yet published)

### Go

- Gin (not yet published)

## Resources

- Read the pinned versions in the project's manifest or lockfile (`requirements.txt`, `package.json`, `package-lock.json`, …) before using a framework API.
- When unsure, check official documentation for that version: through Context7 if it is available, otherwise the publisher's site directly. Prefer version-matched URLs where the publisher offers them (for example `docs.djangoproject.com/en/5.2/`), and note in the README when only "latest" docs exist.
- Each app README lists the official docs it relies on, for its pinned version, including its styling library. Django: [`python/django/store/README.md`](python/django/store/README.md#official-documentation). Flask: [`python/flask/store/README.md`](python/flask/store/README.md#official-documentation). Express: [`javascript-typescript/express/store/README.md`](javascript-typescript/express/store/README.md#official-documentation).
