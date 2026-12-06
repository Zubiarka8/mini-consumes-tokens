"""Integration test for the advanced packaging project's indexing."""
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

    def test_the_check_reads_pins_from_the_pins_module(self):
        check_index(PROJECT, "find_references", {"symbol": "parse_pins"},
                    "lockcheck/check.py,18,15,python,check,calls,parse_pins,1,resolved,declared,1,lockcheck/pins.py:5",
                    "lockcheck/check.py", "lockcheck/pins.py")

    def test_the_check_reaches_every_project_step(self):
        check = self.call("find_calls", {"function": "check"})
        self.assertIn("lockcheck/check.py,17,14,python,check,calls,parse_requirements,1,resolved,declared,1,lockcheck/requirements.py:6", check)
        self.assertIn("lockcheck/check.py,18,40,python,check,calls,pins_from_wheels,1,resolved,declared,1,lockcheck/pins.py:17", check)
        self.assertIn("lockcheck/check.py,21,18,python,check,calls,verdict,1,resolved,declared,1,L8", check)
        self.assertIn("lockcheck/check.py,24,18,python,check,calls,summary,1,resolved,declared,1,lockcheck/report.py:8", check)

    def test_packaging_calls_stay_unresolved(self):
        # Negative cases: versions, specifiers, requirements, markers and utils are packaging's.
        reqs = self.call("find_calls", {"function": "parse_requirements"})
        self.assertIn("lockcheck/requirements.py,15,27,python,parse_requirements,calls,Requirement,1,unresolved,,0,", reqs)
        self.assertIn("lockcheck/requirements.py,18,61,python,parse_requirements,calls,evaluate,1,unresolved,,0,", reqs)
        self.assertIn("lockcheck/requirements.py,19,20,python,parse_requirements,calls,canonicalize_name,1,unresolved,,0,", reqs)
        self.assertIn("lockcheck/pins.py,11,45,python,parse_pins,calls,Version,1,unresolved,,0,",
                      self.call("find_calls", {"function": "parse_pins"}))
        self.assertIn("lockcheck/pins.py,20,40,python,pins_from_wheels,calls,parse_wheel_filename,1,unresolved,,0,",
                      self.call("find_calls", {"function": "pins_from_wheels"}))
        self.assertIn("lockcheck/check.py,28,16,python,newest_allowed,calls,SpecifierSet,1,unresolved,,0,",
                      self.call("find_calls", {"function": "newest_allowed"}))
        self.assertIn("lockcheck/pins.py,12,16,python,parse_pins,references,InvalidVersion,1,unresolved,,0,",
                      self.call("find_references", {"symbol": "InvalidVersion"}))

    def test_a_function_named_like_its_module_makes_the_import_ambiguous(self):
        # Limitation: `from lockcheck.check import check` names both the module
        # and its function, so the import row keeps two candidates. The call
        # itself resolves to the function.
        refs = self.call("find_references", {"symbol": "check"})
        self.assertIn('main.py,4,29,python,main,imports,check,1,ambiguous,candidates,2,"lockcheck/check.py:1, lockcheck/check.py:16"', refs)
        self.assertIn("main.py,7,20,python,main,calls,check,1,resolved,declared,1,lockcheck/check.py:16", refs)

    def test_no_dead_code(self):
        self.assertIn("status: no_candidates", self.call("find_dead_code", {"path": "lockcheck"}))


if __name__ == "__main__":
    unittest.main()
