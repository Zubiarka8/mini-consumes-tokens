import os
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


class Config:
    TESTING = False
    DATABASE = os.environ.get("STORE_DB_PATH", str(ROOT / "store.sqlite3"))
    # The default key only serves local demos; set STORE_SECRET_KEY for anything shared.
    SECRET_KEY = os.environ.get("STORE_SECRET_KEY", "local-demo-key")
    PAGE_SIZE = 6
