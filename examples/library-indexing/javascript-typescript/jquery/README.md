# jQuery indexing example

A product list with jQuery event handling, DOM updates and a custom selection
plugin; catalogue data and filtering live in separate modules. After building
`mct-cli`, run:

```sh
node --test examples/library-indexing/javascript-typescript/jquery/indexing.test.mjs examples/library-indexing/javascript-typescript/jquery/tests/products.test.mjs
```

The tests exercise the plugin's indexed relation and catalogue logic; they do
not run the browser or install jQuery.
