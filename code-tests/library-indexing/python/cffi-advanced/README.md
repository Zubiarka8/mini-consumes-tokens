# cffi advanced indexing example

Sorting through C `qsort` with Python callbacks, and calls into libc, built
with cffi 1.17, next to the basic [`cffi`](../cffi) example:

- `native/build_sorter.py` is an out-of-line API-mode build script:
  `cdef` with `extern "Python"` callbacks, `set_source` and `compile`.
- `native/sorter.py` imports the generated `native._sorter` module, attaches
  callbacks with `@ffi.def_extern()`, and uses `ffi.new`, `ffi.cast`,
  `ffi.sizeof` and `lib.qsort`.
- `native/libc.py` uses inline ABI mode: `cdef`, `dlopen(None)`, `ffi.NULL`
  and `ffi.string`.
- `native/compare.py` holds the pure comparison rules.

The code follows the cffi 1.17.1 docs for
[the main modes of usage](https://cffi.readthedocs.io/en/v1.17.1/overview.html),
[extern "Python"](https://cffi.readthedocs.io/en/v1.17.1/using.html#extern-python-new-style-callbacks)
and the [ffi/lib reference](https://cffi.readthedocs.io/en/v1.17.1/ref.html).
The cffi repository was used as a reference only.

After building `mct-cli`, run:

```sh
MCT_CLI=target/debug/mct-cli python3 -m unittest discover -s code-tests/library-indexing/python/cffi-advanced/tests
```

The comparison tests run without cffi or a C compiler.

## What the index shows

- The callbacks' bodies resolve `three_way`, `descending` and `as_int`.
- Negative cases: `ffi.new`, `ffi.cast`, `ffi.sizeof`, `ffi.string`,
  `lib.qsort`, `C.getenv`/`C.strlen` and `ffibuilder.compile` are unresolved.
  The import from the generated `native._sorter` module is unresolved.
- Limitation: C calls the `@ffi.def_extern()` callbacks, and
  `lib.compare_ints` is an attribute of the generated module, so nothing in
  the source references them. `find_dead_code` lists them as possible cffi
  entry points, not as proven dead code.
