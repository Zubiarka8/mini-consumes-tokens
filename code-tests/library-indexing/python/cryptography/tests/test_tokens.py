import unittest
from cryptography.fernet import Fernet, InvalidToken
from security.tokens import decrypt_message, encrypt_message

class TokenTests(unittest.TestCase):
    def test_encrypts_and_decrypts(self):
        key = Fernet.generate_key()
        token = encrypt_message(key, "hello")
        self.assertNotIn(b"hello", token)
        self.assertEqual(decrypt_message(key, token), "hello")
    def test_rejects_wrong_key(self):
        token = encrypt_message(Fernet.generate_key(), "hello")
        with self.assertRaises(InvalidToken):
            decrypt_message(Fernet.generate_key(), token)
