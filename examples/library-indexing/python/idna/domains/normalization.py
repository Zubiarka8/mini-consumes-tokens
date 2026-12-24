import idna

def normalize_host(host):
    return idna.encode(host, uts46=True).decode("ascii")

def display_host(host):
    return idna.decode(host)
