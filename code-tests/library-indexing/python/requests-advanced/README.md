# Requests advanced indexing example

A small GitHub API client built on the patterns in the
[Requests advanced usage guide](https://requests.readthedocs.io/en/latest/user/advanced/):
one `Session` shared by every call, an `HTTPAdapter` subclass that adds a
default timeout and mounts urllib3 `Retry`, a custom `AuthBase`, a response
hook, `Link`-header pagination and a streamed download.

The unit tests cover the code that does not import `requests`.
`tests/test_indexing.py` checks what the index records.
