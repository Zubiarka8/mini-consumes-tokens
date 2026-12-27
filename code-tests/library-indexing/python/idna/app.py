import idna

def encode_host(host):
    return idna.encode(host)
