# Pug indexing example

A small Express 5 shop rendered with Pug 3: `app.set('view engine', 'pug')`,
a base layout with `block content` / `block footer`, pages that `extends`
it and `include` a `productCard` mixin, `each … else` iteration, a 404 view
that overrides a block, and a receipt mailer that compiles a template once
with `pug.compileFile(path, { cache: true })` and calls the template function.

After building `mct-cli`, run with Node 24 or newer:

```sh
node --test code-tests/library-indexing/javascript-typescript/pug/indexing.test.mjs code-tests/library-indexing/javascript-typescript/pug/tests/catalog.test.mjs
```

The indexing tests check that the orders route resolves the receipt builder,
that the compiled template function resolves as a local, that `.pug` views
are catalogued but not parsed, that `pug.compileFile` and `res.render` are
unresolved calls with no edge to a view, and that mixin and block names are
not recorded. The catalog test runs without installing Express or Pug; no
server starts.
