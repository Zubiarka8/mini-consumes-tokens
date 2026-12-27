# jQuery advanced indexing example

A cart widget built on jQuery 3.7, next to the basic [`jquery`](../jquery) example:

- `src/plugins/stepper.js` is a `$.fn.stepper = function` plugin with public
  `$.fn.stepper.defaults` merged by `$.extend`.
- `src/plugins/highlight.js` adds a method with `$.fn.extend({...})`.
- `src/ui/cart.js` binds a delegated `change` handler with `.on(event, selector, handler)`
  and chains `.done()`/`.fail()` on the jqXHR from `$.ajax`.
- `src/services/cart-api.js` uses `$.getJSON(...).then(...)`, `$.ajax` and `$.Deferred`.

The code follows the jQuery [plugin guide](https://learn.jquery.com/plugins/advanced-plugin-concepts/),
[event delegation](https://learn.jquery.com/events/event-delegation/) and
[API documentation](https://api.jquery.com/). The jQuery repository was used as a reference only.

After building `mct-cli`, run with Node 24 or newer:

```sh
node --test code-tests/library-indexing/javascript-typescript/jquery-advanced/indexing.test.mjs code-tests/library-indexing/javascript-typescript/jquery-advanced/tests/*.test.mjs
```

The format tests run without installing jQuery.
