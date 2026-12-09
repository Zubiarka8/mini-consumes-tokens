# Typescript store indexing fixture

This standalone store follows the [shared blueprint](../../projects/store/README.md).
The JavaScript and TypeScript versions use the same sample products and
independently implement catalog search, checkout, stock, simulated payment,
cancellation, returns and revenue. They have no third-party runtime libraries.
There is no customer account, cart, shipping, tax or persistence. Amounts are
small integer dollars for this fixture, not production currency handling.

## Run and test

With Node.js 24 or newer, from this directory run `node --test tests/*.test.ts`.
The TypeScript tests use Node's built-in type stripping; type checking is a
separate operation. To view the JavaScript page, run `python3 -m http.server`
from `code-tests/` and open `/html/store/`. The HTML page uses the JavaScript
version; TypeScript's matching `src/app.ts` is an indexing and type-checking
fixture and is not served directly to the browser.

## Layout

- `src/catalog.ts`: product type/data, catalog and lookup.
- `src/orders.ts`: payment gateway, checkout, order transitions and reporting.
- `src/app.ts`: page rendering and event handling.
- `tests/`: behavior checks for successful and invalid flows.
- `expected-index/`: representative hand-written indexing expectations.

Run `python3 code-tests/check-web-index.py` from the repository root to compare
representative declarations and calls in MCT. See the expected-index document
for observed resolution and the boundaries of that check.
