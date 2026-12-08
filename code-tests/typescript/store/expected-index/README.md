# TypeScript indexing targets

The hand-written targets are `Product` and `Order` interfaces, `OrderStatus`,
`Catalog`, `PaymentGateway`, `Store`, their methods, typed parameters and
return annotations, imports, and checkout calls to `find` and `charge`.
Compare `src/catalog.ts` and `src/orders.ts` with the JavaScript equivalents.

MCT CLI 0.3.2, isolated project index: `checkout` resolves both `find` and
`charge` to their declared targets. `push` is unresolved. The signature
contains `checkout(id: string, quantity: number): Order`; parameters also
appear as variable rows. When both implementations share an index, `find`
and `charge` become ambiguous between the two languages. This check is
representative, not exhaustive.
