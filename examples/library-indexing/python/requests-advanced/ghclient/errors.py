class ClientError(Exception):
    """Any failure the client reports to its caller."""


class NotFound(ClientError):
    """The resource does not exist, or the token cannot see it."""


def error_for(status, url):
    if status == 404:
        return NotFound(url)
    return ClientError(f"{status} for {url}")
