# Boto3 advanced indexing example

A folder-to-S3 archiver with a DynamoDB catalog, built with Boto3 1.35, next
to the basic [`boto3`](../boto3) example:

- `archive/config.py` makes a `boto3.session.Session` and a botocore `Config`
  with standard retries.
- `archive/objects.py` wraps an S3 client: `create_bucket` with a
  `bucket_exists` waiter, a `list_objects_v2` paginator, `upload_file` with a
  progress `Callback` and a `TransferConfig`, presigned URLs, and
  `ClientError` handling.
- `archive/catalog.py` uses the DynamoDB resource API with `Key`/`Attr`
  conditions.
- `archive/sync.py` ties them together.

The code follows the Boto3 docs for
[sessions](https://boto3.amazonaws.com/v1/documentation/api/1.35.0/guide/session.html),
[configuration](https://boto3.amazonaws.com/v1/documentation/api/1.35.0/guide/configuration.html),
[paginators](https://boto3.amazonaws.com/v1/documentation/api/1.35.0/guide/paginators.html),
[error handling](https://boto3.amazonaws.com/v1/documentation/api/1.35.0/guide/error-handling.html),
[S3 uploads](https://boto3.amazonaws.com/v1/documentation/api/1.35.0/guide/s3-uploading-files.html),
[presigned URLs](https://boto3.amazonaws.com/v1/documentation/api/1.35.0/guide/s3-presigned-urls.html)
and [DynamoDB](https://boto3.amazonaws.com/v1/documentation/api/1.35.0/guide/dynamodb.html).
The Boto3 repository was used as a reference only.

After building `mct-cli`, run:

```sh
MCT_CLI=target/debug/mct-cli python3 -m unittest discover -s code-tests/library-indexing/python/boto3-advanced/tests
```

The error tests run without AWS credentials or Boto3 installed.

## What the index shows

- Methods of objects built in the same function (`archive.keys`,
  `catalog.record`) resolve to the project classes.
- Error, progress and config helpers resolve across modules; the imported
  `RETRY_CONFIG` passed as `config=` is a resolved `references` row.
- Negative cases: `client`, `resource`, `Table`, `create_bucket`,
  `get_waiter`, `get_paginator`/`paginate`, `upload_file`, `query`, the
  `Key`/`Attr` conditions and `ClientError` are unresolved.
- Limitation: `Config=MULTIPART`, a constant of the same module, records no
  reference.
