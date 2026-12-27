# Underscore store example

An inventory page and a book shelf built on Underscore, used to check what MCT indexes.

- `src/main.js`: the page entry; renders the inventory and the book shelves.
- `src/app.js`, `src/data`, `src/services`, `src/reports`, `src/ui/render.js`:
  inventory data, grouping and rendering.
- `src/book-shelves.js`: renders the shelves and binds the search box.
- `src/catalog`: chains, `indexBy`, `groupBy` and `partial`.
- `src/ui/templates.js`: a compiled `_.template`.
- `src/ui/search.js`: `_.debounce`, `_.partial` and `_.mixin`.

## Checks

Run every command from the repository root, with Node 24 or newer.

```sh
cargo build -p mct-cli
S=code-tests/library-indexing/javascript-typescript/underscore/store
npm install --prefix $S
node --test $S/indexing.test.mjs $S/tests/*.test.mjs
sh $S/tests/import-cases/import-aliases/replay.sh target/debug/mct-cli |
  diff - $S/tests/import-cases/import-aliases/expected-output.txt
sh $S/tests/import-cases/import-aliases/replay-indexed.sh target/debug/mct-cli |
  diff - $S/tests/import-cases/import-aliases/expected-indexed-output.txt
python3 code-tests/library-indexing/check.py target/debug/mct-cli
```

The unit tests need the installed dependency.
The page was not run in a browser.

## Import cases

`tests/import-cases/` records current behavior, including wrong links.
`.mctignore` keeps it out of the store index, and each replay script indexes
temporary copies. The expected output files are its exact output.

### Aliases of the `underscore` binding

`import-aliases/` binds the package as `U` in each form. `src/vendor/helpers.js`
is a hand-written stand-in.

| Form | `map` call |
|---|---|
| default, namespace or `default as` specifier import, dynamic import, `require` | `external` |
| `const map = U.map` called directly | `unresolved` |
| `import U = require("underscore")` | `resolved,name` to the project's `List.map` (wrong) |
| `U` with no binding, or a default import of the excluded helper | `resolved,name` to the project's `List.map` |

`replay-indexed.sh` also indexes the helper: with its method written as a
shorthand, the `import U = require`, unbound and helper calls turn
`ambiguous` between the helper and `List.map`.
