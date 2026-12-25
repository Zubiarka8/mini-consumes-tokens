import requests

def fetch_products(url, session=None):
    session = session or requests.Session()
    response = session.get(url, timeout=5)
    response.raise_for_status()
    return response.json()
