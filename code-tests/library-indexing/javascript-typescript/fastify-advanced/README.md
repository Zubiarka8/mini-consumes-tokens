# Fastify advanced indexing example

A TypeScript Fastify 5 service, next to the basic JavaScript
[`fastify`](../fastify) example. The layout follows the Fastify demo
application, used as a reference only:

- `src/app.ts` registers `@fastify/autoload` twice: once for `src/plugins`
  and once for `src/routes`. It also sets the error and not-found handlers.
- `src/plugins` holds shared plugins wrapped in `fastify-plugin`:
  - shared JSON schemas (`addSchema`, referenced as `product#`);
  - a repository decorator;
  - an `authenticate` decorator plus `decorateRequest`.

  Each plugin augments the `FastifyInstance` and `FastifyRequest` types with
  `declare module 'fastify'`.
- `src/routes/api/products` uses typed generics (`Params`, `Body`) and response
  schemas. `src/routes/api/admin` adds an encapsulated `onRequest` hook.
- `src/domain` holds a `Repository<T, New>` interface and the class that
  implements it.

After building `mct-cli`, run with Node 24 or newer (type stripping runs the
`.ts` files directly):

```sh
node --test code-tests/library-indexing/javascript-typescript/fastify-advanced/indexing.test.mjs code-tests/library-indexing/javascript-typescript/fastify-advanced/tests/repository.test.mjs
```

The repository test runs without installing Fastify.
