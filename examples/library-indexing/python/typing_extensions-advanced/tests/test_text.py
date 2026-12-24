import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from events.text import label, with_note  # noqa: E402


class TextTests(unittest.TestCase):
    def test_labels_name_the_kind_and_order(self):
        self.assertEqual(label("placed", "A1"), "[placed] order A1")

    def test_notes_are_optional(self):
        self.assertEqual(with_note("x", None), "x")
        self.assertEqual(with_note("x", "gift"), "x: gift")


if __name__ == "__main__":
    unittest.main()
