# Angular indexing example

The fixture contains a bootstrapped standalone app, product component, external
template and stylesheet, injectable service, typed catalogue and cart logic. A
separate counter component tests indexed template and stylesheet dependencies.

After building `mct-cli`, run from the repository root with Node 24 or newer:

```sh
node --test code-tests/library-indexing/javascript-typescript/angular/indexing.test.mjs code-tests/library-indexing/javascript-typescript/angular/tests/catalog.test.mjs
```

The tests cover indexing and pure catalogue logic; Angular rendering is not run.
