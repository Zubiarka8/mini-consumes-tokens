from cryptography.fernet import InvalidToken

from vault.encoding import b64, pack, unb64, unpack
from vault.keys import derive_key, keyring, new_salt
from vault.signing import Signer, verify


class SecretError(Exception):
    pass


class Vault:
    def __init__(self, password, salt=None, previous_keys=()):
        self.salt = salt or new_salt()
        self.key = derive_key(password, self.salt)
        self.fernet = keyring(self.key, *previous_keys)
        self.signer = Signer()

    def seal(self, name, secret):
        token = self.fernet.encrypt(secret.encode())
        return pack({"name": name, "token": token.decode(), "sig": b64(self.signer.sign(token))})

    def open(self, blob, ttl=None):
        fields = unpack(blob)
        token = fields["token"].encode()
        if not verify(self.signer.public_pem(), unb64(fields["sig"]), token):
            raise SecretError(fields["name"])
        try:
            return self.fernet.decrypt(token, ttl=ttl).decode()
        except InvalidToken as exc:
            raise SecretError(fields["name"]) from exc

    def rotate(self, blob):
        fields = unpack(blob)
        token = self.fernet.rotate(fields["token"].encode())
        return pack({**fields, "token": token.decode(), "sig": b64(self.signer.sign(token))})
