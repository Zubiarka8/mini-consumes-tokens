# Astro advanced indexing example

An Astro 7 shop with the Node adapter, next to the basic [`astro`](../astro)
example:

- `src/content.config.ts` has two collections:
  - Markdown products loaded with `glob()`;
  - JSON categories loaded with `file()`, linked with `reference()`.

  Schemas use `astro/zod`. Pages read them with `getCollection`, `getEntry`
  and `render`.
- `src/actions/index.ts` holds a form action (`defineAction`,
  `accept: 'form'`). It rejects anonymous users with `ActionError`. The
  product page posts to it and reads `Astro.getActionResult`.
- `src/middleware.ts` chains `authenticate` and `securityHeaders` with
  `sequence`. `App.Locals` is typed in `src/env.d.ts`.
- `<Reviews server:defer>` is a server island with a fallback slot.
- `src/pages/api/reviews/[id].json.ts` is an on-demand endpoint
  (`prerender = false`, `satisfies APIRoute`).

After building `mct-cli`, run with Node 24 or newer:

```sh
node --test code-tests/library-indexing/javascript-typescript/astro-advanced/indexing.test.mjs code-tests/library-indexing/javascript-typescript/astro-advanced/tests/pricing.test.mjs
```

The pricing test runs without installing Astro.
