import importlib.util
import sqlite3
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def load(name):
    """Load one module of `shop` by path; `shop/__init__.py` needs Flask, these don't."""
    spec = importlib.util.spec_from_file_location(name, ROOT / "shop" / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ProductRepository = load("repository").ProductRepository
security = load("security")


class RepositoryTests(unittest.TestCase):
    def setUp(self):
        self.conn = sqlite3.connect(":memory:")
        self.conn.row_factory = sqlite3.Row
        self.conn.executescript((ROOT / "shop" / "schema.sql").read_text(encoding="utf-8"))

    def tearDown(self):
        self.conn.close()

    def test_insert_then_filter_by_price(self):
        products = ProductRepository(self.conn)
        lamp = products.insert("Lamp", 3900)
        products.insert("Pen", 150)
        self.assertEqual(products.by_id(lamp["id"])["name"], "Lamp")
        self.assertEqual([p["name"] for p in products.all(min_price=1000)], ["Lamp"])
        self.assertIsNone(products.by_id(99))

    def test_negative_price_is_rejected_by_the_schema(self):
        with self.assertRaises(sqlite3.IntegrityError):
            ProductRepository(self.conn).insert("Broken", -1)


class SecurityTests(unittest.TestCase):
    def test_hash_round_trip(self):
        stored = security.hash_password("s3cret", salt="fixed")
        self.assertTrue(stored.startswith("pbkdf2_sha256$"))
        self.assertTrue(security.check_password(stored, "s3cret"))
        self.assertFalse(security.check_password(stored, "wrong"))


if __name__ == "__main__":
    unittest.main()
