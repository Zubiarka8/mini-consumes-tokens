import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from feeds.parse import chunk_count, items_of, next_cursor  # noqa: E402


class ParseTests(unittest.TestCase):
    def test_items_without_id_are_skipped(self):
        self.assertEqual(items_of({"items": [{"id": 1}, {"title": "x"}]}), [{"id": 1}])

    def test_an_empty_cursor_ends_the_feed(self):
        self.assertIsNone(next_cursor({"next": ""}))
        self.assertEqual(next_cursor({"next": "abc"}), "abc")

    def test_chunks_round_up(self):
        self.assertEqual(chunk_count(10, 4), 3)


if __name__ == "__main__":
    unittest.main()
