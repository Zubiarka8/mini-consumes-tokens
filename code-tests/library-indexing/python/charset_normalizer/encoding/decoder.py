from charset_normalizer import from_bytes

def decode_bytes(data):
    match = from_bytes(data).best()
    if match is None:
        raise ValueError("Unable to detect encoding")
    return str(match)
