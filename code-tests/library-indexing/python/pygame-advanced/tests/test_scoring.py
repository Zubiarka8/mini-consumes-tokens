"""Scoring tests; they need no pygame and no display."""
import sys
from pathlib import Path
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from dodger.scoring import HighScores, score_for  # noqa: E402


class ScoringTests(unittest.TestCase):
    def test_score_counts_time_and_dodged_rocks(self):
        self.assertEqual(score_for(2.5, 3), 40)

    def test_high_scores_keep_the_best(self):
        with tempfile.TemporaryDirectory() as directory:
            scores = HighScores(Path(directory) / "scores.json", keep=2)
            scores.record(10)
            scores.record(30)
            self.assertEqual(scores.record(20), [30, 20])


if __name__ == "__main__":
    unittest.main()
