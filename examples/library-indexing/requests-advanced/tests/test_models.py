import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from ghclient.errors import NotFound, error_for  # noqa: E402
from ghclient.models import parse_issue, parse_repo  # noqa: E402
from ghclient.pages import next_url  # noqa: E402


class ModelTests(unittest.TestCase):
    def test_parse_repo_defaults_missing_stars(self):
        repo = parse_repo({"full_name": "psf/requests", "default_branch": "main"})
        self.assertEqual((repo.full_name, repo.stars), ("psf/requests", 0))

    def test_parse_issue_keeps_label_names(self):
        issue = parse_issue({"number": 7, "title": "Bug", "labels": [{"name": "bug"}]})
        self.assertEqual(issue.labels, ("bug",))


class HelperTests(unittest.TestCase):
    def test_next_url_follows_the_link_header(self):
        self.assertEqual(next_url({"next": {"url": "u2"}}), "u2")
        self.assertIsNone(next_url({"last": {"url": "u9"}}))

    def test_error_for_maps_404(self):
        self.assertIsInstance(error_for(404, "u"), NotFound)
        self.assertNotIsInstance(error_for(500, "u"), NotFound)


if __name__ == "__main__":
    unittest.main()
