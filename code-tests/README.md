# Code test projects

Standalone projects here exercise MCT on realistic, multi-file codebases.
Shared blueprints describe each scenario; implementations are grouped by
language, and library-specific implementations by library within the language.

```text
code-tests/
├── README.md
├── projects/                # Shared, language-independent project designs
│   └── store/
│       └── README.md        # Store context, hierarchy and indexing cases
└── python/                  # Existing language implementations
    └── store/               # Python implementation of the store project
        ├── README.md        # Setup, tests and MCT results
        ├── .gitignore       # Local generated files
        ├── pyproject.toml   # Python project metadata
        ├── run.py           # Application entry point
        ├── src/             # Application source
        ├── tests/           # Behavioral and indexing checks
        ├── expected-index/  # Expected indexing results
        └── scripts/         # Fixture and comparison utilities
```

Find the [store blueprint](projects/store/README.md) and its existing
[Python implementation](python/store/README.md) here. A new general-language
implementation belongs at `code-tests/<language>/<project>/`; a
library-specific one can use `code-tests/<language>/<library>/<project>/`,
such as `code-tests/python/django/store/`. Django is only an example and does
not indicate an existing project or supported library. Each implementation
documents its setup, tests and indexing expectations. Focused parser tests and
existing corpus fixtures stay in their language crate.

See the [parser testing guides](../docs/02-crates/parsers/testing/README.md)
and the [store project blueprint](projects/store/README.md).
