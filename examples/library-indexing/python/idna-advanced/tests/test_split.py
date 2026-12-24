import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from hosts.split import is_ascii, join_host, split_host  # noqa: E402


class SplitTests(unittest.TestCase):
    def test_hosts_drop_credentials_paths_and_trailing_dots(self):
        self.assertEqual(split_host("https://user@example.com.:8443/path"), ("example.com", "8443"))
        self.assertEqual(split_host("bücher.example"), ("bücher.example", None))

    def test_ascii_detection_and_join(self):
        self.assertFalse(is_ascii("bücher"))
        self.assertEqual(join_host("example.com", None), "example.com")


if __name__ == "__main__":
    unittest.main()
