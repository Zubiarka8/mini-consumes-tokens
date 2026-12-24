import ssl
import certifi

def create_context():
    return ssl.create_default_context(cafile=certifi.where())
