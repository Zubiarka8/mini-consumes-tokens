# Nuxt advanced indexing example

A Nuxt 4 full-stack shop, next to the basic [`nuxt`](../nuxt) example. It
relies on auto-imports: no file under `app/`, `server/` or `shared/` imports
another.

- `shared/utils`: `formatPrice` and `validateProduct`, auto-imported in both
  the app and the server.
- `server/utils`: the data layer and `requireAdmin`, which uses
  `useRuntimeConfig(event)`.
- `server/api`:
  - method-suffixed handlers (`index.get.ts`, `index.post.ts`,
    `[id].get.ts`);
  - `readValidatedBody` and `createError`;
  - a server middleware that sets a request id.
- App side:
  - a `useState` cart composable;
  - a named route middleware used through `definePageMeta`;
  - a plugin that provides a `$fetch.create` client;
  - `useFetch` pages, `error.vue`, and a nested component
    `components/Product/Card.vue` used as `<ProductCard>`.

After building `mct-cli`, run with Node 24 or newer:

```sh
node --test code-tests/library-indexing/javascript-typescript/nuxt-advanced/indexing.test.mjs code-tests/library-indexing/javascript-typescript/nuxt-advanced/tests/validate.test.mjs
```

The validation test imports the shared utils directly, without installing
Nuxt.
