# Underscore indexing example

A small inventory app with data, service, UI and reporting modules. The report
uses Underscore grouping, sorting, plucking and reduction.

```sh
npm install --prefix examples/library-indexing/javascript-typescript/underscore
node --test examples/library-indexing/javascript-typescript/underscore/indexing.test.mjs examples/library-indexing/javascript-typescript/underscore/tests/inventory.test.mjs
```

Build `mct-cli` first. The integration test checks an external Underscore call
and a cross-file import; the report test exercises Underscore at runtime.
