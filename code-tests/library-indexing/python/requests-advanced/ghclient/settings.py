API_ROOT = "https://api.github.com"
# (connect, read) seconds: requests waits forever without a timeout.
DEFAULT_TIMEOUT = (3.05, 27)
RETRY_STATUSES = (429, 500, 502, 503, 504)
USER_AGENT = "ghclient-example/1.0"
