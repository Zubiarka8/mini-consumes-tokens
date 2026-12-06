import unittest
from storage.config import load_settings

class SettingsTests(unittest.TestCase):
    def test_title(self):
        self.assertEqual(load_settings()["title"], "S3 storage")
