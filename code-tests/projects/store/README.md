# Store indexing project blueprint

This document describes a reusable test project for MCT. Implement the same
online-store scenario in different languages to exercise indexing on a
multi-file application. The [Python](../../python/store/README.md) and
[PHP](../../php/store/README.md), [Go](../../go/store/README.md), and [Laravel](../../php/laravel/store/README.md)
projects are concrete examples with different scopes and coverage.

See the [code-tests overview](../../README.md) for the full top-level layout
and where to find or add implementations.

## Context

The application manages a small store: customers browse a catalog, build a
cart, place an order, pay, receive a shipment and may cancel or return an
order. It also exposes a command-line interface, sample data and reports.
Payments and shipping are simulated; the project is a test input, not a
production store.

Use the language's idioms and packaging conventions. Preserve the domain
relationships and indexing cases that matter to the planned comparison; do
not translate syntax mechanically or add dependencies solely to imitate the
Python implementation. Record any intentional differences in the project's
README.

## Logical hierarchy

```text
store project/
├── application                 # Wires services and configuration
├── common/                     # Shared identifiers, errors, money, validation
├── catalog/                    # Products, categories, brands, reviews, search
├── customers/                  # Customers, addresses and preferences
├── identity/                   # Authentication, authorization and sessions
├── inventory/                  # Stock and reservations
├── carts/                      # Cart items and totals
├── pricing/                    # Discounts, coupons and taxes
├── orders/                     # Checkout, order state, cancellation and returns
├── payments/                   # Simulated payment methods and processing
├── shipping/                   # Shipping methods and rates
├── notifications/              # Notification channels and templates
├── persistence/                # Repositories, serialization and snapshots
├── reporting/                  # Reports and presentation of totals
├── interface/                  # CLI, commands, output and sample data
├── edge_cases/                 # Deliberate indexing scenarios
├── tests/                      # Unit, integration and indexing checks
├── expected-index/             # Documented expectations, when supplied
└── scripts/                    # Optional fixture and comparison utilities
```

This is a logical map, not a mandatory filesystem layout. A language may use
packages, modules or project files differently. Keep the executable project
under `code-tests/<language>/`; document its actual tree locally.

## Responsibilities and representative elements

Names below describe roles; adapt them to the language and application. A
project can combine or split modules while keeping the relationships visible.

| Area | Responsibility | Representative elements |
| --- | --- | --- |
| Common | Provide shared values, validation and failures. | Identifier, money amount, validation error, pagination. |
| Catalog | Maintain and search products and related information. | Product, category, brand, review, catalog repository and search service. |
| Customers and identity | Keep customer information and control access. | Customer, address, credentials, session and authorization policy. |
| Inventory and carts | Track available stock and the items selected for purchase. | Stock record, reservation, cart, cart item and quantity. |
| Pricing | Calculate the amount due. | Price, discount, coupon, tax and total calculation. |
| Orders | Coordinate the order lifecycle and its side effects. | Checkout, order, state transition, cancellation and return. |
| Payments and shipping | Model external operations with deterministic local behavior. | Payment method, payment result, shipment and shipping rate. |
| Notifications and reporting | Present the result of activity. | Notification channel, message template, sales report and formatted output. |
| Persistence | Store and retrieve data behind clear boundaries. | Repository interface or equivalent, in-memory implementation and serialization. |
| Interface and application | Compose the application and expose its operations. | Configuration, sample data, entry point and commands. |

## Representative flows

Use the flows below as a shared scenario. Each implementation should state
which are present and how to run or test them. Inputs and outputs may differ
as long as their meaning is documented.

1. **Browse:** load sample products, search or list them, and display a result.
   This connects the interface, catalog service, repository and model files.
2. **Checkout:** create a cart, calculate its total, reserve stock, simulate
   payment and create an order. Verify the total and the resulting order and
   inventory state, including an out-of-stock or declined-payment path.
3. **Cancel:** transition an eligible order and release its reservation or
   reverse its payment where the implementation supports that operation.
   Verify that an invalid transition is rejected.
4. **Return:** record a return for an eligible order and simulate a refund;
   verify the result and any inventory adjustment the implementation promises.
5. **Report or persist:** produce a report from known activity or save and
   restore a documented subset of state. State explicitly which data is not
   persisted rather than implying full storage coverage.

Use fixed sample data and local fakes so tests do not require a network,
credentials, payment provider or installed application dependencies. Avoid
assuming identical runtime behavior where a language implementation makes a
documented, deliberate simplification.

## Relationships to exercise

- Application wiring connects the interface, repositories and domain services.
- Catalog and customer data feed the cart and checkout; pricing calculates
  totals, inventory reserves stock, and payment and shipping process an order.
- Order cancellation or returns interact with inventory and payments;
  notifications and reports observe the resulting domain activity.
- Persistence implementations and shared abstractions provide examples of
  imports, cross-file calls, interfaces or inheritance where idiomatic.

Choose representative expected symbols and relations for each implementation.
Include declarations, module boundaries and cross-file calls, then add
language-specific constructs such as decorators, generics or async only when
they apply. The `edge_cases` area can contain intentional shadowing, unused
code and duplicates; document the expected outcome and keep deliberate cases
distinct from accidental errors.

## Indexing coverage map

Define the exact source locations and expected results for each implementation.
The examples below are targets for tests, not assertions about current parser
support or guarantees of cross-language parity.

| Case | Example in the project | What to check |
| --- | --- | --- |
| Declarations | Product type, checkout function, repository method, constants. | Correct name, kind, file and representative source range. |
| Variables and scope | A module/global variable, a local variable and a class property. | Identify each declaration and its scope where supported; include access to global state and avoid confusing local names with globals. |
| Functions and methods | A function and methods with typed and optional parameters. | Name, ownership, parameter names, declared types and defaults where exposed. |
| Returns | Methods returning a scalar, an object, a nullable value and no value. | Check declared return types separately from return expressions; do not assume runtime values are inferred. |
| Classes and inheritance | A base class, subclass, interface and implementation. | Identify declarations and distinguish extends from implements, including cross-file and external parents. |
| Imports and ownership | Checkout imports an inventory service from another module. | The import and relevant symbol ownership are associated with the right files. |
| Calls and references | Checkout calls pricing and inventory; cancellation releases a reservation. | Expected caller and target appear; record unresolved or ambiguous targets. |
| Type relationships | A storage implementation implements a repository abstraction. | The applicable inheritance or implementation relation is present. |
| Scope and aliases | A local name shadows another name; an import uses an alias. | References do not silently resolve to the wrong declaration. |
| Unused and duplicate code | Deliberate examples isolated in `edge_cases`. | Compare the intended findings with the tool's documented scope and thresholds. |
| Language-specific syntax | Annotations, decorators, generics or async constructs, where idiomatic. | Expected declarations and relations survive the relevant syntax. |
| Invalid input | A separate intentionally malformed fixture, if needed. | A syntax error is reported safely; do not make the main project invalid. |

For relations, record the source and target by file and symbol, the relation
kind and the expected resolution where the tool exposes it. For negative cases,
name the unwanted result explicitly. A successful parse alone does not prove
that calls, types or references were indexed correctly.

## Tests and expected results

Provide focused unit tests and representative integration flows such as
checkout, cancellation and returns. Where the implementation supplies an
expected index, document how it was produced and which symbols or relationships
it checks; distinguish generated expectations from hand-written cases. Run MCT
against the project root and compare the selected results, recording actual
limitations without assuming every language has the same parser support.

Keep the project's own behavioral tests separate from indexing checks: the
former establish that the example works, while the latter compare MCT's
output with declared expectations. For reproducible comparisons, record the
MCT version or revision, commands and relevant options, expected results,
observed differences and anything not checked. Do not silently regenerate an
expected index to make a failing comparison pass; review changes to it.

## Implementation checklist

1. Choose the supported language and document the intended scope, runtime and
   deviations from this blueprint in the project's README.
2. Build the store around several files and the representative relationships;
   use the language's normal project structure.
3. Add deterministic sample data, a way to run the example and behavioral
   tests for the flows implemented.
4. Select indexing cases from the coverage map, provide explicit expectations
   and add checks that compare the relevant results.
5. Run the project tests and indexing checks, then record commands, results
   and limitations. Update existing coverage records when required by the
   repository rules.

The [language test plan](../../../docs/02-crates/parsers/testing/language-test-plan.md) helps select cases. For a
library-specific version, also consult the [library test plan](../../../docs/02-crates/parsers/testing/library-test-plan.md)
and record what the library contributes beyond the core store scenario.
