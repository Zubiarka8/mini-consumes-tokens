"""Integration test for the advanced Boto3 project's indexing."""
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

    def test_the_sync_uses_the_object_archive(self):
        check_index(PROJECT, "find_references", {"symbol": "ObjectArchive"},
                    "archive/sync.py,10,15,python,sync_folder,calls,ObjectArchive,1,resolved,declared,1,archive/objects.py:11",
                    "archive/sync.py", "archive/objects.py")

    def test_methods_of_locally_built_objects_resolve(self):
        sync = self.call("find_calls", {"function": "sync_folder"})
        self.assertIn("archive/sync.py,12,13,python,sync_folder,calls,ensure_bucket,1,resolved,declared,1,archive/objects.py:16 in ObjectArchive", sync)
        self.assertIn("archive/sync.py,13,27,python,sync_folder,calls,keys,1,resolved,declared,1,archive/objects.py:27 in ObjectArchive", sync)
        self.assertIn("archive/sync.py,18,21,python,sync_folder,calls,record,1,resolved,declared,1,archive/catalog.py:10 in Catalog", sync)
        self.assertIn("archive/sync.py,19,60,python,sync_folder,calls,under,1,resolved,declared,1,archive/catalog.py:13 in Catalog", sync)

    def test_error_and_progress_helpers_resolve(self):
        ensure = self.call("find_calls", {"function": "ensure_bucket"})
        self.assertIn("archive/objects.py,23,20,python,ensure_bucket,calls,already_owned,1,resolved,declared,1,archive/errors.py:16", ensure)
        self.assertIn("archive/objects.py,24,23,python,ensure_bucket,calls,ArchiveError,1,resolved,declared,1,archive/errors.py:4", ensure)
        self.assertIn("archive/objects.py,34,62,python,upload,calls,ProgressPercentage,1,resolved,declared,1,archive/progress.py:5",
                      self.call("find_calls", {"function": "upload"}))
        self.assertIn("archive/objects.py,14,47,python,__init__,references,RETRY_CONFIG,1,resolved,declared,1,archive/config.py:4",
                      self.call("find_references", {"symbol": "RETRY_CONFIG"}))

    def test_boto3_calls_stay_unresolved(self):
        # Negative cases: clients, resources, paginators, waiters and conditions are Boto3's.
        self.assertIn("archive/objects.py,25,17,python,ensure_bucket,calls,get_waiter,1,unresolved,,0,",
                      self.call("find_calls", {"function": "ensure_bucket"}))
        keys = self.call("find_calls", {"function": "keys"})
        self.assertIn("archive/objects.py,28,29,python,keys,calls,get_paginator,1,unresolved,,0,", keys)
        self.assertIn("archive/objects.py,29,31,python,keys,calls,paginate,1,unresolved,,0,", keys)
        under = self.call("find_calls", {"function": "under"})
        self.assertIn("archive/catalog.py,14,31,python,under,calls,query,1,unresolved,,0,", under)
        self.assertIn("archive/catalog.py,15,74,python,under,calls,begins_with,1,unresolved,,0,", under)
        self.assertIn("archive/objects.py,22,16,python,ensure_bucket,references,ClientError,1,unresolved,,0,",
                      self.call("find_references", {"symbol": "ClientError"}))

    def test_module_constant_used_in_the_same_file_has_no_row(self):
        # Limitation: `Config=MULTIPART` reads a constant of the same module,
        # which records no reference.
        self.assertNotIn("archive/objects.py,34,", self.call("find_references", {"symbol": "MULTIPART"}))

    def test_no_dead_code_and_hierarchy(self):
        self.assertIn("status: no_candidates", self.call("find_dead_code", {"path": "archive"}))
        self.assertIn("1,archive/errors.py,4,python,ArchiveError,extends,Exception,external,",
                      self.call("type_hierarchy", {"symbol": "ArchiveError"}))


if __name__ == "__main__":
    unittest.main()
