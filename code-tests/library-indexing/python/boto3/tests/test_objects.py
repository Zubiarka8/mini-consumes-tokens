import unittest
from unittest.mock import Mock
from storage.objects import list_keys, upload_bytes

class ObjectTests(unittest.TestCase):
    def test_listing_handles_multiple_and_empty_pages(self):
        client = Mock()
        client.get_paginator.return_value.paginate.return_value = [
            {"Contents": [{"Key": "a"}]}, {}, {"Contents": [{"Key": "b"}]}]
        self.assertEqual(list_keys(client, "bucket", "docs/"), ["a", "b"])
        client.get_paginator.return_value.paginate.assert_called_once_with(Bucket="bucket", Prefix="docs/")

    def test_upload_passes_bytes_to_s3(self):
        client = Mock()
        upload_bytes(client, "bucket", "key", b"data")
        client.put_object.assert_called_once_with(Bucket="bucket", Key="key", Body=b"data")
