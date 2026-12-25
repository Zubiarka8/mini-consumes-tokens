import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from monitor.samples import SampleBuffer, moving_average, over_threshold  # noqa: E402


class SampleTests(unittest.TestCase):
    def test_buffer_keeps_the_latest_samples(self):
        buffer = SampleBuffer(3)
        for value in (1, 2, 3, 4):
            buffer.push(value)
        self.assertEqual(buffer.series(), ([0, 1, 2], [2, 3, 4]))

    def test_moving_average_needs_a_full_window(self):
        self.assertIsNone(moving_average([1, 2], 3))
        self.assertEqual(moving_average([1, 2, 3, 6], 2), 4.5)

    def test_threshold_ignores_missing_averages(self):
        self.assertFalse(over_threshold(None, 10))
        self.assertTrue(over_threshold(11, 10))


if __name__ == "__main__":
    unittest.main()
