import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from vault.encoding import b64, pack, unb64, unpack  # noqa: E402


class EncodingTests(unittest.TestCase):
    def test_envelopes_round_trip(self):
        fields = {"name": "db", "token": "abc"}
        self.assertEqual(unpack(pack(fields)), fields)

    def test_bytes_round_trip_through_text(self):
        self.assertEqual(unb64(b64(b"\x00\xff")), b"\x00\xff")


if __name__ == "__main__":
    unittest.main()
