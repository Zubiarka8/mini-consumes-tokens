# Svelte advanced indexing example

A SvelteKit 3 + Svelte 5 shop in JavaScript with JSDoc types, next to the
basic [`svelte`](../svelte) example:

- SvelteKit 3 conventions:
  - configuration passed to `sveltekit({ adapter })` in `vite.config.js`;
  - a `#lib` subpath import declared in `package.json` `imports` (it
    replaces `$lib`);
  - `Response.json` in place of `json()`;
  - hook types from `@sveltejs/kit/hooks`.
- `src/hooks.server.js` composes `authenticate` and `securityHeaders` with
  `sequence`, and maps errors in `handleError`.
- A product page with a server `load` (`error(404, …)`) and a named form
  action. The action redirects anonymous users, returns `fail(400, …)` with
  the submitted values, and is enhanced with `use:enhance`.
- `src/lib/cart.svelte.js`: a class with `$state`/`$derived` fields, shared
  through `setContext`/`getContext`.
- `Stars.svelte` takes `$props()` and an optional snippet. `+error.svelte`
  reads `page` from `$app/state`.

After building `mct-cli`, run with Node 24 or newer:

```sh
node --test code-tests/library-indexing/javascript-typescript/svelte-advanced/indexing.test.mjs code-tests/library-indexing/javascript-typescript/svelte-advanced/tests/reviews.test.mjs
```

The review test runs without installing SvelteKit. It imports through
`#lib`, which Node resolves from `package.json`.
