# Lodash advanced indexing example

An order-report pipeline built on Lodash 4, next to the basic [`lodash`](../lodash) example:

- `src/pipeline/orders.js` cleans raw orders with `_.defaults`, `_.conforms`,
  `_.map` and `_.filter`.
- `src/pipeline/metrics.js` aggregates with an explicit `_.chain(…).value()`
  chain, an implicit `_(…)` chain, a per-method `lodash/sumBy.js` import and a
  `_.flow` pipeline.
- `src/pipeline/format.js` renders rows with a compiled `lodash/template.js`.
- `src/lib/cache.js` wraps the pipeline in `memoize` and a saver in `debounce`.
- `src/lib/mixins.js` adds `percentOf` to `_` with `_.mixin`.

The code follows the [Lodash documentation](https://lodash.com/docs/4.17.15).
The Lodash repository was used as a reference only.

After building `mct-cli`, run with Node 24 or newer:

```sh
node --test examples/library-indexing/javascript-typescript/lodash-advanced/indexing.test.mjs
```

`tests/metrics.test.mjs` needs `npm install` in this folder first.
