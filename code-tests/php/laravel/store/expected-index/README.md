# Laravel indexing targets

Hand-written targets below describe the intended source relationships, not
verified MCT results. Paths are relative to the Laravel store root.

| Source | Target |
| --- | --- |
| `routes/api.php` | Four HTTP routes, including `POST /api/orders` and controller methods |
| `app/Http/Controllers/OrderController.php` | Injected `CheckoutService` and calls to `place` and `reverse` |
| `app/Services/CheckoutService.php` | Calls to Eloquent models, database transactions and validation |
| `app/Models/Order.php` | `Order` extends Eloquent `Model`; `product` belongs to `Product` |
| `app/Models/Product.php` | `Product` extends Eloquent `Model`; `orders` has many `Order` records |
| `database/migrations/2026_01_01_000000_create_store_tables.php` | Product and order table declarations and foreign key |
| `edge_cases/indexing.php` | Global `$storeCurrency`, locals `$selectedCurrency` and `$amount`, and field `StoreItem::$price` |
| `edge_cases/indexing.php` | Function `displayPrice(int $cents, ?string $currency = null): string` and its return expression |
| `edge_cases/indexing.php` | `SaleItem::discountedPrice(?int $discount = null): int` calls `priceCents` |
| `edge_cases/indexing.php` | `SaleItem` extends `StoreItem`, which implements `PriceSource` |

Inspect actual resolution with MCT before treating a target as supported. No
automated comparison is provided yet.

The equivalent isolated PHP fixture was indexed with `mct-cli 0.3.2`;
its symbols, one function signature and both inheritance relations were
observed. See the [PHP results](../../../store/expected-index/README.md#observed-isolated-fixture).
The full-project checks below add observations about references and calls.

## Full project reindex, 2026-12-08

`mct-cli 0.3.2`, checkout `e9511f38` with local changes:
`mct-cli --root code-tests/php/laravel/store init` indexed 14 PHP files,
two Markdown files and one XML file, with 103 symbols in total. The fixture's
17 symbols, both signatures and the two resolved inheritance relationships
were found. `discountedPrice` calls `priceCents` with a resolved target;
`find_references` for `storeCurrency` returned no references despite its
explicit `global` use. Return expressions were not independently checked.

`CheckoutService::place` retains its typed signature. The controller's call
to `place` is present but reported ambiguous; its calls to framework helpers
are unresolved. `Product extends Model` is recorded but `Model` is unresolved
in this index, which has no installed Laravel vendor source. These selected
manual queries do not verify every route, migration or Eloquent relationship.
