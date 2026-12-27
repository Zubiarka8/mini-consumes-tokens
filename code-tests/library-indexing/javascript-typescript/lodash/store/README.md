# Lodash store example

An inventory page and an order report built on Lodash 4, used to check what MCT indexes.

- `src/main.js`: the page entry; renders the inventory and calls the order report.
- `src/app.js`, `src/data`, `src/services`, `src/reports`, `src/ui`: inventory
  data, grouping and rendering.
- `src/order-report.js`: runs the order pipeline.
- `src/pipeline/orders.js` cleans raw orders with `_.defaults`, `_.conforms`,
  `_.map` and `_.filter`.
- `src/pipeline/metrics.js` aggregates with an explicit `_.chain(…).value()`
  chain, an implicit `_(…)` chain, a per-method `lodash/sumBy.js` import and a
  `_.flow` pipeline.
- `src/pipeline/format.js` renders rows with a compiled `lodash/template.js`.
- `src/lib/cache.js` wraps the pipeline in `memoize` and a saver in `debounce`.
- `src/lib/mixins.js` adds `percentOf` to `_` with `_.mixin`.

## Checks

Run every command from the repository root, with Node 24 or newer.

```sh
cargo build -p mct-cli
S=code-tests/library-indexing/javascript-typescript/lodash/store
npm install --prefix $S
node --test $S/indexing.test.mjs $S/tests/*.test.mjs
sh $S/tests/import-cases/es-import-forms/replay.sh target/debug/mct-cli |
  diff - $S/tests/import-cases/es-import-forms/expected-output.txt
sh $S/tests/import-cases/es-import-forms/replay-indexed.sh target/debug/mct-cli |
  diff - $S/tests/import-cases/es-import-forms/expected-indexed-output.txt
python3 code-tests/library-indexing/check.py target/debug/mct-cli
```

The unit tests need the installed dependency.
The page was not run in a browser.

## Import cases

`tests/import-cases/` records current behavior, including wrong links.
`.mctignore` keeps it out of the store index, and each replay script indexes
temporary copies. The expected output files are its exact output.

### Forms of the `lodash-es` import

`es-import-forms/` calls `map` through each import form of `lodash-es`, and
through relative modules named `lodash.js`, `lodash-es.js` and `helpers.js`
under `src/vendor`, which are hand-written stand-ins.

| Form | `map` call |
|---|---|
| namespace, default or aliased binding of `lodash-es` | `external` |
| named or per-method import | `unresolved` |
| chain, or a local object shadowing the binding | `ambiguous` on the receiver |
| default import of `./vendor/lodash.js` or `./vendor/lodash-es.js` | `external` |
| default import of `./vendor/helpers.js` (excluded by default) | `resolved,name` to the project's `List.map` (wrong) |

`replay-indexed.sh` also moves the stand-ins to an indexed folder: the named
`lodash-es` import then resolves to `localcopy/lodash-es.js` (wrong) and the
`helpers.js` import turns `ambiguous`.
