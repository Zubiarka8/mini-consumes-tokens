import unittest
from interop.config import library_name

class SettingsTests(unittest.TestCase):
    def test_library_name(self):
        self.assertEqual(library_name(), "example")
