from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey


class Signer:
    def __init__(self, private_key=None):
        self.private_key = private_key or Ed25519PrivateKey.generate()

    def sign(self, data):
        return self.private_key.sign(data)

    def public_pem(self):
        return self.private_key.public_key().public_bytes(
            encoding=serialization.Encoding.PEM,
            format=serialization.PublicFormat.SubjectPublicKeyInfo,
        )


def verify(public_pem, signature, data):
    public_key = serialization.load_pem_public_key(public_pem)
    try:
        public_key.verify(signature, data)
    except InvalidSignature:
        return False
    return True
