# React indexing example

A small catalogue with React components, a custom hook, product search, a cart,
static data and Vite entry points. `Counter.tsx` and `CounterLabel.tsx` exercise
cross-file TSX rendering independently of the JavaScript catalogue.

From the repository root, build `mct-cli`, then run:

```sh
cargo build -p mct-cli
node --test code-tests/library-indexing/javascript-typescript/react/indexing.test.mjs code-tests/library-indexing/javascript-typescript/react/tests/catalog.test.mjs
```

The integration test indexes the fixture and checks a React rendering relation
and an import edge. The catalogue tests exercise application logic without
installing React; they do not verify browser rendering.
