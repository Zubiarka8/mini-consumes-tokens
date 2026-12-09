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

## Building an implementation

Use the following order to make dependencies and indexing relationships visible.
Choose a scope before starting: a small implementation may stop after checkout;
record omitted flows and other deviations in its README.

1. Create `code-tests/<language>/store/` (or the documented library-specific
   path) using the language's usual package layout. Add a README with the
   runtime, commands, implemented flows and planned indexing cases.
2. Define shared identifiers, money and errors. Add product, customer, cart,
   order and stock models in separate modules where idiomatic. Give entities
   stable identifiers and validate quantities and amounts.
3. Add repository boundaries and deterministic in-memory implementations.
   Seed a few products, customers and stock records with fixed values.
4. Implement catalog lookup, cart operations, pricing and inventory
   reservations. Connect them through explicit imports and calls across files.
5. Add simulated payment and checkout. Define the order states and how failed
   payment or insufficient stock affects reservations and persisted orders.
6. If in scope, add cancellation, returns, shipping, notifications and reports.
   Describe which effects each operation guarantees.
7. Wire the dependencies in an application entry point and expose the supported
   operations through an idiomatic interface. Add deterministic behavioral
   tests, then select and check expected MCT symbols and relationships using
   the coverage map below.

### Language-independent pseudocode

The following describes one possible implementation, not a required API. Use
local fakes and adapt types, error handling and module names to the language.
Amounts should use the language's appropriate exact money representation.

Start with representative declarations. The syntax below is illustrative: use
native enums, interfaces, classes and type annotations where the language has
them, and document an idiomatic equivalent or an unsupported case otherwise.
Keep the declarations in appropriate separate files so imports and relations
can be checked across modules.

```text
module configuration:
    constant DEFAULT_CURRENCY: Currency = "USD"
    global store_label: String = "Example store"

enum OrderStatus: Pending, Paid, Cancelled, Returned

interface ProductRepository:
    method find(id: ProductId) -> Product or None
    method save(product: Product) -> no value

class Entity:
    protected id: Identifier
    constructor(id: Identifier): set this.id = id

class Product extends Entity:
    public name: String
    private price: Money
    constructor(id: ProductId, name: String, price: Money):
        initialize Entity with id; set this.name and this.price
    method price_for(quantity: Integer = 1) -> Money:
        local subtotal: Money = this.price * quantity
        return subtotal

class InMemoryProductRepository implements ProductRepository:
    private products: Map<ProductId, Product>
    method find(id: ProductId) -> Product or None: return products[id] if present
    method save(product: Product) -> no value: store product by its identifier

function display_name(product: Product, prefix: String = "") -> String:
    local name: String = product.name
    return prefix + name
```

Where supported, include a global read, an instance property read, a local
variable and a parameter with the same name in different scopes. Use a constant
or isolated mutable global so tests remain independent. Include both calls to
`display_name` and calls through the repository abstraction and its concrete
implementation; identify the expected target or ambiguity in each case.

Organize those declarations across modules to make dependencies observable:

```text
catalog/product:
    import Entity from common/entity
    export Product extends Entity

catalog/repository:
    import Product from catalog/product
    export ProductRepository and InMemoryProductRepository

orders/checkout:
    import ProductRepository as CatalogRepository from catalog/repository
    import OrderStatus from orders/status
    import external clock or framework type when applicable
    export CheckoutService
```

Use the language's import and export syntax. Include a same-file reference, a
cross-file reference, an alias and a separate external dependency when they
are meaningful; keep external dependencies optional or simulated so the
example remains reproducible. If the language supports re-exports, relative
imports or wildcard imports, add representative cases in an isolated module.
Identify each imported name, its source, its use and the expected resolution;
an external or unresolved import is not a resolved project dependency. Avoid
an import cycle in the main application. If checking cycle detection, create a
small, documented example whose cycle can be asserted independently.

```text
function build_store():
    products = InMemoryProductRepository(fixed_products)
    stock = InMemoryStockRepository(fixed_stock)
    orders = InMemoryOrderRepository()
    catalog = CatalogService(products)
    inventory = InventoryService(stock)
    pricing = PricingService(fixed_tax_and_discount_rules)
    payments = SimulatedPaymentService()
    checkout = CheckoutService(catalog, inventory, pricing, payments, orders)
    return StoreApplication(catalog, inventory, checkout, orders)

function browse(query):
    products = catalog.search(query)
    return display(products)

function checkout(customer, cart, payment_details):
    validate customer and cart
    lines = resolve each cart item through catalog
    total = pricing.calculate(lines)
    reservation = inventory.reserve(lines)  // fail if stock is insufficient
    payment = payments.charge(payment_details, total)
    if payment was declined:
        inventory.release(reservation)
        return payment error
    order = create paid order(customer, lines, total, reservation, payment)
    orders.save(order)
    return order

function cancel(order_id):
    order = orders.find(order_id) or return not found
    require order is eligible for cancellation
    release its reservation and reverse its payment as supported
    change order state to cancelled and save it
    return order

function return_order(order_id, items):
    order = orders.find(order_id) or return not found
    require order and items are eligible for return
    record the return, simulate a refund and adjust stock as supported
    save the resulting state and return the return record
```

For checkout, define compensation for failures after payment succeeds, such as
an order save failure; use a transaction or explicitly reverse the payment and
release the reservation in the simulated implementation. Tests should verify
the promised final state for each failure. If a smaller example omits an
operation or compensation, document that limitation rather than implying it
is implemented.

For a reproducible example, seed one product at 10 currency units with two
units in stock and use zero tax and discount. Buying one unit should produce a
total of 10 and leave one available unit. Also check insufficient stock and a
declined payment; neither should leave a paid order or a held reservation.
Cancellation and return tests should use the implementation's documented
eligibility rules and verify the corresponding state and side effects.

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
| Constants and fields | A module constant, instance field and static or class field. | Declaration, owner, scope, declared type and visibility where exposed; distinguish instance from class state. |
| Functions and methods | A function and methods with typed, optional and defaulted parameters. | Name, ownership, parameter order, names, declared types, defaults and visibility where exposed; include constructors and static methods where supported. |
| Returns | Methods returning a scalar, an object, a nullable value and no value. | Check declared return types separately from return expressions; do not assume runtime values are inferred. |
| Classes and inheritance | A base class, subclass, interface and implementation. | Identify declarations and distinguish extends from implements, including cross-file and external parents. |
| Interfaces and abstraction | Repository interface, implementation and calls through both. | Interface and method ownership, implementation relation and call targets or ambiguity; include abstract classes or equivalent where idiomatic. |
| Enums | Order status and its members, used in a transition. | Enum and member names, ownership, declared values where exposed and references to members. |
| Types and generics | An alias, collection and generic repository or function. | Type declarations and referenced types, including nullable or union types where supported; distinguish declarations from inferred types. |
| Imports and ownership | Checkout imports an inventory service from another module. | The import and relevant symbol ownership are associated with the right files. |
| Import variants and exports | Named, aliased and relative imports; exported declarations and re-exports where available. | Imported and exported names, source module, aliases and visibility where exposed; distinguish resolved project imports from external or unresolved ones. |
| Modules and namespaces | Catalog and orders modules with similarly named helpers. | Module or namespace ownership, qualified names and cross-file references; avoid merging same-named declarations. |
| Calls and references | Checkout calls pricing and inventory; cancellation releases a reservation. | Expected caller and target appear; record unresolved or ambiguous targets. |
| Call variants | A constructor, instance method, static method and callback where idiomatic. | Caller, callee and call kind or resolution where exposed; distinguish direct calls from references passed as values. |
| Type relationships | A storage implementation implements a repository abstraction. | The applicable inheritance or implementation relation is present. |
| Scope and aliases | A local name shadows another name; an import uses an alias. | References do not silently resolve to the wrong declaration. |
| Visibility and overrides | Public and private members, an overridden method and a base call. | Ownership, visibility and override or inheritance relationships where exposed; distinguish the base and derived methods. |
| Errors and control flow | Validation error, caught payment failure and cleanup. | Error type and function or method declarations and calls in these paths; test behavior separately rather than assuming MCT models every branch. |
| Comments and annotations | A documented public method and a decorator or attribute where idiomatic. | Correct association with the declaration where exposed; distinguish comments from indexed symbols. |
| Dependency graph | Checkout imports catalog and inventory; a separate optional cycle fixture. | Resolved file edges, external or unresolved imports and the intentionally isolated cycle. |
| Unused and duplicate code | Deliberate examples isolated in `edge_cases`. | Compare the intended findings with the tool's documented scope and thresholds. |
| Language-specific syntax | Annotations, decorators, generics or async constructs, where idiomatic. | Expected declarations and relations survive the relevant syntax. |
| Tests | Unit and integration test functions or methods in separate files. | Test declarations and any associations with covered code exposed by MCT; keep behavioral assertions independent from indexing assertions. |
| Invalid input | A separate intentionally malformed fixture, if needed. | A syntax error is reported safely; do not make the main project invalid. |

For relations, record the source and target by file and symbol, the relation
kind and the expected resolution where the tool exposes it. For negative cases,
name the unwanted result explicitly. A successful parse alone does not prove
that calls, types or references were indexed correctly.

For every case, record whether it is covered, omitted by the chosen scope, not
available in the language, or an observed MCT limitation. Record the expected
and actual result for attempted checks; do not treat a field that MCT does not
expose as successfully indexed. Include both positive examples and negative
checks for wrong owners, incorrect scope and incorrectly resolved calls.

## Additional scenarios for MCT

Build small, identifiable examples for the following cases when they fit the
language and implementation. Keep deliberate edge cases separate from the
working store and give them explicit expected results.

| Scenario | Example to add | Expected check |
| --- | --- | --- |
| Multi-hop calls | Interface entry point calls checkout, which calls inventory. | Direct callers and callees, a multi-hop path and the affected callers of inventory; distinguish confirmed from possible paths. |
| Ambiguous names | Two modules define `calculate`; a call has insufficient receiver information. | Both candidates or an unresolved result, as applicable; never silently assert one is the target without evidence. |
| Hierarchies | A base entity, product subclass and repository interface with an implementation. | Parents and children, including cross-file edges and any external or unresolved parent. |
| Test discovery | Named tests for pricing and checkout, including a test reaching inventory indirectly. | Discoverable tests, their locations and the reported reason and reachability; record conventions MCT cannot detect. |
| Change impact | Change the checkout method in a disposable copy or branch. | Changed definition, affected callers and tests; distinguish confirmed and possible relationships and check index freshness first. |
| Unused and duplicate candidates | An unused helper and two deliberately similar whole functions, plus a referenced helper as a negative case. | Review candidate results against the documented heuristics; a candidate is not proof that code is safe to remove or identical in behavior. |
| Search and context | Give a checkout function a descriptive name, signature and documentation; include related callers and tests. | Find it by exact name, partial words and descriptive query; inspect source, callers, callees and tests in its context pack. Treat ranking and optional semantic availability separately from exact graph assertions. |
| File discovery | Include source, tests, documentation and, if useful, a small non-source fixture. | File tree and catalog report expected paths and classifications without treating file metadata as indexed symbols. |
| Framework and template links | When in scope, connect a framework entry point or component to its template. | Record supported declarations and relations, including rendering edges where applicable; distinguish framework conventions from core language features. |
| Incremental indexing | Add, edit and delete a disposable fixture file after the initial index. | Check index status, reindex and verify additions, changes and removals; restore the fixture after the check. |

Select tool queries from the [MCP tools reference](../../../docs/07-agents/mcp-tools-reference.md).
For each query, save its input, expected names and paths, observed result and
the MCT revision. Exercise pagination and bounded output where a fixture is
large enough, and record truncation rather than treating a partial page as a
complete result. Optional semantic search needs a suitably built server and
available embeddings; skip it explicitly when unavailable. These scenarios are
test targets, not claims that every language or tool currently supports them.

## Tests and expected results

### Current implementation evidence

The examples have different scopes; the coverage map above is a target, not a
claim that every implementation contains every construct. The following links
lead to the actual expectations and known gaps:

| Implementation | Existing evidence | Next coverage to investigate |
| --- | --- | --- |
| [Python](../../python/store/README.md#mct-comparison) | Generated declaration inventory, selected inheritance and call comparisons, dead-code and duplicate candidates. | Compare imports, references, impact analysis and detailed signatures; distinguish properties and receiver parameters from ordinary variables. |
| [PHP](../../php/store/expected-index/README.md) | Selected declarations, typed signatures, calls and cross-file inheritance checked in an isolated index. | Automate the selected comparisons and investigate global references and ambiguous checkout calls. |
| [Laravel](../../php/laravel/store/expected-index/README.md) | Selected controller, service, model and fixture observations; framework dependencies may be unresolved without vendor source. | Verify route-to-controller, migration and Eloquent relationships independently, and run the feature tests with the required runtime. |
| [JavaScript](../../javascript/store/expected-index/README.md) and [TypeScript](../../typescript/store/expected-index/README.md) | Representative declarations, checkout calls and TypeScript dependency edges; isolated and combined indexes differ in call resolution. | Expand import and export, scope, return, test-discovery and negative-resolution checks for both implementations. |
| [HTML](../../html/store/README.md) and [CSS](../../css/store/README.md) | Selected element, selector and CSS variable declarations are checked by `code-tests/check-web-index.py`. | Compare links between HTML, styles and scripts, and record which relationships MCT actually exposes. |

The Python comparison prints findings rather than proving every possible
relationship. Likewise, the web check covers selected targets only. PHP and
Laravel currently have no automated MCT comparison. Keep these distinctions
when adding a new example or reporting indexing coverage.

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

At minimum, test the implemented model validation and pricing, repository
save and lookup, and successful checkout. Include insufficient stock, declined
payment and the documented failure compensation. For optional flows, test
successful cancellation or return and at least one invalid state transition.
Check enum transitions, inheritance or interface behavior and scope-sensitive
examples when included. Use fixed inputs and assert observable results and
side effects. Separately, exercise MCT on the declarations and relations in
the coverage map, including the test files themselves, and record gaps.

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
