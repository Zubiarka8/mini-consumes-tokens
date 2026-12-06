import unittest

from store.common.errors import InsufficientStockError, PaymentDeclinedError, ValidationError
from store.common.money import Money
from store.orders.checkout import CheckoutRequest
from store.orders.models import OrderStatus
from tests.support import GOOD_CARD, StoreTestCase


class CheckoutTests(StoreTestCase):
    def test_successful_checkout_creates_a_paid_order(self) -> None:
        order = self.place_order(("HOM-1001", 2))
        self.assertIs(order.status, OrderStatus.PAID)
        self.assertEqual(order.item_count, 2)
        self.assertIsNotNone(order.payment_id)
        self.assertIsNotNone(order.shipment_id)

    def test_checkout_reserves_stock_but_keeps_on_hand(self) -> None:
        self.place_order(("HOM-1001", 2))
        self.assertEqual(self.app.inventory.available("HOM-1001"), 13)
        self.assertEqual(self.app.inventory.on_hand("HOM-1001"), 15)

    def test_cart_is_closed_afterwards(self) -> None:
        cart_id = self.fill_cart(("HOM-1001", 1))
        self.app.checkout.checkout(CheckoutRequest(cart_id, "card", payment_details=GOOD_CARD))
        with self.assertRaises(Exception):
            self.app.carts.add_item(cart_id, self.product("HOM-1001").id, 1)

    def test_coupon_is_applied_to_the_order(self) -> None:
        cart_id = self.fill_cart(("HOM-1001", 2))
        self.app.carts.apply_coupon(cart_id, "WELCOME10")
        order = self.app.checkout.checkout(CheckoutRequest(cart_id, "card", payment_details=GOOD_CARD))
        self.assertGreater(order.discount_total, Money.zero())
        self.assertIn("WELCOME10", order.coupon_codes)

    def test_total_is_subtotal_minus_discount_plus_tax_and_shipping(self) -> None:
        order = self.place_order(("HOM-1001", 1))
        expected = order.subtotal - order.discount_total + order.tax_total + order.shipping_cost
        self.assertEqual(order.total, expected)

    def test_empty_cart_is_rejected(self) -> None:
        cart = self.app.carts.get_or_create(self.customer.id)
        with self.assertRaises(ValidationError):
            self.app.checkout.checkout(CheckoutRequest(cart.id, "card", payment_details=GOOD_CARD))

    def test_declined_card_releases_the_reservation(self) -> None:
        cart_id = self.fill_cart(("HOM-1001", 2))
        request = CheckoutRequest(cart_id, "card", payment_details={"card_number": "4000000000000002"})
        with self.assertRaises(PaymentDeclinedError):
            self.app.checkout.checkout(request)
        self.assertEqual(self.app.inventory.available("HOM-1001"), 15)
        self.assertEqual(self.app.orders.history(self.customer.id), [])

    def test_invalid_card_number_is_declined(self) -> None:
        cart_id = self.fill_cart(("HOM-1001", 1))
        request = CheckoutRequest(cart_id, "card", payment_details={"card_number": "1234"})
        with self.assertRaises(PaymentDeclinedError):
            self.app.checkout.checkout(request)

    def test_insufficient_stock_aborts_checkout(self) -> None:
        cart_id = self.fill_cart(("HOM-1002", 4))
        self.app.inventory.reserve("other", "HOM-1002", 4)
        with self.assertRaises(InsufficientStockError):
            self.app.checkout.checkout(CheckoutRequest(cart_id, "card", payment_details=GOOD_CARD))
        self.assertEqual(self.app.inventory.available("HOM-1002"), 2)

    def test_account_balance_payment(self) -> None:
        self.app.customers.deposit(self.customer.id, Money.of(500))
        before = self.app.customers.get(self.customer.id).balance
        order = self.place_order(("HOM-1001", 1), payment="balance")
        self.assertIs(order.status, OrderStatus.PAID)
        self.assertEqual(self.app.customers.get(self.customer.id).balance, before - order.total)

    def test_balance_payment_without_funds_is_declined(self) -> None:
        ben = self.data.customers["ben"]
        cart = self.app.carts.get_or_create(ben)
        self.app.carts.add_item(cart.id, self.product("HOM-1001").id, 1)
        with self.assertRaises(PaymentDeclinedError):
            self.app.checkout.checkout(CheckoutRequest(cart.id, "balance"))

    def test_digital_order_needs_no_shipment(self) -> None:
        order = self.place_order(("BOK-3001", 1))
        self.assertIsNone(order.shipment_id)
        self.assertIsNone(order.shipping_address)

    def test_order_is_in_customer_history(self) -> None:
        order = self.place_order(("HOM-1001", 1))
        self.assertEqual([o.id for o in self.app.orders.history(self.customer.id)], [order.id])

    def test_notification_is_written(self) -> None:
        self.place_order(("HOM-1001", 1))
        self.assertIn("ord-", self.output.getvalue())


if __name__ == "__main__":
    unittest.main()
