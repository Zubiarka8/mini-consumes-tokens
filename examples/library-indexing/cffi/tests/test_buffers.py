import unittest
from interop.buffers import round_trip

class BufferTests(unittest.TestCase):
    def test_preserves_binary_data(self):
        self.assertEqual(round_trip(b"a\x00b"), b"a\x00b")
        self.assertEqual(round_trip(b""), b"")
