# React advanced indexing example

A React 19 + React Router (data mode) shop in TypeScript, next to the basic
[`react`](../react) example:

- `src/router.tsx` builds the routes with `createBrowserRouter` (`Component`,
  `loader`, `action`, `ErrorBoundary`) and loads the admin route with `lazy`.
- `src/state` holds a cart `useReducer` reducer (pure, unit-tested) and a
  context provider with a `useCart` hook that throws outside the provider.
- `src/components` has:
  - a `memo` grid;
  - a React 19 `ref`-as-prop input;
  - a class error boundary;
  - a `lazy` reviews component that reads a streamed promise with `use`.

After building `mct-cli`, run with Node 24 or newer:

```sh
node --test code-tests/library-indexing/javascript-typescript/react-advanced/indexing.test.mjs code-tests/library-indexing/javascript-typescript/react-advanced/tests/cart-reducer.test.mjs
```

The reducer test runs without installing React.
