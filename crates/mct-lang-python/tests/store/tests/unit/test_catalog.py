import unittest

from store.catalog.models.product import (
    DigitalBook,
    DigitalSubscription,
    FragileProduct,
    PerishableProduct,
    PhysicalProduct,
    Product,
    ProductKind,
    ServiceProduct,
)
from store.catalog.services.search_service import ProductFilter, SortOrder
from store.common.errors import NotFoundError, ValidationError
from store.common.money import Money
from tests.support import StoreTestCase


class ProductHierarchyTests(StoreTestCase):
    def test_classes_follow_the_sku(self) -> None:
        expected = {"HOM-1001": PhysicalProduct, "HOM-1002": FragileProduct,
                    "FOO-2001": PerishableProduct, "BOK-3001": DigitalBook,
                    "SUB-4001": DigitalSubscription, "SRV-5001": ServiceProduct}
        for sku, cls in expected.items():
            self.assertIs(type(self.product(sku)), cls, sku)

    def test_fragile_is_a_physical_product(self) -> None:
        self.assertIsInstance(self.product("HOM-1002"), PhysicalProduct)
        self.assertIsInstance(self.product("HOM-1002"), Product)

    def test_digital_products_do_not_ship(self) -> None:
        self.assertFalse(self.product("BOK-3001").requires_shipping)
        self.assertTrue(self.product("HOM-1001").requires_shipping)

    def test_kinds(self) -> None:
        self.assertIs(self.product("SRV-5001").kind, ProductKind.SERVICE)

    def test_base_class_is_abstract(self) -> None:
        with self.assertRaises(TypeError):
            Product()  # type: ignore[abstract]


class CatalogServiceTests(StoreTestCase):
    def test_lookup_by_sku_and_id(self) -> None:
        lamp = self.product("HOM-1001")
        self.assertEqual(self.app.catalog.get_product(lamp.id).sku, "HOM-1001")

    def test_missing_product(self) -> None:
        with self.assertRaises(NotFoundError):
            self.app.catalog.get_product("prd-999999")
        self.assertIsNone(self.app.catalog.get_by_sku("NOPE-0000"))

    def test_change_price(self) -> None:
        lamp = self.product("HOM-1001")
        self.app.catalog.change_price(lamp.id, Money.of("30"))
        self.assertEqual(self.product("HOM-1001").base_price, Money.of(30))

    def test_negative_price_is_rejected(self) -> None:
        lamp = self.product("HOM-1001")
        with self.assertRaises(ValidationError):
            self.app.catalog.change_price(lamp.id, Money.of("-1"))

    def test_search_by_text(self) -> None:
        results = self.app.search.search(ProductFilter(text="lamp"), SortOrder.NAME)
        self.assertTrue(results)
        self.assertTrue(all("lamp" in (p.name + p.description).lower() for p in results))


if __name__ == "__main__":
    unittest.main()
