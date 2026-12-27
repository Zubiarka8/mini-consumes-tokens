# boto3 indexing example

A storage package with configuration, S3 client creation, paginated listing,
uploads and tests. The S3 operations accept a client so tests need no AWS account.

```sh
python -m unittest discover -s tests
```

Run from this directory after building `mct-cli`; the object tests use mocks,
while the indexing test checks a boto3 call and a cross-file import.
