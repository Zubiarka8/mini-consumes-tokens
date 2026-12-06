import unittest

from store.common.errors import InvalidStateError
from store.orders.models import OrderStatus
from store.payments.models import PaymentStatus
from tests.support import StoreTestCase


class CancellationTests(StoreTestCase):
    def test_cancel_paid_order_releases_stock_and_refunds(self) -> None:
        order = self.place_order(("HOM-1001", 3))
        cancelled = self.app.orders.cancel(order.id, "changed my mind")
        self.assertIs(cancelled.status, OrderStatus.CANCELLED)
        self.assertEqual(self.app.inventory.available("HOM-1001"), 15)
        self.assertIs(self.app.payments.get(order.payment_id).status, PaymentStatus.REFUNDED)

    def test_cancel_packed_order(self) -> None:
        order = self.place_order(("HOM-1001", 1))
        self.app.orders.pack(order.id)
        self.assertIs(self.app.orders.cancel(order.id).status, OrderStatus.CANCELLED)

    def test_shipped_order_cannot_be_cancelled(self) -> None:
        order = self.place_order(("HOM-1001", 1))
        self.app.orders.pack(order.id)
        self.app.orders.ship(order.id)
        with self.assertRaises(InvalidStateError):
            self.app.orders.cancel(order.id)

    def test_cannot_cancel_twice(self) -> None:
        order = self.place_order(("HOM-1001", 1))
        self.app.orders.cancel(order.id)
        with self.assertRaises(InvalidStateError):
            self.app.orders.cancel(order.id)

    def test_history_records_the_reason(self) -> None:
        order = self.place_order(("HOM-1001", 1))
        cancelled = self.app.orders.cancel(order.id, "duplicate")
        self.assertEqual(cancelled.history[-1].note, "duplicate")

    def test_cancellation_notification(self) -> None:
        order = self.place_order(("HOM-1001", 1))
        self.app.orders.cancel(order.id)
        self.assertIn("cancel", self.output.getvalue().lower())

    def test_shipping_commits_stock_and_cannot_be_released_later(self) -> None:
        order = self.place_order(("HOM-1001", 2))
        self.deliver(order)
        self.assertEqual(self.app.inventory.on_hand("HOM-1001"), 13)
        self.assertEqual(self.app.inventory.release_reference(order.id), 0)


if __name__ == "__main__":
    unittest.main()
