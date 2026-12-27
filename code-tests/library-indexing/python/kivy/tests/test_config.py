import unittest
from mobile.config import load_settings

class SettingsTests(unittest.TestCase):
    def test_title(self):
        self.assertEqual(load_settings()["title"], "Kivy interface")
