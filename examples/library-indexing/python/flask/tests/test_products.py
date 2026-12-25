import unittest
from app import create_app
from store.services.products import list_products

class ProductTests(unittest.TestCase):
    def setUp(self):
        app = create_app()
        app.config.update(TESTING=True)
        self.client = app.test_client()

    def test_search_filters_products(self):
        self.assertEqual([p.name for p in list_products(" PEN ")], ["Pencil"])
        response = self.client.get("/products", query_string={"query": "pen"})
        self.assertIn(b"Pencil", response.data)
        self.assertNotIn(b"Notebook", response.data)

    def test_detail_and_missing_product(self):
        self.assertIn(b"Notebook", self.client.get("/products/1").data)
        self.assertEqual(self.client.get("/products/99").status_code, 404)

    def test_empty_search(self):
        self.assertIn(b"No products found", self.client.get("/products?query=missing").data)
