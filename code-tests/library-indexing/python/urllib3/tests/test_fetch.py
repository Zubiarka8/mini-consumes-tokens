import unittest
from unittest.mock import Mock
from transport.fetch import fetch_json

class FetchTests(unittest.TestCase):
    def test_decodes_response(self):
        pool = Mock()
        pool.request.return_value.status = 200
        pool.request.return_value.data = b'{"ok": true}'
        self.assertEqual(fetch_json("https://example.test", pool), {"ok": True})
        pool.request.assert_called_once_with("GET", "https://example.test", timeout=5.0, retries=False)
    def test_http_error(self):
        pool = Mock()
        pool.request.return_value.status = 404
        with self.assertRaises(ValueError):
            fetch_json("https://example.test", pool)
