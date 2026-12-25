import socket
import urllib.request

from tlscheck.context import make_context


def peer_subject(host, port=443, timeout=5):
    context = make_context()
    with socket.create_connection((host, port), timeout=timeout) as raw:
        with context.wrap_socket(raw, server_hostname=host) as tls:
            subject = dict(item[0] for item in tls.getpeercert()["subject"])
    return subject.get("commonName", "?")


def fetch_status(url):
    with urllib.request.urlopen(url, context=make_context(), timeout=5) as response:
        return response.status
