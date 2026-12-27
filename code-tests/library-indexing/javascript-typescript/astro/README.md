# Astro indexing example

Pages, layout, components, a typed product catalogue, static product detail
routes and public assets exercise cross-file Astro rendering and imports.
After building `mct-cli`, run with Node 24 or newer:

```sh
node --test code-tests/library-indexing/javascript-typescript/astro/indexing.test.mjs code-tests/library-indexing/javascript-typescript/astro/tests/products.test.mjs
```

Tests cover index queries and catalogue logic; they do not run the Astro build.
