from requests import HTTPError

from .errors import error_for
from .models import parse_issue, parse_repo
from .pages import next_url
from .settings import API_ROOT


class GitHubClient:
    def __init__(self, session):
        self.session = session

    def _get(self, url, **params):
        response = self.session.get(url, params=params)
        try:
            response.raise_for_status()
        except HTTPError as exc:
            raise error_for(response.status_code, url) from exc
        return response

    def repo(self, owner, name):
        return parse_repo(self._get(f"{API_ROOT}/repos/{owner}/{name}").json())

    def issues(self, owner, name):
        url = f"{API_ROOT}/repos/{owner}/{name}/issues"
        params = {"per_page": 100}
        while url:
            response = self._get(url, **params)
            for item in response.json():
                yield parse_issue(item)
            url = next_url(response.links)
            params = {}

    def download(self, url, dest):
        with self.session.get(url, stream=True) as response:
            response.raise_for_status()
            with open(dest, "wb") as out:
                for chunk in response.iter_content(chunk_size=8192):
                    out.write(chunk)
        return dest
