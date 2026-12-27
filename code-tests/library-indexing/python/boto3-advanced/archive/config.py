import boto3
from botocore.config import Config

RETRY_CONFIG = Config(retries={"max_attempts": 5, "mode": "standard"})


def make_session(profile=None, region="eu-west-1"):
    return boto3.session.Session(profile_name=profile, region_name=region)
