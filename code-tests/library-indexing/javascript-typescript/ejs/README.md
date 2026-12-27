# EJS indexing example

A small Express 5 shop rendered with EJS 7: `app.set('view engine', 'ejs')`,
a products router that calls `res.render('products/index', …)`,
`res.render('products/show', …)` and a 404 view, header/footer/product-card
partials pulled in with `<%- include(…) %>`, escaped output with `<%= %>`,
and a formatter shared with every view through `app.locals`.

After building `mct-cli`, run with Node 24 or newer:

```sh
node --test code-tests/library-indexing/javascript-typescript/ejs/indexing.test.mjs code-tests/library-indexing/javascript-typescript/ejs/tests/catalog.test.mjs
```

The indexing tests check that the route resolves its service import, that
`.ejs` views are catalogued but not parsed, that `res.render` is an
unresolved call that adds no edge to the view, that `include` is not
recorded, and that `app.locals` adds no reference. The catalog test runs
without installing Express or EJS; no server starts.
