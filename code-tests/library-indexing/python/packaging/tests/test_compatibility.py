import unittest
from versions.compatibility import compatible_versions

class CompatibilityTests(unittest.TestCase):
    def test_selects_and_sorts_matching_versions(self):
        self.assertEqual([str(v) for v in compatible_versions(["2.0", "1.10", "1.2"], ">=1,<2")], ["1.2", "1.10"])
        self.assertEqual(compatible_versions(["3.0"], "<2"), [])
