# Modernizr store example

A catalogue and a gallery that adapt to browser features with Modernizr 3, used to check what MCT indexes.

- `src/main.js`: the page entry; runs the catalogue and the gallery.
- `src/app.js`, `src/features/capabilities.js`, `src/data`, `src/services`,
  `src/ui/render.js`: catalogue tests, mode selection and rendering.
- `src/gallery-page.js` and `src/ui/gallery.js`: the gallery.
- `src/features/detect.js` adds custom detects with `Modernizr.addTest`, in
  the name/value and object forms.
- `src/features/runtime.js` uses the build options `mq`, `prefixed`, `atRule`
  and `hasEvent`, and waits for the async `webp` detect with `Modernizr.on`.
- `src/features/layout.js` holds pure decisions, and declares a project
  function also named `prefixed`.
- `build/build-modernizr.mjs` makes a custom build with `modernizr.build` from
  `build/config.js`.

`Modernizr` is the global from `public/modernizr-custom.js`, which is not
committed; `npm run build:modernizr` writes it.

## Checks

Run every command from the repository root, with Node 24 or newer.

```sh
cargo build -p mct-cli
S=code-tests/library-indexing/javascript-typescript/modernizr/store
node --test $S/indexing.test.mjs $S/tests/*.test.mjs
sh $S/tests/import-cases/package-vs-file/replay.sh target/debug/mct-cli |
  diff - $S/tests/import-cases/package-vs-file/expected-output.txt
python3 code-tests/library-indexing/check.py target/debug/mct-cli
```

The layout and capability tests use stubs and run without installing Modernizr.
The page was not run in a browser.

## Import cases

`tests/import-cases/` records current behavior, including wrong links.
`.mctignore` keeps it out of the store index, and each replay script indexes
temporary copies. The expected output files are its exact output.

### The package and a project `modernizr.js`

`package-vs-file/` calls `build` from the `modernizr` package beside a project
`lib/modernizr.js`, with variants that rename the export, the binding or the file.

| Importer, beside `lib/modernizr.js` | `build` call |
|---|---|
| `Modernizr.build` on the package default import | `external` |
| `{ build }` from `"modernizr"` | `resolved,declared` to the project file (wrong) |
| `{ build as compile }`, project file exports `build` | `resolved,declared` to the project file (wrong) |
| named import, project export renamed | `unresolved` |
| named import, project file renamed to `flags.js` | `unresolved` |
| named import of the project file | `resolved,declared` |
| `Modernizr.build` on the project default import | `external` (wrong) |
