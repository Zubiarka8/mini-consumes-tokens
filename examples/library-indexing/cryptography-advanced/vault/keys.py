import base64
import os

from cryptography.fernet import Fernet, MultiFernet
from cryptography.hazmat.primitives.kdf.scrypt import Scrypt


def derive_key(password, salt):
    kdf = Scrypt(salt=salt, length=32, n=2**14, r=8, p=1)
    return base64.urlsafe_b64encode(kdf.derive(password.encode()))


def new_salt():
    return os.urandom(16)


def keyring(current, *previous):
    # The first key encrypts; every key can decrypt, so old tokens can be rotated.
    return MultiFernet([Fernet(current), *(Fernet(key) for key in previous)])

