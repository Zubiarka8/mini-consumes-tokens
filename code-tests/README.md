# Code test projects

Standalone projects here exercise MCT on realistic, multi-file codebases. They
are grouped by language; projects specific to a library are grouped under that
library within the language.

```text
code-tests/
└── python/
    └── store/           # General Python project
```

For example, a future library-specific project could use
`code-tests/python/django/store/`. Library and project names are examples, not
claims of existing support. Each project documents its own setup, tests and
indexing expectations. Focused parser tests and existing corpus fixtures stay
in their language crate.

See the [parser testing guides](../docs/02-crates/parsers/testing/README.md)
and the [store project blueprint](../docs/02-crates/parsers/testing/store-project.md).
