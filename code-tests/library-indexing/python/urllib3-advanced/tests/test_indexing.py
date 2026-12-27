"""Integration test for the advanced urllib3 project's indexing."""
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

    def test_the_pool_gets_its_retries_from_the_policy_module(self):
        check_index(PROJECT, "find_references", {"symbol": "default_retries"},
                    "feeds/client.py,16,21,python,__init__,calls,default_retries,1,resolved,declared,1,feeds/policy.py:17",
                    "feeds/client.py", "feeds/policy.py")

    def test_pagination_reaches_the_parse_helpers(self):
        items = self.call("find_calls", {"function": "all_items"})
        self.assertIn("feeds/client.py,34,28,python,all_items,calls,_get_json,1,resolved,declared,1,L22 in FeedClient", items)
        self.assertIn("feeds/client.py,35,24,python,all_items,calls,items_of,1,resolved,declared,1,feeds/parse.py:4", items)
        self.assertIn("feeds/client.py,36,22,python,all_items,calls,next_cursor,1,resolved,declared,1,feeds/parse.py:8", items)

    def test_retry_subclass_and_timeout_link_to_the_project(self):
        self.assertIn("feeds/policy.py,18,12,python,default_retries,calls,LoggingRetry,1,resolved,declared,1,L4",
                      self.call("find_calls", {"function": "default_retries"}))
        self.assertIn("feeds/policy.py,9,43,python,increment,calls,describe,1,resolved,declared,1,L13",
                      self.call("find_references", {"symbol": "describe"}))
        self.assertIn("feeds/client.py,17,21,python,__init__,references,TIMEOUT,1,resolved,declared,1,feeds/policy.py:26",
                      self.call("find_references", {"symbol": "TIMEOUT"}))

    def test_urllib3_calls_stay_unresolved(self):
        # Negative cases: the pool, its requests and streamed responses are urllib3's.
        self.assertIn("feeds/client.py,15,29,python,__init__,calls,PoolManager,1,unresolved,,0,",
                      self.call("find_calls", {"function": "__init__"}))
        download = self.call("find_calls", {"function": "download"})
        self.assertIn("feeds/client.py,46,30,python,download,calls,request,1,unresolved,,0,", download)
        self.assertIn("feeds/client.py,49,39,python,download,calls,stream,1,unresolved,,0,", download)
        self.assertIn("feeds/client.py,52,22,python,download,calls,release_conn,1,unresolved,,0,", download)
        self.assertIn("feeds/client.py,29,25,python,_get_json,calls,json,1,unresolved,,0,",
                      self.call("find_calls", {"function": "_get_json"}))
        self.assertIn("feeds/client.py,25,16,python,_get_json,references,MaxRetryError,1,unresolved,,0,",
                      self.call("find_references", {"symbol": "MaxRetryError"}))

    def test_hierarchy_stops_at_urllib3_bases(self):
        self.assertIn("1,feeds/policy.py,4,python,LoggingRetry,extends,Retry,unresolved,",
                      self.call("type_hierarchy", {"symbol": "LoggingRetry"}))
        self.assertIn("1,feeds/client.py,8,python,FeedError,extends,Exception,external,",
                      self.call("type_hierarchy", {"symbol": "FeedError"}))

    def test_no_dead_code(self):
        self.assertIn("status: no_candidates", self.call("find_dead_code", {"path": "feeds"}))


if __name__ == "__main__":
    unittest.main()
