import unittest
from encoding.decoder import decode_bytes

class DecoderTests(unittest.TestCase):
    def test_decodes_utf8(self):
        self.assertEqual(decode_bytes("Hello café".encode("utf-8")), "Hello café")
    def test_decodes_empty_bytes(self):
        self.assertEqual(decode_bytes(b""), "")
