"""Integration test for the advanced certifi project's indexing."""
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

    def test_probes_build_their_context_in_the_context_module(self):
        check_index(PROJECT, "find_references", {"symbol": "make_context"},
                    "tlscheck/probe.py,8,15,python,peer_subject,calls,make_context,1,resolved,declared,1,tlscheck/context.py:14",
                    "tlscheck/probe.py", "tlscheck/context.py")

    def test_context_helpers_resolve(self):
        self.assertIn("tlscheck/context.py,11,12,python,bundle_path,calls,pick_cafile,1,resolved,declared,1,tlscheck/bundle.py:10",
                      self.call("find_calls", {"function": "bundle_path"}))
        self.assertIn("tlscheck/context.py,15,49,python,make_context,calls,bundle_path,1,resolved,declared,1,L10",
                      self.call("find_calls", {"function": "make_context"}))
        self.assertIn("tlscheck/context.py,21,12,python,bundle_size,calls,count_certificates,1,resolved,declared,1,tlscheck/bundle.py:6",
                      self.call("find_calls", {"function": "bundle_size"}))
        self.assertIn("tlscheck/probe.py,16,46,python,fetch_status,calls,make_context,1,resolved,declared,1,tlscheck/context.py:14",
                      self.call("find_calls", {"function": "fetch_status"}))

    def test_certifi_and_tls_calls_stay_unresolved(self):
        # Negative cases: `where()`/`contents()`, bare or through `certifi.`, are certifi's.
        where = self.call("find_references", {"symbol": "where"})
        self.assertIn("tlscheck/context.py,11,36,python,bundle_path,calls,where,1,unresolved,,0,", where)
        self.assertIn("tlscheck/context.py,25,29,python,bundle_info,calls,where,1,unresolved,,0,", where)
        self.assertIn("tlscheck/context.py,21,31,python,bundle_size,calls,contents,1,unresolved,,0,",
                      self.call("find_references", {"symbol": "contents"}))
        # Standard-library TLS calls are unresolved too, not external.
        peer = self.call("find_calls", {"function": "peer_subject"})
        self.assertIn("tlscheck/probe.py,10,22,python,peer_subject,calls,wrap_socket,1,unresolved,,0,", peer)
        self.assertIn("tlscheck/context.py,15,19,python,make_context,calls,create_default_context,1,unresolved,,0,",
                      self.call("find_calls", {"function": "make_context"}))

    def test_no_dead_code(self):
        self.assertIn("status: no_candidates", self.call("find_dead_code", {"path": "tlscheck"}))
        self.assertIn("circular dependencies: none", self.call("get_dependency_graph", {"module": "main.py"}))


if __name__ == "__main__":
    unittest.main()
