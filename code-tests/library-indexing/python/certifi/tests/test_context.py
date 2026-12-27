import ssl
import unittest
from unittest.mock import patch
from certificates.context import create_context

class ContextTests(unittest.TestCase):
    def test_context_uses_certifi_bundle(self):
        with patch("certificates.context.ssl.create_default_context") as create, patch("certificates.context.certifi.where", return_value="bundle.pem"):
            self.assertIs(create_context(), create.return_value)
            create.assert_called_once_with(cafile="bundle.pem")
    def test_actual_bundle_loads(self):
        self.assertIsInstance(create_context(), ssl.SSLContext)
