import json
from urllib3 import PoolManager

def fetch_json(url, pool=None):
    pool = pool or PoolManager()
    response = pool.request("GET", url, timeout=5.0, retries=False)
    if response.status >= 400:
        raise ValueError(f"HTTP {response.status}")
    return json.loads(response.data)
