import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from lockcheck.report import status_line, summary  # noqa: E402


class ReportTests(unittest.TestCase):
    def test_summary_counts_failures(self):
        self.assertEqual(summary(["ok", "missing", "needs >=2"]), "2 pin(s) need attention")
        self.assertEqual(summary(["ok"]), "all pins satisfy their requirements")

    def test_status_lines_are_aligned(self):
        self.assertEqual(status_line("idna", "3.10", "ok"), "idna                 3.10         ok")


if __name__ == "__main__":
    unittest.main()
