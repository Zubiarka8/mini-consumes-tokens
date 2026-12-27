from hosts.convert import HostError, to_ascii, to_unicode
from hosts.split import join_host, split_host


def normalize_url_host(url):
    name, port = split_host(url)
    return join_host(to_ascii(name), port)


def display_host(url):
    name, port = split_host(url)
    return join_host(to_unicode(name), port)


def safe_hosts(urls):
    hosts, rejected = [], []
    for url in urls:
        try:
            hosts.append(normalize_url_host(url))
        except HostError:
            rejected.append(url)
    return hosts, rejected
