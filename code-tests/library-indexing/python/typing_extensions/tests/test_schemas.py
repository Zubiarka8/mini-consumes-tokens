import unittest
from catalog.schemas import total_prices

class SchemaTests(unittest.TestCase):
    def test_totals_typed_products(self):
        self.assertEqual(total_prices([{"name": "Notebook", "price": 5.0}, {"name": "Pen", "price": 2.0, "category": "office"}]), 7.0)
        self.assertEqual(total_prices([]), 0)
