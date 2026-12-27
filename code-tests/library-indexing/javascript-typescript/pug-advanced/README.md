# Pug advanced indexing example

A static report site built with Pug 3, next to the basic [`pug`](../pug)
example:

- `src/build/compile.js` calls `pug.compileFile` with the `basedir`,
  `filters`, `globals` and `cache` options, and `pug.compileFileClient` with
  `name` for a browser function.
- `src/build/filters.js` declares custom filters, used as `:money(...)` and
  `:shout` in the template.
- `views/pages/report.pug` uses `extends`/`block`, a root-relative `include`,
  a mixin with a block and `&attributes`, `each`/`else` and `case`/`when`.
- `src/build/site.js` renders the page and writes the client bundle.

The code follows the Pug [API reference](https://pugjs.org/api/reference.html)
and the language docs for
[inheritance](https://pugjs.org/language/inheritance.html),
[includes](https://pugjs.org/language/includes.html),
[mixins](https://pugjs.org/language/mixins.html),
[filters](https://pugjs.org/language/filters.html),
[iteration](https://pugjs.org/language/iteration.html) and
[case](https://pugjs.org/language/case.html). The Pug repository was used as a
reference only.

After building `mct-cli`, run with Node 24 or newer:

```sh
node --test code-tests/library-indexing/javascript-typescript/pug-advanced/indexing.test.mjs code-tests/library-indexing/javascript-typescript/pug-advanced/tests/*.test.mjs
```

The report tests run without installing Pug.

## What the index shows

- The build resolves across modules: `loadReport`, `summarize`,
  `compileReport` and `badgeClientSource`.
- The local filter `money` in the `filters` object is a resolved `references`
  row.
- Negative cases: `pug.compileFile`, `pug.compileFileClient` and
  `renderReport(...)`, the compiled function held in a local, are unresolved.
- Limitation: `filters` is both the module name (`filters.js`) and its
  exported const, so `import { filters }` is `ambiguous` between the two.
  Filters and mixins used in `.pug` templates are not linked to their
  functions.
