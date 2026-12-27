# Handlebars advanced indexing example

An invoice renderer built with Handlebars 4, next to the basic
[`handlebars`](../handlebars) example:

- `src/engine.js` makes an isolated environment with `Handlebars.create()`,
  registers helpers (object and name forms) and a partial, compiles with
  `{ strict: true }` and precompiles a template.
- `src/helpers/blocks.js` has a block helper that calls `options.fn` and
  `options.inverse`, and a helper that reads `options.hash`, escapes with
  `Utils.escapeExpression` and returns a `SafeString`.
- `templates/` uses `{{#each}}`, `{{else}}`, `@index`, `../` paths, a partial
  with hash arguments and the custom helpers.

The code follows the [Handlebars guide](https://handlebarsjs.com/guide/)
([block helpers](https://handlebarsjs.com/guide/block-helpers.html),
[partials](https://handlebarsjs.com/guide/partials.html)) and the
[API reference](https://handlebarsjs.com/api-reference/) (`create`,
`registerHelper`, `registerPartial`, `compile`, `precompile`, `SafeString`,
`Utils.escapeExpression`). The Handlebars repository was used as a reference
only.

After building `mct-cli`, run with Node 24 or newer:

```sh
node --test code-tests/library-indexing/javascript-typescript/handlebars-advanced/indexing.test.mjs code-tests/library-indexing/javascript-typescript/handlebars-advanced/tests/*.test.mjs
```

The money tests run without installing Handlebars.

## What the index shows

- Project helpers resolve across modules: `formatMoney`/`sumLines` inside a
  helper lambda, `makeLink`, the local `read`, and `isOverdue` inside the
  block helper.
- Negative cases: `create`, `registerHelper`, `registerPartial`, `compile`,
  `precompile`, `options.fn`/`options.inverse`, `Utils.escapeExpression` and
  the compiled `engine.invoice(...)` are unresolved.
- Limitations: `ifOverdue`, registered by value, only has its `imports` row.
  Helper and partial names used in `.hbs` templates are not linked to their
  functions.
