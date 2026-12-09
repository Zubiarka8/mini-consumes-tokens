# JavaScript indexing targets

Hand-written targets: `products`, `Catalog`, `PaymentGateway`, `Store`,
`checkout`, `cancel`, `returnOrder`, `revenue`, and their local variables and
parameters. `checkout` calls `Catalog.find` and `PaymentGateway.charge`.

MCT CLI 0.3.2, isolated project index: `checkout` exposes both calls, but
`find` is marked ambiguous even with one candidate; `charge` has two
candidates including the test subclass. Built-in `push` is unresolved.
Parameter rows appear as variables. This check is representative, not exhaustive.
