# Handlebars indexing example

A small catalog renderer on Handlebars 4: an isolated environment
(`Handlebars.create()`), three helpers registered from plain functions (a
formatter, a plural helper and an `inStock` block helper with `{{else}}`), a
`productCard` partial, and a page template that uses `{{#each}}`, `{{#if}}`,
`{{#unless}}` and `@last`. Templates are compiled with `strict: true`.

After building `mct-cli`, run with Node 24 or newer:

```sh
node --test code-tests/library-indexing/javascript-typescript/handlebars/indexing.test.mjs code-tests/library-indexing/javascript-typescript/handlebars/tests/helpers.test.mjs
```

The indexing tests check that `.hbs` templates are catalogued but not parsed,
that `Handlebars.create`, `registerHelper` and `compile` are unresolved calls
(Handlebars is not one of the global objects the JS parser treats as
external), and that helper and partial names used in templates are not linked
to their functions. The helper tests run without installing Handlebars.
