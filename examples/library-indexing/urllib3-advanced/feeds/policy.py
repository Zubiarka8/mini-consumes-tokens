from urllib3.util import Retry, Timeout


class LoggingRetry(Retry):
    """A `Retry` that reports each new attempt."""

    def increment(self, method=None, url=None, *args, **kwargs):
        retry = super().increment(method, url, *args, **kwargs)
        print(f"retrying {method} {url}: {describe(retry)}")
        return retry


def describe(retry):
    return f"{retry.total} attempts left"


def default_retries():
    return LoggingRetry(
        total=4,
        backoff_factor=0.5,
        status_forcelist=[429, 502, 503],
        allowed_methods={"GET", "POST"},
    )


TIMEOUT = Timeout(connect=2.0, read=10.0)
