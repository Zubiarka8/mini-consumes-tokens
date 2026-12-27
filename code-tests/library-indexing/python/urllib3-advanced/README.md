# urllib3 advanced indexing example

A paginated feed client built with urllib3 2.2, next to the basic
[`urllib3`](../urllib3) example:

- `feeds/policy.py` subclasses `Retry` to log attempts, configures
  `backoff_factor`, `status_forcelist` and `allowed_methods`, and sets a
  `Timeout`.
- `feeds/client.py` makes a `PoolManager` with those settings and
  `make_headers`, sends `fields=` and `json=` requests, reads
  `response.json()`, handles `MaxRetryError`, and streams a download with
  `preload_content=False`, `stream()` and `release_conn()`.
- `feeds/parse.py` holds the pure pagination helpers.

The code follows the urllib3 2.2.3 [user guide](https://urllib3.readthedocs.io/en/2.2.3/user-guide.html)
(JSON, query parameters, streaming, retries, timeouts) and the API reference for
[`Retry`](https://urllib3.readthedocs.io/en/2.2.3/reference/urllib3.util.html#urllib3.util.Retry)
and [`PoolManager`](https://urllib3.readthedocs.io/en/2.2.3/reference/urllib3.poolmanager.html).
The urllib3 repository was used as a reference only.

After building `mct-cli`, run:

```sh
MCT_CLI=target/debug/mct-cli python3 -m unittest discover -s code-tests/library-indexing/python/urllib3-advanced/tests
```

The parse tests run without the network or urllib3 installed.

## What the index shows

- `all_items` reaches `_get_json`, `items_of` and `next_cursor`; the pool gets
  `default_retries()`, which builds the project's `LoggingRetry`.
- The imported `TIMEOUT` passed as `timeout=` is a resolved `references` row.
- Negative cases: `PoolManager`, `make_headers`, `request`, `json`, `stream`,
  `release_conn` and `MaxRetryError` are unresolved; `Retry` is an unresolved
  base.
- `super().increment(...)` in the `Retry` subclass targets urllib3's method;
  how it resolves depends on the `super()` receiver rule, so the test does not
  pin it.
