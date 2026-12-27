# Svelte / SvelteKit indexing example

A small SvelteKit 3 shop on Svelte 5: a layout, a product list page with a
search form, a dynamic `products/[id]` page, an `api/products` endpoint,
server `load` functions, a server-only product module under `src/lib/server`,
a rune module (`cart.svelte.js`) with `$state`, and components that use
`$props` and `$derived`. Library code is imported through `#lib`, a
`package.json` `imports` entry, because the index reads that map; SvelteKit's
own `$lib` alias is set in generated config the index does not read.

After building `mct-cli`, run with Node 24 or newer:

```sh
node --test code-tests/library-indexing/javascript-typescript/svelte/indexing.test.mjs code-tests/library-indexing/javascript-typescript/svelte/tests/products.test.mjs
```

The indexing tests check that `load` resolves `listProducts` through `#lib`,
that `.svelte` files are catalogued but not parsed, that route exports
(`load`, `GET`) are dead-code candidates with no entry-point note, and that
the `$state` call and the `src/lib/index.js` re-exports are recorded. The
product tests run without installing SvelteKit; no server starts.
