# Lodash indexing example

A small inventory app with data, services, display and reporting modules. The
report uses Lodash grouping, mapping, sorting and aggregation.

```sh
npm install --prefix examples/library-indexing/javascript-typescript/lodash
node --test examples/library-indexing/javascript-typescript/lodash/indexing.test.mjs examples/library-indexing/javascript-typescript/lodash/tests/inventory.test.mjs
```

Build `mct-cli` first. The integration test checks the external Lodash call
and a cross-file import; the report test exercises Lodash at runtime.
