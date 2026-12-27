import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from archive.errors import already_owned, error_code, is_missing  # noqa: E402
from archive.progress import percent  # noqa: E402


class FakeClientError(Exception):
    def __init__(self, code):
        super().__init__(code)
        self.response = {"Error": {"Code": code}}


class ErrorTests(unittest.TestCase):
    def test_codes_are_read_from_the_response(self):
        self.assertEqual(error_code(FakeClientError("NoSuchKey")), "NoSuchKey")
        self.assertEqual(error_code(ValueError()), "")

    def test_missing_and_owned_buckets(self):
        self.assertTrue(is_missing(FakeClientError("404")))
        self.assertTrue(already_owned(FakeClientError("BucketAlreadyOwnedByYou")))
        self.assertFalse(is_missing(FakeClientError("AccessDenied")))

    def test_percent_of_an_empty_file(self):
        self.assertEqual(percent(0, 0), 100.0)
        self.assertEqual(percent(5, 20), 25)


if __name__ == "__main__":
    unittest.main()
