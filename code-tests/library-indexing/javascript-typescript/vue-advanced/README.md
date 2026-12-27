# Vue advanced indexing example

A Vue 3.5 + Vue Router shop in TypeScript single-file components, next to the
basic [`vue`](../vue) example:

- `src/main.ts` provides a cart with a typed `InjectionKey`. The `useCart`
  composable injects it and throws outside the app.
- Composables `useFetch` (`watchEffect` + `toValue` + abort on cleanup) and
  `useDebounced` (`customRef`).
- Components:
  - `defineProps`/`defineEmits` with type arguments;
  - `defineModel` for a quantity input;
  - a `defineAsyncComponent` review list inside `<Suspense>`.
- The router lazy-loads every view, passes `:id` as a prop and checks
  `meta.requiresAdmin` in a global `beforeEach` guard.

After building `mct-cli`, run with Node 24 or newer:

```sh
node --test code-tests/library-indexing/javascript-typescript/vue-advanced/indexing.test.mjs code-tests/library-indexing/javascript-typescript/vue-advanced/tests/cart-core.test.mjs
```

The cart test runs without installing Vue.
