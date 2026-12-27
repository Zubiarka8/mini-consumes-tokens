import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from stopwatch.laps import LapLog, format_seconds  # noqa: E402


class LapTests(unittest.TestCase):
    def test_format_pads_minutes_and_tenths(self):
        self.assertEqual(format_seconds(65.25), "01:05.2")

    def test_splits_are_measured_from_the_last_lap(self):
        log = LapLog()
        self.assertEqual(log.record(10), 10)
        self.assertEqual(log.record(25), 15)
        self.assertEqual(log.best(), 10)


if __name__ == "__main__":
    unittest.main()
