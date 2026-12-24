# Express advanced indexing example

A layered Express 5 API, next to the basic [`express`](../express) example:

- `src/app.js` is the composition root: `createServices` builds an in-memory
  repository class and service factories, and `createApp` mounts the API,
  a 404 middleware and a four-argument error handler.
- `src/http/routes` holds router factories: `router.route('/').get().post()`
  chains, `router.param('productId', …)` and a nested reviews router with
  `Router({ mergeParams: true })`.
- `src/http/errors.js` defines an `HttpError` hierarchy, which the error
  handler maps to status codes. 500 responses don't leak the message.
- `src/server.js` closes the server on `SIGTERM`/`SIGINT` with a timeout.

The layout follows the Express [routing](https://expressjs.com/en/guide/routing.html),
[error handling](https://expressjs.com/en/guide/error-handling.html) and
[graceful shutdown](https://expressjs.com/en/advanced/healthcheck-graceful-shutdown.html) guides.
The route-separation and params examples in the Express repository were used as
references only.

After building `mct-cli`, run with Node 24 or newer:

```sh
node --test examples/library-indexing/javascript-typescript/express-advanced/indexing.test.mjs examples/library-indexing/javascript-typescript/express-advanced/tests/*.test.mjs
```

The service and middleware tests run without installing Express.
