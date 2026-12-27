"""Integration test for this project's library indexing and imports."""
import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from indexing_test_helper import check_index

class IndexingTests(unittest.TestCase):
    def test_library_usage_and_project_import(self):
        check_index(Path(__file__).resolve().parents[1],
                    'find_dead_code', {'path': 'app.py'}, 'possible entry point (cffi, def-extern-callback)',
                    'main.py', 'interop/declarations.py')

if __name__ == "__main__":
    unittest.main()
