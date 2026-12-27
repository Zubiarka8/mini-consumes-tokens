# idna advanced indexing example

A URL-host normalizer built with idna 3.10, next to the basic
[`idna`](../idna) example:

- `hosts/convert.py` encodes with UTS 46 mapping (`idna.encode(...,
  uts46=True)`), decodes, converts single labels with `alabel`/`ulabel`,
  registers the `idna2008` codec with `import idna.codec`, and maps
  `IDNABidiError`/`IDNAError` to a project error.
- `hosts/normalize.py` normalizes and displays hosts and collects rejected
  URLs.
- `hosts/split.py` holds the pure URL splitting.

The code follows the [idna 3.10 documentation on PyPI](https://pypi.org/project/idna/3.10/)
(usage, the codec module, UTS 46 compatibility mapping, transitional
processing and exceptions). The idna repository was used as a reference only.

After building `mct-cli`, run:

```sh
MCT_CLI=target/debug/mct-cli python3 -m unittest discover -s code-tests/library-indexing/python/idna-advanced/tests
```

The split tests run without idna installed.

## What the index shows

- Normalizing reaches `split_host`, `to_ascii`, `to_unicode` and `join_host`
  across modules. `HostError` is raised in one module and caught in another
  (resolved `references`).
- Negative cases: `idna.encode`, `idna.decode`, `alabel`, `ulabel` and the
  `idna.codec` import are unresolved.
- Limitation: `except idna.IDNAError` names the type through the module and
  records no row. The `"idna2008"` codec name is a string and links nothing.
