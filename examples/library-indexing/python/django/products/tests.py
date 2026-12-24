from django.test import TestCase
from django.urls import reverse
from .models import Product

class ProductTests(TestCase):
    def setUp(self):
        Product.objects.create(name="Notebook", price="5.00")
        Product.objects.create(name="Pencil", price="2.00")

    def test_product_name(self):
        self.assertEqual(str(Product.objects.get(name="Notebook")), "Notebook")

    def test_search_filters_products_case_insensitively(self):
        response = self.client.get(reverse("product-list"), {"query": " PEN "})
        self.assertContains(response, "Pencil")
        self.assertNotContains(response, "Notebook")

    def test_search_shows_empty_result(self):
        response = self.client.get(reverse("product-list"), {"query": "missing"})
        self.assertContains(response, "No products found.")
