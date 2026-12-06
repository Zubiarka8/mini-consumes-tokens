# charset_normalizer indexing example

A small charset_normalizer project with its own entry point, configuration, library-specific
modules and tests. The indexing test checks representative calls and imports.

```sh
python -m pip install -r requirements.txt
python -m unittest discover -s tests
```

Run from this directory after building `mct-cli` at the repository root. Tests
that involve network services use mocks; no external service is contacted.
