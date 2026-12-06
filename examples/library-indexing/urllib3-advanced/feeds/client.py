import urllib3
from urllib3.exceptions import MaxRetryError

from feeds.parse import items_of, next_cursor
from feeds.policy import TIMEOUT, default_retries


class FeedError(Exception):
    pass


class FeedClient:
    def __init__(self, base_url, token):
        self.base_url = base_url
        self.http = urllib3.PoolManager(
            retries=default_retries(),
            timeout=TIMEOUT,
            headers=urllib3.make_headers(user_agent="feeds-example/1.0"),
        )
        self.http.headers["Authorization"] = f"Bearer {token}"

    def _get_json(self, path, fields=None):
        try:
            response = self.http.request("GET", f"{self.base_url}{path}", fields=fields)
        except MaxRetryError as exc:
            raise FeedError(path) from exc
        if response.status != 200:
            raise FeedError(f"{path}: {response.status}")
        return response.json()

    def all_items(self, feed):
        cursor = None
        while True:
            payload = self._get_json(f"/feeds/{feed}", fields={"cursor": cursor} if cursor else None)
            yield from items_of(payload)
            cursor = next_cursor(payload)
            if cursor is None:
                return

    def publish(self, feed, item):
        response = self.http.request("POST", f"{self.base_url}/feeds/{feed}", json=item)
        return response.status == 201

    def download(self, url, path, chunk_size=64 * 1024):
        # Streaming: no preloading, read in chunks, then return the connection to the pool.
        response = self.http.request("GET", url, preload_content=False)
        try:
            with open(path, "wb") as out:
                for chunk in response.stream(chunk_size):
                    out.write(chunk)
        finally:
            response.release_conn()
