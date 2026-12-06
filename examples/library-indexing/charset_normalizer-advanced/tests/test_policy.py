import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from decoder.policy import acceptable, needs_review, target_name  # noqa: E402


class PolicyTests(unittest.TestCase):
    def test_chaos_above_the_limit_is_rejected(self):
        self.assertTrue(acceptable("utf_8", 0.0))
        self.assertFalse(acceptable("cp1251", 0.5))
        self.assertFalse(acceptable(None, 0.0))

    def test_unusual_encodings_need_review(self):
        self.assertTrue(needs_review("cp1251"))
        self.assertFalse(needs_review("utf_8"))

    def test_targets_keep_the_original_suffix(self):
        self.assertEqual(target_name(Path("notes.txt")), Path("notes.txt.utf8"))


if __name__ == "__main__":
    unittest.main()
