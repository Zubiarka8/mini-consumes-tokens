"""Persistence tests; they need no Qt and no display."""
import sys
from pathlib import Path
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from tracker.store import Task, load_tasks, save_tasks  # noqa: E402


class StoreTests(unittest.TestCase):
    def test_missing_file_is_an_empty_list(self):
        self.assertEqual(load_tasks(Path("/nonexistent/tasks.json")), [])

    def test_round_trip(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "tasks.json"
            save_tasks(path, [Task("Write docs", done=True), Task("Ship")])
            self.assertEqual(load_tasks(path), [Task("Write docs", True), Task("Ship")])


if __name__ == "__main__":
    unittest.main()
