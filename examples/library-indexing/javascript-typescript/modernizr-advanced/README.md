# Modernizr advanced indexing example

A gallery that adapts to browser features with Modernizr 3, next to the basic
[`modernizr`](../modernizr) example:

- `build/build-modernizr.mjs` makes a custom build with the Node API
  (`modernizr.build(config, callback)`) from a config shaped like
  `modernizr-config.json`.
- `src/features/detect.js` adds custom detects with `Modernizr.addTest`, in
  the name/value and object forms.
- `src/features/runtime.js` uses the build options `mq`, `prefixed`, `atRule`
  and `hasEvent`, and waits for the async `webp` detect with `Modernizr.on`.
- `src/features/layout.js` holds pure decisions over the results, and declares
  a project function also named `prefixed`.

The code follows the [Modernizr documentation](https://modernizr.com/docs)
(custom builds, the config file, `Modernizr.addTest`, `Modernizr.on`,
`Modernizr.mq`, `Modernizr.prefixed`, `Modernizr.atRule` and
`Modernizr.hasEvent`). The Modernizr repository was used as a reference only.

After building `mct-cli`, run with Node 24 or newer:

```sh
node --test examples/library-indexing/javascript-typescript/modernizr-advanced/indexing.test.mjs examples/library-indexing/javascript-typescript/modernizr-advanced/tests/*.test.mjs
```

The layout tests run without installing Modernizr.

## What the index shows

- Project helpers resolve across modules, including calls inside `addTest`
  arguments and inside a `Modernizr.on` callback.
- Negative cases: `modernizr.build` and the global `Modernizr.prefixed(...)`
  are external. Methods of a `Modernizr` passed as a parameter (`addTest`,
  `on`, `mq`, `prefixed`, `atRule`, `hasEvent`) are unresolved and never link
  to the project's own `prefixed`.
- Limitation: a detect added by name (`popover`, `dialog`) is a property of
  `Modernizr`, not a symbol.
