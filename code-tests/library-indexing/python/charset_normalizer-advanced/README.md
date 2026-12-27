# charset_normalizer advanced indexing example

A legacy-text converter built with charset-normalizer 3.4, next to the basic
[`charset_normalizer`](../charset_normalizer) example:

- `decoder/detect.py` detects with `from_bytes` (`cp_isolation`,
  `threshold`, `explain`), `from_path` and `is_binary`, picks
  `CharsetMatches.best()`, and reads `encoding`, `language`, `chaos`,
  `coherence` and `could_be_from_charset`.
- `decoder/convert.py` re-encodes to UTF-8 with `CharsetMatch.output()` and
  sorts files into converted, review and failed.
- `decoder/policy.py` holds the pure decision rules.

The code follows the charset-normalizer 3.4.0 docs for
[basic usage](https://charset-normalizer.readthedocs.io/en/3.4.0/user/getstarted.html),
[advanced search](https://charset-normalizer.readthedocs.io/en/3.4.0/user/advanced_search.html)
and the [API reference](https://charset-normalizer.readthedocs.io/en/3.4.0/api.html).
The charset-normalizer repository was used as a reference only.

After building `mct-cli`, run:

```sh
MCT_CLI=target/debug/mct-cli python3 -m unittest discover -s code-tests/library-indexing/python/charset_normalizer-advanced/tests
```

The policy tests run without charset-normalizer installed.

## What the index shows

- `convert_file` reaches `guess_file`, `target_name` and `describe`;
  `best_guess` reaches `acceptable`. `UndecodableError` is raised in one
  module and caught in another (resolved `references`).
- Negative cases: `from_bytes`, `from_path`, `is_binary`, `best()` and
  `output()` are unresolved.
- Limitation: match attributes (`encoding`, `chaos`, `coherence`, ...) are
  reads, not calls, so they record no row.
