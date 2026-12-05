from charset_normalizer import from_bytes

def detect(data):
    return from_bytes(data).best()
