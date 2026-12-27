"""Integration test for the advanced idna project's indexing."""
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

    def test_normalizing_converts_through_the_convert_module(self):
        check_index(PROJECT, "find_references", {"symbol": "to_ascii"},
                    "hosts/normalize.py,7,22,python,normalize_url_host,calls,to_ascii,1,resolved,declared,1,hosts/convert.py:11",
                    "hosts/normalize.py", "hosts/convert.py")

    def test_project_helpers_and_errors_resolve(self):
        display = self.call("find_calls", {"function": "display_host"})
        self.assertIn("hosts/normalize.py,11,18,python,display_host,calls,split_host,1,resolved,declared,1,hosts/split.py:4", display)
        self.assertIn("hosts/normalize.py,12,22,python,display_host,calls,to_unicode,1,resolved,declared,1,hosts/convert.py:23", display)
        ascii_ = self.call("find_calls", {"function": "to_ascii"})
        self.assertIn("hosts/convert.py,13,8,python,to_ascii,calls,is_ascii,1,resolved,declared,1,hosts/split.py:11", ascii_)
        self.assertIn("hosts/convert.py,18,15,python,to_ascii,calls,HostError,1,resolved,declared,1,L7", ascii_)
        # A project exception caught in another module is a reference.
        self.assertIn("hosts/normalize.py,20,16,python,safe_hosts,references,HostError,1,resolved,declared,1,hosts/convert.py:7",
                      self.call("find_references", {"symbol": "HostError"}))

    def test_idna_calls_stay_unresolved(self):
        # Negative cases: `idna.encode`/`decode`/`alabel`/`ulabel` and the codec are idna's.
        self.assertIn("hosts/convert.py,16,21,python,to_ascii,calls,encode,1,unresolved,,0,",
                      self.call("find_calls", {"function": "to_ascii"}))
        forms = self.call("find_calls", {"function": "label_forms"})
        self.assertIn("hosts/convert.py,28,20,python,label_forms,calls,alabel,1,unresolved,,0,", forms)
        self.assertIn("hosts/convert.py,29,42,python,label_forms,calls,ulabel,1,unresolved,,0,", forms)
        self.assertIn("hosts/convert.py,2,13,python,convert,imports,codec,1,unresolved,,0,",
                      self.call("find_references", {"symbol": "codec"}))

    def test_dotted_exception_types_record_nothing(self):
        # Limitation: `except idna.IDNAError` names the type through the module,
        # which records no row; only bare names do.
        self.assertIn("No reference(s) found for `IDNAError`", self.call("find_references", {"symbol": "IDNAError"}))

    def test_no_dead_code(self):
        self.assertIn("status: no_candidates", self.call("find_dead_code", {"path": "hosts"}))
        self.assertIn("1,hosts/convert.py,7,python,HostError,extends,ValueError,external,",
                      self.call("type_hierarchy", {"symbol": "HostError"}))


if __name__ == "__main__":
    unittest.main()
