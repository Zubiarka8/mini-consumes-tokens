"""Password hashing with PBKDF2 from the standard library."""

from __future__ import annotations

import hashlib
import hmac
import secrets

from store.common.errors import ValidationError
from store.constants import PASSWORD_HASH_ITERATIONS, PASSWORD_MIN_LENGTH


class PasswordHasher:
    def __init__(self, iterations: int = PASSWORD_HASH_ITERATIONS) -> None:
        self._iterations = iterations

    @staticmethod
    def generate_salt() -> str:
        return secrets.token_hex(16)

    def hash(self, password: str, salt: str) -> str:
        digest = hashlib.pbkdf2_hmac("sha256", password.encode(), bytes.fromhex(salt),
                                     self._iterations)
        return digest.hex()

    def verify(self, password: str, salt: str, expected_hash: str) -> bool:
        return hmac.compare_digest(self.hash(password, salt), expected_hash)


def check_password_strength(password: str) -> None:
    """Raise :class:`ValidationError` when the password is too weak."""
    if len(password) < PASSWORD_MIN_LENGTH:
        raise ValidationError(f"password needs at least {PASSWORD_MIN_LENGTH} characters")
    if password.lower() == password or not any(char.isdigit() for char in password):
        raise ValidationError("password needs upper-case letters and digits")
