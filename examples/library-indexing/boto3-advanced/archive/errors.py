"""Error helpers over `ClientError.response`, tested without AWS."""


class ArchiveError(Exception):
    pass


def error_code(exc):
    return getattr(exc, "response", {}).get("Error", {}).get("Code", "")


def is_missing(exc):
    return error_code(exc) in {"404", "NoSuchKey", "NoSuchBucket"}


def already_owned(exc):
    return error_code(exc) == "BucketAlreadyOwnedByYou"
