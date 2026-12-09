import unittest

from store.carts.models import CartStatus
from store.common.errors import ValidationError
from store.common.money import Money
from tests.support import StoreTestCase


class CartTests(StoreTestCase):
    def setUp(self) -> None:
        super().setUp()
        self.cart = self.app.carts.get_or_create(self.customer.id)
        self.lamp = self.product("HOM-1001")

    def test_one_open_cart_per_customer(self) -> None:
        self.assertEqual(self.app.carts.get_or_create(self.customer.id).id, self.cart.id)

    def test_add_same_product_merges_quantities(self) -> None:
        self.app.carts.add_item(self.cart.id, self.lamp.id, 1)
        cart = self.app.carts.add_item(self.cart.id, self.lamp.id, 2)
        self.assertEqual(len(cart.items), 1)
        self.assertEqual(cart.item_count, 3)

    def test_subtotal(self) -> None:
        cart = self.app.carts.add_item(self.cart.id, self.lamp.id, 2)
        self.assertEqual(cart.subtotal, Money.of("49.80"))

    def test_zero_quantity_is_rejected(self) -> None:
        with self.assertRaises(ValidationError):
            self.app.carts.add_item(self.cart.id, self.lamp.id, 0)

    def test_quantity_above_line_limit_is_rejected(self) -> None:
        with self.assertRaises(ValidationError):
            self.app.carts.add_item(self.cart.id, self.lamp.id, 500)

    def test_set_quantity_and_remove(self) -> None:
        self.app.carts.add_item(self.cart.id, self.lamp.id, 1)
        cart = self.app.carts.set_quantity(self.cart.id, self.lamp.id, 4)
        self.assertEqual(cart.item_count, 4)
        cart = self.app.carts.remove_item(self.cart.id, self.lamp.id)
        self.assertTrue(cart.is_empty)

    def test_clear(self) -> None:
        self.app.carts.add_item(self.cart.id, self.lamp.id, 1)
        self.assertTrue(self.app.carts.clear(self.cart.id).is_empty)

    def test_digital_only_cart_needs_no_shipping(self) -> None:
        book = self.product("BOK-3001")
        cart = self.app.carts.add_item(self.cart.id, book.id, 1)
        self.assertFalse(cart.needs_shipping)

    def test_coupon_changes_the_totals(self) -> None:
        self.app.carts.add_item(self.cart.id, self.lamp.id, 2)
        plain = self.app.carts.totals(self.cart.id)
        discounted = self.app.carts.apply_coupon(self.cart.id, "WELCOME10")
        self.assertLess(discounted.total, plain.total)

    def test_unknown_coupon_is_rejected(self) -> None:
        self.app.carts.add_item(self.cart.id, self.lamp.id, 1)
        with self.assertRaises(ValidationError):
            self.app.carts.apply_coupon(self.cart.id, "NO-SUCH-CODE")

    def test_checked_out_cart_is_closed(self) -> None:
        self.app.carts.add_item(self.cart.id, self.lamp.id, 1)
        cart = self.app.carts.mark_checked_out(self.cart.id)
        self.assertIs(cart.status, CartStatus.CHECKED_OUT)
        with self.assertRaises(Exception):
            self.app.carts.add_item(self.cart.id, self.lamp.id, 1)


if __name__ == "__main__":
    unittest.main()
