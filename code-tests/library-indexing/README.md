# Library indexing examples

These application-owned projects exercise the implemented JavaScript,
TypeScript and Python library modules, and audit frameworks that have no
library-specific extraction yet. Each project has its own hierarchy,
README and tests. The examples include web frameworks, utilities, HTTP clients,
cryptography, storage and graphical applications.

To check one representative library relation and one cross-file import per
project, build the CLI and run:

```sh
cargo build -p mct-cli
python3 code-tests/library-indexing/check.py target/debug/mct-cli
```

Projects are grouped by language, as `<language>/<library>`. Storefront examples
live at `<language>/<library>/store/` and follow the shared contract in
[`store.md`](store.md).

Each example also has a standalone indexing test; see its README for its local
application tests and dependency setup. JavaScript TypeScript tests require Node
24 or newer. Some tests use mocks or stubs. The graphical examples do not test
window rendering, and framework browser builds are not covered by this suite.
The indexing checks do not establish exhaustive support for each library.
[PROGRESS.md](PROGRESS.md) records observations and limits. Generated indexes,
installed packages and local databases are ignored by Git.
