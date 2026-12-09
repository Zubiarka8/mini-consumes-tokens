# Indexing cases

These are hand-written targets for MCT, not claims about current PHP parser
support. Paths are relative to the store project root.

| Source | Expected result |
| --- | --- |
| `src/Catalog/Product.php` | Class `Product` and its constructor |
| `src/Catalog/ProductRepository.php` | Interface `ProductRepository`, methods `search` and `get` |
| `src/Catalog/InMemoryProducts.php` | Class `InMemoryProducts` implements `ProductRepository` |
| `src/Order/Checkout.php` | Class `Checkout`, methods `place`, `cancel`, `returnOrder`, `reverse` |
| `src/Order/Checkout.php` | `place` calls `Stock::reserve` and `PaymentGateway::charge`; `reverse` calls `refund` and `release` |
| `src/Cart/Cart.php` | Class `Cart` and methods `add`, `items`, `totalCents` |
| `edge_cases/indexing.php` | Global `$storeCurrency`, local `$selectedCurrency` and `$amount`, and field `StoreItem::$price` |
| `edge_cases/indexing.php` | Function `displayPrice(int $cents, ?string $currency = null): string`; global access and its return expression |
| `edge_cases/indexing.php` | `SaleItem::discountedPrice(?int $discount = null): int`, including its call to `priceCents` |
| `edge_cases/indexing.php` | `SaleItem` extends `StoreItem`, which implements `PriceSource` |

The relationships are intended targets; method receiver resolution can be
ambiguous or unresolved. No automated comparison with MCT has been supplied.

## Observed isolated fixture

With `mct-cli 0.3.2`, a temporary project containing only a copy of
`edge_cases/indexing.php` produced 17 symbols. `list_symbols` included the
global, locals, parameters, field, function, interface, classes and methods.
`find_symbol` showed the full declared signature of `displayPrice`.
`type_hierarchy` resolved `SaleItem extends StoreItem` and `StoreItem implements
PriceSource`. These observations do not verify global references, return
expressions, method calls or other files. The Laravel fixture has the same code;
only its introductory comment differs.

## Full project reindex, 2026-12-08

`mct-cli 0.3.2`, checkout `e9511f38` with local changes:
`mct-cli --root code-tests/php/store init` indexed 14 PHP files and two
Markdown files, with 150 symbols in total. Queries against that index found:

- The 17 fixture symbols, both typed signatures and the resolved
  `SaleItem -> StoreItem -> PriceSource` hierarchy.
- `discountedPrice` calls `priceCents` with a resolved target; `max` is external.
- `InMemoryProducts` implements `ProductRepository`, resolved across files;
  `get(string $id): Product` retains its signature.
- `Checkout::place` includes calls to `reserve` and `charge`, both reported
  ambiguous; `totalCents` resolves. These are not verified resolved edges.
- `find_references` for `storeCurrency` returned no references despite its
  explicit `global` use. Return expressions were not independently checked.

These are selected manual queries, not an automated comparison of every target.
