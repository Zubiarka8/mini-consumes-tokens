# Go store indexing expectations

These are manual inspection targets, not a claim that every relationship is supported by MCT.

| Source | Target | Check |
| --- | --- | --- |
| `catalog/catalog.go` | `Product`, `Repository`, `MemoryRepository`, `Find`, `Search` | Struct fields, interface methods, receiver methods and typed parameters/results. |
| `orders/orders.go` | `Checkout`, `Order`, `Place`, `Close`, `Revenue` | Receiver ownership, local variables, multiple return values and calls across packages to repository, stock and gateway. |
| `payment/payment.go` | `Gateway`, `FakeGateway` | Interface and implicit implementation; Go does not use explicit `implements`. |
| `edge_cases/indexing.go` | `StoreCurrency`, `DefaultTaxPercent`, `DisplayPrice` | Package variable, constant, local variables, typed parameters and multiple results. |
| `edge_cases/indexing.go` | `PriceSource`, `StoreItem`, `SaleItem`, `DiscountedPrice`, `Identity` | Interface, fields, embedded struct, promoted call and generic function. Embedding is composition, not a superclass. |
| `cmd/store/main.go` | `main` | Imports, application wiring and calls across files. |

Runtime tests and these indexing targets are independent. Compare actual MCT output with source; syntax or a declared relationship does not guarantee call resolution, implicit interface implementation inference or separate return-expression symbols.

## Manual MCT check

On 2026-12-08, MCT CLI 0.3.2 indexed this project. The isolated fixture exposed the package variable, constant, local variables, interface, structs, methods and generic function. `DisplayPrice` retained its typed parameters and two result types. `type_hierarchy` reported the embedded `StoreItem` as an `extends` relation; in Go this denotes embedding, not class inheritance. `find_calls` for `Place` resolved `Find` and `Charge` to interface declarations and `Reserve` and `Release` to `Stock` methods. This does not establish inference of implicit interface implementations or independent indexing of return expressions.

### Expanded inspection

A forced reindex on 2026-12-08 parsed nine indexed files and recorded 131
symbols, including Markdown; seven Go files contributed source and tests.
The following queries were checked against this fixture:

- `list_symbols` found the `Product` fields, both `Repository` methods,
  receiver methods, parameter and local variables, package variable and
  constant. `find_symbol` retained the `Place` receiver, parameter types and
  `(*Order, error)` results, and the `Identity[T any]` generic signature.
- `get_dependency_graph` for `orders` returned the local `catalog`,
  `inventory` and `payment` files. `find_calls` for `Place` resolved stock
  methods and the repository and payment interface declarations; resolving to
  interface declarations does not establish a concrete implementation.
- `type_hierarchy` resolved `SaleItem` embedding `StoreItem` as an `extends`
  edge. It reported no implementers for `PriceSource`, even though
  `StoreItem` satisfies it implicitly. `find_calls` for `DiscountedPrice`
  reported the promoted `PriceCents` call as ambiguous between the interface
  declaration and `StoreItem` method.
- `find_references` for `StoreCurrency` returned no references despite its
  use in `DisplayPrice`. The function signature records result types, but
  these checks do not establish that return expressions or runtime values are
  separately indexed.

These are observations for this fixture and index version, not a complete
measurement of Go support. No automatic comparison was run.
