import logging

import requests
from requests.adapters import HTTPAdapter
from urllib3.util import Retry

from .auth import TokenAuth
from .settings import DEFAULT_TIMEOUT, RETRY_STATUSES, USER_AGENT

log = logging.getLogger(__name__)


class TimeoutAdapter(HTTPAdapter):
    """An adapter that applies a default timeout to every request it sends."""

    def __init__(self, *args, timeout=DEFAULT_TIMEOUT, **kwargs):
        self.timeout = timeout
        super().__init__(*args, **kwargs)

    def send(self, request, **kwargs):
        if kwargs.get("timeout") is None:
            kwargs["timeout"] = self.timeout
        return super().send(request, **kwargs)


def log_response(response, *args, **kwargs):
    log.debug("%s %s -> %s", response.request.method, response.url, response.status_code)


def build_session(token):
    retries = Retry(total=3, backoff_factor=0.5, status_forcelist=RETRY_STATUSES,
                    allowed_methods=frozenset({"GET", "HEAD"}))
    session = requests.Session()
    session.mount("https://", TimeoutAdapter(max_retries=retries))
    session.auth = TokenAuth(token)
    session.headers.update({"Accept": "application/vnd.github+json", "User-Agent": USER_AGENT})
    session.hooks["response"].append(log_response)
    return session
