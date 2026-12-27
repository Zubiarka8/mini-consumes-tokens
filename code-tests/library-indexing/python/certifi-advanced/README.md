# certifi advanced indexing example

A TLS checker that trusts the certifi CA bundle, built with certifi
2024.8.30, next to the basic [`certifi`](../certifi) example:

- `tlscheck/context.py` makes an `ssl.create_default_context(cafile=...)`
  from `certifi.where()`, lets `SSL_CERT_FILE` override it, raises the
  minimum TLS version, and counts the certificates in `certifi.contents()`.
- `tlscheck/probe.py` wraps a socket with that context and passes it to
  `urllib.request.urlopen`.
- `tlscheck/bundle.py` holds the pure bundle helpers.

The code follows the [certifi documentation on PyPI](https://pypi.org/project/certifi/2024.8.30/)
(`where()` and `contents()`) and the Python
[`ssl` docs](https://docs.python.org/3/library/ssl.html#ssl.create_default_context)
for `create_default_context(cafile=...)`. The certifi repository was used as
a reference only.

After building `mct-cli`, run:

```sh
MCT_CLI=target/debug/mct-cli python3 -m unittest discover -s code-tests/library-indexing/python/certifi-advanced/tests
```

The bundle tests run without certifi installed.

## What the index shows

- The probes reach `make_context`, which reaches `bundle_path` and
  `pick_cafile`; `bundle_info` reaches `bundle_size` and
  `count_certificates`.
- Negative cases: `where()` and `contents()`, from-imported or through
  `certifi.`, are unresolved.
- Limitations: standard-library TLS calls (`create_default_context`,
  `wrap_socket`, `urlopen`) are unresolved, not external. The index does not
  track data flow, so nothing links the `cafile=` value to certifi's bundle.
