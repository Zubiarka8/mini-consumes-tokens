import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from native.compare import descending, three_way  # noqa: E402


class CompareTests(unittest.TestCase):
    def test_three_way_matches_qsort_contract(self):
        self.assertEqual([three_way(1, 2), three_way(2, 2), three_way(3, 2)], [-1, 0, 1])

    def test_descending_flips_the_order(self):
        self.assertEqual(descending(1, 2), 1)


if __name__ == "__main__":
    unittest.main()
