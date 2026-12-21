# Next.js storefront example

A fictional shop, Northwind Supply, that implements the [storefront contract](../../store.md) with
the Next.js App Router.
It runs locally with no accounts or external services: data lives in SQLite through Node's built-in
`node:sqlite`, payments are simulated in process and mail goes to an `outbox` table.

## Run it

Needs Node 24 or newer.

```sh
cd examples/javascript-typescript/nextjs
npm ci
# omit the variable to generate one, printed once
STORE_SEED_PASSWORD=choose-a-password npm run seed
npm run build && npm start                           # http://localhost:3000
```

`npm run seed` rebuilds `data/store.db` (ignored by git; `STORE_DB` picks another path) with the
same catalog every time: three categories, twelve products (one out of stock, two members-only), the
Basic and Plus plans, four coupons (`WELCOME10`, `SAVE5`, `MEMBERS15`, expired `SPRING20`), return
policies v1 (inactive) and v2 (active), and one delivered order for the customer, dated a few days
before the seed so its return window is open.

| Account              | Role                                                        |
| -------------------- | ----------------------------------------------------------- |
| `customer@shop.test` | Customer with the delivered sample order                    |
| `member@shop.test`   | Customer with a Plus membership                             |
| `support@shop.test`  | Support: sees every order, advances shipments               |
| `manager@shop.test`  | Manager: also restock, returns, coupons and return policies |

Simulated cards: any 12 to 19 digits are approved; a number ending in `0002` is declined.

## How it is built

- `lib/` holds the shop logic as plain TypeScript, which Node runs directly in the tests: `db.ts`
  (connection, migrations, `transaction`), `auth.ts`, `catalog.ts`, `cart.ts`, `pricing.ts`
  (`CouponRule` class, `quote`, pro-rata refund maths), `orders.ts` (checkout, shipment transitions,
  cancellation, returns), `account.ts`, `admin.ts`, `inventory.ts`, `payments.ts`, `mail.ts` and
  `seed.ts`.
  `products.ts` is the re-export module the pages and JSON route use.
  `errors.ts` defines `StoreError` and one subclass per kind of rejection.
- `lib/session.ts` is the only module that touches Next.js request APIs (`cookies`, `redirect`,
  `forbidden`).
  `app/actions.ts` holds every form's Server Action.
  Each action redirects back with a `notice` or `error` message, so forms also work without client
  JavaScript.
- Checkout runs in one `BEGIN IMMEDIATE` transaction.
  It reads cart lines in product-id order, decrements stock with a guarded `UPDATE`, writes the
  order and a stock movement per line, and charges last, so a declined card rolls everything back.
  Each rendered checkout form carries a random idempotency key, and a retry with the same key
  returns the first order without a second charge.
  The confirmation mail is written after commit.
  SQLite locks the whole database for a write transaction, so the fixed order is what keeps the code
  safe to port to a row-locking database.
- Returns use the policy version stored on the order.
  The refund is each line's paid share (discounts spread pro rata), minus that version's restocking
  fee, capped at what is still refundable.
  Approval restocks the items and records a refund payment.
- Another customer's order returns 403 (`forbidden()` with `experimental.authInterrupts`).
  Protected pages redirect guests to `/login?next=…`.
- Styling uses Tailwind CSS 4.3.5, compiled at build time through `@tailwindcss/postcss` and bundled
  locally.
  A few `@apply` component classes in `app/globals.css` (`btn`, `field`, `panel`) keep forms
  consistent.

Product photos are the Wikimedia Commons files from the Django example, bundled in `public/photos/`
with authors and licenses in [`public/photos/CREDITS.md`](public/photos/CREDITS.md) (also linked
from every page footer).
They render through `next/image` with `sizes`, so each width gets its own resized file.
The product page gallery uses `?image=N`, and out-of-range values show the first photo.
The copper saucepan has no photo and falls back to `public/icon.svg` with descriptive alt text.

## Tests

```sh
npm test                                         # 18 functional tests on an in-memory database
MCT_CLI=/path/to/mct-cli npm run test:index      # defaults to the repository's target/debug/mct-cli
```

The functional tests cover registration and login rejections, default addresses, favorites, cart
stock and members-only rules, guest cart merge capped at stock, each coupon rejection message,
checkout retry without a second charge, decline rollback, membership pricing, stock movements,
shipment transitions, cancellation and partial returns across policy versions.

`indexing.test.mjs` copies the sources (without `node_modules`, `.next`, `data`, `public` and
generated files) to a temporary directory, indexes the copy and asserts exact rows.
It covers definitions with signatures and return annotations, a module global `locale` shadowed by a
parameter of `formatPrice`, cross-file calls into `moveStock`, the `StoreError` hierarchy, import
edges through the `lib/products.ts` re-export, and the App Router entry points.
Known gap, asserted as it behaves today: `rule.assertValid(...)` in `checkout` is reported as
`ambiguous` because `rule` is typed `CouponRule | null`.
The intended result is `resolved`.
Next.js has no template files, so template links do not apply.

## Responsive check

The production build (`next start`) was driven through Obscura over CDP at 360, 768, 1024, 1440 and
1920 CSS px.
It covered home, catalog, filtered catalog, product details with gallery, login, cart with checkout
form, account, favorites, order list, order detail and admin (manager).
No screen had page-wide horizontal overflow (`scrollWidth` equals the viewport, and no element ends
past the right edge outside the scrolling order table).
Images stay inside their containers at a 4:3 box.
Interactive controls are at least 44 px tall; the only smaller ones are 20 px checkboxes and radios,
which sit inside 44 px labels.
At 360 px the menu collapses into a `<details>` toggle that opens six links.

One flow ran at 360 px through real form submissions: guest add to cart, wrong password, login with
guest cart merge, expired coupon, declined card, checkout with `WELCOME10`, cancellation and a
customer opening `/admin` (403).
Not verified in a browser: keyboard tab order and visible focus.
Obscura did not move focus on a synthetic Tab key, so keyboard support rests on native elements and
the `focus-visible` styles.

## Official documentation

Pinned in `package.json`: Next.js 15.5.31, React 19.1.10, Tailwind CSS 4.3.5, TypeScript 5.9.3.
Next.js serves only the latest docs on nextjs.org, so the version-matched source is the docs folder
at the release tag.
React and Tailwind publish only current docs.

- Next.js 15.5 docs at the tag: [docs/ at
  v15.5.31](https://github.com/vercel/next.js/tree/v15.5.31/docs).
  Current site: [App Router](https://nextjs.org/docs/app), [Server Actions and
  forms](https://nextjs.org/docs/app/guides/forms),
  [`cookies`](https://nextjs.org/docs/app/api-reference/functions/cookies),
  [`redirect`](https://nextjs.org/docs/app/api-reference/functions/redirect),
  [`forbidden`](https://nextjs.org/docs/app/api-reference/functions/forbidden) and
  [`authInterrupts`](https://nextjs.org/docs/app/api-reference/config/next-config-js/authInterrupts),
  [`Image`](https://nextjs.org/docs/app/api-reference/components/image), [route
  handlers](https://nextjs.org/docs/app/api-reference/file-conventions/route)
- React 19: [react.dev reference](https://react.dev/reference/react)
- Tailwind CSS v4: [installation with
  PostCSS](https://tailwindcss.com/docs/installation/using-postcss), [responsive
  design](https://tailwindcss.com/docs/responsive-design), [functions and directives
  (`@apply`)](https://tailwindcss.com/docs/functions-and-directives)
- Node.js 24: [`node:sqlite`](https://nodejs.org/docs/latest-v24.x/api/sqlite.html), [TypeScript
  type stripping](https://nodejs.org/docs/latest-v24.x/api/typescript.html), [test
  runner](https://nodejs.org/docs/latest-v24.x/api/test.html),
  [`crypto.scrypt`](https://nodejs.org/docs/latest-v24.x/api/crypto.html#cryptoscryptsyncpassword-salt-keylen-options)

### Sources and skills used

- Context7 was not available as an MCP server in this runtime, so it was queried through its CLI
  (`npx ctx7 docs`).
  Queries: `/vercel/next.js` for `forbidden()`, `authInterrupts` and async `cookies()`, answered
  from the Next.js docs at tag v15.5.28 (the closest indexed 15.5 release);
  `/tailwindlabs/tailwindcss.com` for the v4 PostCSS setup (`@tailwindcss/postcss`, `@import
"tailwindcss"`).
  Everything else follows the pages linked above.
- Skills searched with `npx skills find` (none installed): `nextjs app router` found
  `wshobson/agents@nextjs-app-router-patterns` (36.1K installs); `tailwind v4` found
  `secondsky/claude-skills@tailwind-v4-shadcn` (8.5K, shadcn-specific); `node test runner` found
  only skills under 20 installs.
  None filled a gap the local skills did not already cover.
  Local skills used: `mct-guide`, `frontend-ui-engineering`, `git-workflow-and-versioning`,
  `obscura`, `lean-build`, `ponytail`.
