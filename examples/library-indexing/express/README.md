# Express indexing example

A product catalogue API for Express 5: an application factory, a router mounted
under `/products`, controllers, a service, synthetic data and request, API-key
and error-handling middleware. Copy `.env.example` to `.env` to run it locally.

After building `mct-cli`, run with Node 24 or newer:

```sh
node --test examples/library-indexing/express/indexing.test.mjs examples/library-indexing/express/tests/products.test.mjs
```

The indexing tests check the `express()` call, the import graph from the app to
the router and its middleware, and that route handlers are linked only by their
imports. The service tests run without installing Express; no HTTP server is
started.
