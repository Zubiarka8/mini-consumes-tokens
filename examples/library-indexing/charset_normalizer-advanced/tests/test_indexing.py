"""Integration test for the advanced charset_normalizer project's indexing."""
import sys
from pathlib import Path
import unittest

PROJECT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(PROJECT.parent))
from indexing_test_helper import check_index, index_project  # noqa: E402


class IndexingTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.call = staticmethod(index_project(PROJECT))

    def test_conversion_detects_through_the_detect_module(self):
        check_index(PROJECT, "find_references", {"symbol": "guess_file"},
                    "decoder/convert.py,6,13,python,convert_file,calls,guess_file,1,resolved,declared,1,decoder/detect.py:29",
                    "decoder/convert.py", "decoder/detect.py")

    def test_policy_helpers_and_errors_resolve(self):
        convert = self.call("find_calls", {"function": "convert_file"})
        self.assertIn("decoder/convert.py,7,14,python,convert_file,calls,target_name,1,resolved,declared,1,decoder/policy.py:14", convert)
        self.assertIn("decoder/convert.py,10,20,python,convert_file,calls,describe,1,resolved,declared,1,decoder/detect.py:19", convert)
        self.assertIn("decoder/detect.py,14,28,python,best_guess,calls,acceptable,1,resolved,declared,1,decoder/policy.py:6",
                      self.call("find_calls", {"function": "best_guess"}))
        self.assertIn("decoder/convert.py,18,16,python,convert_all,references,UndecodableError,1,resolved,declared,1,decoder/detect.py:6",
                      self.call("find_references", {"symbol": "UndecodableError"}))

    def test_charset_normalizer_calls_stay_unresolved(self):
        # Negative cases: detection entry points and match methods are the library's.
        best = self.call("find_calls", {"function": "best_guess"})
        self.assertIn("decoder/detect.py,12,15,python,best_guess,calls,from_bytes,1,unresolved,,0,", best)
        self.assertIn("decoder/detect.py,13,20,python,best_guess,calls,best,1,unresolved,,0,", best)
        guess = self.call("find_calls", {"function": "guess_file"})
        self.assertIn("decoder/detect.py,30,8,python,guess_file,calls,is_binary,1,unresolved,,0,", guess)
        self.assertIn("decoder/detect.py,32,12,python,guess_file,calls,from_path,1,unresolved,,0,", guess)
        self.assertIn("decoder/convert.py,9,30,python,convert_file,calls,output,1,unresolved,,0,",
                      self.call("find_calls", {"function": "convert_file"}))

    def test_match_attributes_are_not_calls(self):
        # Limitation: `match.encoding`, `match.chaos` and the other match
        # attributes are reads, so `describe` records no row for them.
        describe = self.call("find_calls", {"function": "describe"})
        self.assertNotIn(",calls,encoding,", describe)
        self.assertNotIn(",calls,chaos,", describe)

    def test_no_dead_code(self):
        self.assertIn("status: no_candidates", self.call("find_dead_code", {"path": "decoder"}))
        self.assertIn("circular dependencies: none", self.call("get_dependency_graph", {"module": "main.py"}))


if __name__ == "__main__":
    unittest.main()
