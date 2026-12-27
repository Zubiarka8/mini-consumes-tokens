"""Integration test for the advanced Requests project's indexing."""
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

    def test_paginated_issues_parse_through_the_models_module(self):
        check_index(PROJECT, "find_references", {"symbol": "parse_issue"},
                    "ghclient/client.py,30,23,python,issues,calls,parse_issue,1,resolved,declared,1,ghclient/models.py:22",
                    "ghclient/client.py", "ghclient/models.py")

    def test_client_methods_share_the_private_get(self):
        refs = self.call("find_references", {"symbol": "_get"})
        self.assertIn("ghclient/client.py,22,32,python,repo,calls,_get,1,resolved,declared,1,L13 in GitHubClient", refs)
        self.assertIn("ghclient/client.py,28,29,python,issues,calls,_get,1,resolved,declared,1,L13 in GitHubClient", refs)

    def test_helpers_resolve_across_modules(self):
        self.assertIn("ghclient/client.py,31,19,python,issues,calls,next_url,1,resolved,declared,1,ghclient/pages.py:1",
                      self.call("find_references", {"symbol": "next_url"}))
        self.assertIn("ghclient/client.py,18,19,python,_get,calls,error_for,1,resolved,declared,1,ghclient/errors.py:9",
                      self.call("find_references", {"symbol": "error_for"}))

    def test_session_setup_reaches_auth_adapter_and_hook(self):
        self.assertIn("ghclient/transport.py,35,20,python,build_session,calls,TokenAuth,1,resolved,declared,1,ghclient/auth.py:4",
                      self.call("find_references", {"symbol": "TokenAuth"}))
        self.assertIn("ghclient/transport.py,34,31,python,build_session,calls,TimeoutAdapter,1,resolved,declared,1,L13",
                      self.call("find_references", {"symbol": "TimeoutAdapter"}))
        # The hook is appended as a value, never called in the project.
        self.assertIn("ghclient/transport.py,37,38,python,build_session,references,log_response,1,resolved,declared,1,L26",
                      self.call("find_references", {"symbol": "log_response"}))

    def test_response_methods_stay_unresolved(self):
        # Negative cases: the session and the response are Requests objects,
        # so their methods have no project candidate.
        calls = self.call("find_calls", {"function": "download"})
        self.assertIn("ghclient/client.py,35,27,python,download,calls,get,1,unresolved,,0,", calls)
        self.assertIn("ghclient/client.py,38,39,python,download,calls,iter_content,1,unresolved,,0,", calls)
        self.assertIn("ghclient/client.py,37,18,python,download,calls,open,1,external,,0,", calls)

    def test_hierarchy_stops_at_library_bases(self):
        self.assertIn("1,ghclient/errors.py,5,python,NotFound,extends,ClientError,resolved,L1",
                      self.call("type_hierarchy", {"symbol": "NotFound"}))
        # Negative cases: HTTPAdapter and AuthBase are Requests classes.
        self.assertIn("1,ghclient/transport.py,13,python,TimeoutAdapter,extends,HTTPAdapter,unresolved,",
                      self.call("type_hierarchy", {"symbol": "TimeoutAdapter"}))
        self.assertIn("1,ghclient/auth.py,4,python,TokenAuth,extends,AuthBase,unresolved,",
                      self.call("type_hierarchy", {"symbol": "TokenAuth"}))

    def test_no_dead_code_and_entry_point_dependencies(self):
        self.assertIn("detected: 0", self.call("find_dead_code", {"path": "ghclient"}))
        graph = self.call("get_dependency_graph", {"module": "main.py"})
        self.assertIn("main.py,ghclient/client.py,1", graph)
        self.assertIn("ghclient/transport.py,ghclient/auth.py,2", graph)


if __name__ == "__main__":
    unittest.main()
