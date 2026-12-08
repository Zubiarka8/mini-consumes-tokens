# Go store indexing project

A small, dependency-free Go store based on the [shared blueprint](../../projects/store/README.md). It exercises a multi-package application and Go-specific indexing; it is a fixture, not a production store.

## Run and test

With Go 1.21 or later, from this directory:

```sh
go run ./cmd/store book
go test ./...
```

The command searches sample products and places one order. Tests cover search, checkout, stock, declined payments, cancellation, returns and revenue. Data and payments are simulated in memory. An order has one product and quantity; there is no separate cart, customer, authentication, shipping, tax or persistence. A paid order can be returned without shipment.

## Structure

```text
store/
├── go.mod
├── cmd/store/       # Entry point and application wiring
├── catalog/         # Product, repository interface and memory implementation
├── inventory/       # Stock reservation and release
├── payment/         # Payment interface and fake gateway
├── orders/          # Checkout, transitions, report and behavior tests
├── edge_cases/      # Scope, generics, interface and embedded struct examples
└── expected-index/  # Indexing targets and observations
```

Go has structs and embedding rather than classes and superclass inheritance; interfaces are implemented implicitly. See [indexing expectations](expected-index/README.md) for the exact cases and verification status.
