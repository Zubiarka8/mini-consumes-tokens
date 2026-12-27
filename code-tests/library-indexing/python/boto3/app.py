import boto3

def build_client():
    return boto3.client("s3")
