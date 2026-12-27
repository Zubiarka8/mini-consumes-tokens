# EJS advanced indexing example

An orders area rendered with EJS 7 and Express 5, next to the basic
[`ejs`](../ejs) example:

- `src/mail/render.js` renders a receipt with `ejs.renderFile` and the
  `async`, `views`, `strict`, `_with: false` and `localsName` options, swaps
  `ejs.fileLoader`, and compiles a CSV template with custom delimiters and a
  custom `escape` function.
- `views/mail/receipt.ejs` awaits `include(...)` with data, as async templates
  require.
- `src/routes/orders.js` uses an Express router whose handlers call services,
  `res.render`, and the compiled CSV template.
- `src/app.js` exposes `formatDate` to every view through `app.locals`.

The code follows the [EJS documentation](https://ejs.co/#docs) (options,
includes, custom delimiters, caching and custom file loader) and the Express
[template engine guide](https://expressjs.com/en/guide/using-template-engines.html).
The EJS repository was used as a reference only.

After building `mct-cli`, run with Node 24 or newer:

```sh
node --test code-tests/library-indexing/javascript-typescript/ejs-advanced/indexing.test.mjs code-tests/library-indexing/javascript-typescript/ejs-advanced/tests/*.test.mjs
```

The order tests run without installing EJS or Express.

## What the index shows

- Route handlers resolve to the services, to `receiptHtml` and to `ordersCsv`,
  a compiled template held in a `const`.
- The local `escape` option (`escapeCsv`) and the local `ejs.fileLoader`
  (`loadTemplate`) are resolved `references` rows.
- Negative cases: `ejs.renderFile`, `ejs.compile`, `res.render`, `Router` and
  `app.set` are unresolved.
- Limitations: imported functions used as values (`orders.map(orderTotal)`,
  `app.locals.formatDate = formatDate`) only have their `imports` rows. Calls
  inside `.ejs` views, such as `formatDate(order.placed)`, are not indexed.
