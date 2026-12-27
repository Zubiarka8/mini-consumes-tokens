# Vue indexing example

A Vue application with single-file components, Vue Router, a Pinia store,
product search, a cart and static data. Counter components exercise template
references and cross-file rendering.

After building `mct-cli`, run from the repository root:

```sh
node --test code-tests/library-indexing/javascript-typescript/vue/indexing.test.mjs code-tests/library-indexing/javascript-typescript/vue/tests/catalog.test.mjs
```

The integration test checks an indexed template reference and import edge;
the catalogue tests cover application logic without browser rendering.
