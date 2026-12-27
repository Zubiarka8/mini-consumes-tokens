from boto3.s3.transfer import TransferConfig
from botocore.exceptions import ClientError

from archive.config import RETRY_CONFIG
from archive.errors import ArchiveError, already_owned, is_missing
from archive.progress import ProgressPercentage

MULTIPART = TransferConfig(multipart_threshold=8 * 1024 * 1024, max_concurrency=4)


class ObjectArchive:
    def __init__(self, session, bucket):
        self.bucket = bucket
        self.s3 = session.client("s3", config=RETRY_CONFIG)

    def ensure_bucket(self):
        try:
            self.s3.create_bucket(
                Bucket=self.bucket,
                CreateBucketConfiguration={"LocationConstraint": self.s3.meta.region_name},
            )
        except ClientError as exc:
            if not already_owned(exc):
                raise ArchiveError(self.bucket) from exc
        self.s3.get_waiter("bucket_exists").wait(Bucket=self.bucket)

    def keys(self, prefix):
        paginator = self.s3.get_paginator("list_objects_v2")
        for page in paginator.paginate(Bucket=self.bucket, Prefix=prefix):
            for item in page.get("Contents", []):
                yield item["Key"], item["Size"]

    def upload(self, path, key):
        self.s3.upload_file(path, self.bucket, key, Callback=ProgressPercentage(path), Config=MULTIPART)

    def share(self, key, expires=3600):
        return self.s3.generate_presigned_url(
            "get_object", Params={"Bucket": self.bucket, "Key": key}, ExpiresIn=expires
        )

    def size_of(self, key):
        try:
            return self.s3.head_object(Bucket=self.bucket, Key=key)["ContentLength"]
        except ClientError as exc:
            if is_missing(exc):
                return None
            raise
