# PHP store indexing project

A dependency-free PHP 8.1+ store fixture for MCT, based on the shared
[store blueprint](../../projects/store/README.md). Payments and inventory are
simulated in memory; this is not a production application.

## Run and test

From this directory:

```sh
php run.php products php
php run.php demo-order
php tests/run.php
```

The test script checks browsing, totals, checkout, out-of-stock and declined
payment, cancellation, return, invalid transitions and reporting. Every run
starts with fresh in-memory data.

## Structure and scope

```text
store/
├── bootstrap.php       # Namespace autoloader
├── run.php             # Sample command-line application
├── src/
│   ├── Cart/           # Cart items and totals
│   ├── Catalog/        # Products and repository interface
│   ├── Inventory/      # Stock reservation and release
│   ├── Order/          # Checkout and order lifecycle
│   ├── Payment/        # Gateway interface and fake implementation
│   └── Reporting/      # Sales totals
├── tests/run.php       # Dependency-free behavioral tests
├── edge_cases/         # Isolated scope, types and inheritance fixture
└── expected-index/     # Hand-written indexing targets
```

The PHP project is deliberately smaller than the Python implementation. It
does not implement customers, identity, shipping, discounts, notifications or
persistence. Returning an order is allowed immediately after payment; there is
no shipment state. Amounts use integer cents, without tax or currency handling.

## MCT coverage

See [expected indexing cases](expected-index/README.md) for selected symbols,
implementation relationships and calls. These cases are targets, not verified
results; no automatic MCT comparison is currently provided.

The isolated scope and inheritance fixture has also been indexed and inspected;
the expected-index document records what was and was not checked.
