"""S3 operations separated from client construction for easy testing."""
def list_keys(client, bucket, prefix=""):
    paginator = client.get_paginator("list_objects_v2")
    return [item["Key"] for page in paginator.paginate(Bucket=bucket, Prefix=prefix)
            for item in page.get("Contents", [])]

def upload_bytes(client, bucket, key, data):
    client.put_object(Bucket=bucket, Key=key, Body=data)
