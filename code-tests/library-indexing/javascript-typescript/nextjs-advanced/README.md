# Next.js advanced indexing example

A Next.js 16 App Router shop in TypeScript, next to the basic
[`nextjs`](../nextjs) example:

- Route groups `(shop)` and `(admin)`, and a dynamic `[slug]` segment with
  `generateStaticParams` and `generateMetadata`. `params` is a promise.
- `loading.tsx`, `error.tsx` (a client component) and `not-found.tsx`.
- A server action in `app/actions.ts` (`'use server'`). It checks
  authorization itself, validates input, then calls `revalidatePath` and
  `redirect`. A client form calls it through `useActionState`.
- A route handler `app/api/products/[slug]/route.ts`. `proxy.ts` (the
  Next.js 16 name for middleware) redirects requests without the admin
  cookie.
- `lib/db.ts` and `lib/session.ts` import `server-only`.

After building `mct-cli`, run with Node 24 or newer:

```sh
node --test code-tests/library-indexing/javascript-typescript/nextjs-advanced/indexing.test.mjs code-tests/library-indexing/javascript-typescript/nextjs-advanced/tests/validation.test.mjs
```

The validation test runs without installing Next.js.
