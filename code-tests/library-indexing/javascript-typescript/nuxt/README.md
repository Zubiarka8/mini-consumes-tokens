# Nuxt indexing example

A small Nuxt 4 shop: `app/app.vue` with a default layout, a product list page
that calls `useFetch`, a dynamic `products/[id]` page, a `ProductCard`
component, a `usePrice` composable, two server routes under `server/api`, and
a server util (`server/utils/catalog.ts`). Pages, components, the composable
and the server util are used through Nuxt auto-imports, with no `import`
statement, as the Nuxt directory-structure docs describe.

After building `mct-cli`, run with Node 24 or newer:

```sh
node --test code-tests/library-indexing/javascript-typescript/nuxt/indexing.test.mjs code-tests/library-indexing/javascript-typescript/nuxt/tests/catalog.test.mjs
```

The indexing tests check that auto-imported names (`listProducts`,
`findProduct`, `usePrice`, `<ProductCard>`) resolve by unique name, that they
add no import edge to the dependency graph, and that Nuxt and h3 globals
(`defineEventHandler`, `useFetch`, `<NuxtLink>`) stay unresolved. The catalog
tests import the TypeScript files directly; Nuxt is not installed and no
server starts.
