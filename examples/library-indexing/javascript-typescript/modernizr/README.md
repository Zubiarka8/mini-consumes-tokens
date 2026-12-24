# Modernizr indexing example

A catalogue that registers custom feature tests and selects an interface mode,
with separate capability, data, service and UI modules. `Modernizr` is a global
provided by a custom browser build; this fixture does not include that build.

```sh
node --test examples/library-indexing/javascript-typescript/modernizr/indexing.test.mjs examples/library-indexing/javascript-typescript/modernizr/tests/capabilities.test.mjs
```

Build `mct-cli` first. The capability test uses stubs and does not run a browser.
