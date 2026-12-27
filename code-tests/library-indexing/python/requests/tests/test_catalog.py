import unittest
from unittest.mock import Mock
import requests
from http_client.catalog import fetch_products

class CatalogTests(unittest.TestCase):
    def test_fetches_json_with_timeout(self):
        session = Mock()
        session.get.return_value.json.return_value = [{"name": "Notebook"}]
        self.assertEqual(fetch_products("https://example.test/products", session), [{"name": "Notebook"}])
        session.get.assert_called_once_with("https://example.test/products", timeout=5)
        session.get.return_value.raise_for_status.assert_called_once()
    def test_propagates_http_errors(self):
        session = Mock()
        session.get.return_value.raise_for_status.side_effect = requests.HTTPError("bad status")
        with self.assertRaises(requests.HTTPError):
            fetch_products("https://example.test", session)
