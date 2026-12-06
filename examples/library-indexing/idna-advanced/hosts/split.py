"""Host splitting, tested without idna installed."""


def split_host(url):
    rest = url.split("://", 1)[-1]
    host = rest.split("/", 1)[0].rsplit("@", 1)[-1]
    name, _, port = host.partition(":")
    return name.rstrip("."), port or None


def is_ascii(text):
    return all(ord(char) < 128 for char in text)


def join_host(name, port):
    return f"{name}:{port}" if port else name
