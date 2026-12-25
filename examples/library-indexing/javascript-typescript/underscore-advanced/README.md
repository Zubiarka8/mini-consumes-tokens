# Underscore advanced indexing example

A small bookshop catalog built with Underscore 1.13, next to the basic
[`underscore`](../underscore) example:

- `src/catalog/shelf.js` mixes the default `_` export with named ESM imports
  (`groupBy`, `indexBy`, `partial`), builds a `_.chain(...)...value()` pipeline
  and binds a local function with `partial`.
- `src/ui/templates.js` compiles a `_.template` with custom
  `templateSettings`-style interpolation.
- `src/ui/search.js` debounces a search with `_.debounce`, binds a predicate
  with `_.partial` and adds `capitalize` with `_.mixin`.

The code follows the [Underscore documentation](https://underscorejs.org/)
for [chaining](https://underscorejs.org/#chaining),
[`template`](https://underscorejs.org/#template),
[`partial`](https://underscorejs.org/#partial),
[`debounce`](https://underscorejs.org/#debounce) and
[`mixin`](https://underscorejs.org/#mixin). The Underscore repository was used
as a reference only.

After building `mct-cli`, run with Node 24 or newer:

```sh
node --test examples/library-indexing/javascript-typescript/underscore-advanced/indexing.test.mjs examples/library-indexing/javascript-typescript/underscore-advanced/tests/*.test.mjs
```

The catalog rule tests run without installing Underscore.

## What the index shows

- Project calls across modules resolve, including `bookRow(...)`, a compiled
  template held in a `const`.
- `partial(discounted, 0.3)` and `_.partial(matches, ...)` are resolved
  `references` rows to the local functions.
- Negative cases: `_.chain`, `_.pluck` and `_.map` are external; chained steps
  (`.filter`, `.sortBy`, `.value`) and named Underscore imports (`indexBy`,
  `groupBy`) are unresolved.
- Limitations: `inStock`, imported and passed to `.filter`, only has its
  `imports` row. `capitalize`, added with `_.mixin`, is not a symbol, so
  `_.capitalize(...)` is external.
