# Fastify indexing example

A product catalogue API for Fastify 5: an instance factory, an encapsulated
route plugin registered under `/products`, a `fastify-plugin` plugin that
decorates the instance with the catalogue, `onRequest`/`onSend` hooks, JSON
schemas for params and body, and handlers that read the decorator through
`this`. Copy `.env.example` to `.env` to run it locally.

After building `mct-cli`, run with Node 24 or newer:

```sh
node --test code-tests/library-indexing/javascript-typescript/fastify/indexing.test.mjs code-tests/library-indexing/javascript-typescript/fastify/tests/catalog.test.mjs
```

The indexing tests check the `Fastify()` call, the import graph, the plugin
reference and that route handlers, hooks and schemas are linked only by their
imports. The catalogue tests run without installing Fastify; no server starts.
