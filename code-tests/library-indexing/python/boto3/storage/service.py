from app import build_client
from storage.objects import list_keys

def run(settings):
    return build_client()

def list_bucket(bucket, prefix=""):
    return list_keys(build_client(), bucket, prefix)
