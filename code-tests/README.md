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
├── html/store/             # Store page and markup indexing cases
├── css/store/              # Styles and selector indexing cases
├── javascript/store/       # Plain JavaScript store, UI and behavior tests
├── typescript/store/       # Equivalent typed store and behavior tests
├── library-indexing/        # Library and framework relation and import checks
├── check-web-index.py      # Representative web fixture index checks
├── go/
│   └── store/               # Go implementation of the store project
│       ├── cmd/             # Command-line entry point
│       ├── catalog/         # Catalog and repository
│       ├── inventory/       # Stock tracking
│       ├── orders/          # Checkout and tests
│       ├── payment/         # Simulated payments
│       ├── edge_cases/      # Go indexing examples
│       └── expected-index/  # Indexing targets
├── php/
│   ├── store/               # PHP implementation of the store project
│   │   ├── README.md        # Setup, scope and indexing cases
│   │   ├── bootstrap.php    # Namespace autoloader
│   │   ├── run.php          # Application entry point
│   │   ├── src/             # Application source
│   │   ├── tests/           # Behavioral checks
│   │   └── expected-index/  # Hand-written indexing targets
│   └── laravel/
│       └── store/           # Laravel API implementation
│           ├── app/         # Controllers, models and services
│           ├── database/    # Migrations and sample data
│           ├── routes/      # HTTP routes
│           ├── tests/       # Feature tests
│           └── expected-index/ # Hand-written indexing targets
└── python/                  # Python implementation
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
[Python implementation](python/store/README.md) and
[PHP implementation](php/store/README.md),
[Go implementation](go/store/README.md) and
[Laravel implementation](php/laravel/store/README.md) here. A new general-language
implementation belongs at `code-tests/<language>/<project>/`; a
library-specific one can use `code-tests/<language>/<library>/<project>/`,
such as `code-tests/python/django/store/`. Django is only an example and does
not indicate an existing project or supported library. Each implementation
documents its setup, tests and indexing expectations. Focused parser tests and
existing corpus fixtures stay in their language crate.

See the [parser testing guides](../docs/02-crates/parsers/testing/README.md)
and the [store project blueprint](projects/store/README.md).

The [HTML](html/store/README.md), [CSS](css/store/README.md),
[JavaScript](javascript/store/README.md), and [TypeScript](typescript/store/README.md)
fixtures form a small web example with equivalent JavaScript and TypeScript logic.

To format these web fixtures, run `npm ci` followed by `npm run format` from
`code-tests/`. Run `npm run format:check` to check formatting without changes.
Prettier is a development tool; the examples have no runtime dependencies.
