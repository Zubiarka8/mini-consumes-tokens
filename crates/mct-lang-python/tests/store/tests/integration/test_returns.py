import unittest

from store.common.errors import InvalidStateError, ValidationError
from store.common.money import Money
from store.constants import RETURN_WINDOW_DAYS
from store.orders.models import OrderStatus, ReturnStatus
from tests.support import StoreTestCase


class ReturnTests(StoreTestCase):
    def delivered(self, *items: tuple[str, int]):
        return self.deliver(self.place_order(*items))

    def test_full_return_flow(self) -> None:
        order = self.delivered(("HOM-1001", 2))
        request = self.app.returns.request_return(order.id, {"HOM-1001": 1}, "too big")
        self.assertIs(request.status, ReturnStatus.REQUESTED)
        request = self.app.returns.approve(request.id)
        self.assertGreater(request.refund_amount, Money.zero())
        request = self.app.returns.receive(request.id)
        self.assertEqual(self.app.inventory.on_hand("HOM-1001"), 14)
        request = self.app.returns.refund(request.id)
        self.assertIs(request.status, ReturnStatus.REFUNDED)
        self.assertIs(self.app.orders.get(order.id).status, OrderStatus.RETURNED)

    def test_refund_is_proportional_to_returned_units(self) -> None:
        order = self.delivered(("HOM-1001", 2))
        one = self.app.returns.compute_refund(order, {"HOM-1001": 1})
        both = self.app.returns.compute_refund(order, {"HOM-1001": 2})
        self.assertLess(one, both)

    def test_undelivered_order_cannot_be_returned(self) -> None:
        order = self.place_order(("HOM-1001", 1))
        with self.assertRaises(InvalidStateError):
            self.app.returns.request_return(order.id, {"HOM-1001": 1}, "early")

    def test_return_window_expires(self) -> None:
        order = self.delivered(("HOM-1001", 1))
        self.clock.advance(days=RETURN_WINDOW_DAYS + 1)
        with self.assertRaises(InvalidStateError):
            self.app.returns.request_return(order.id, {"HOM-1001": 1}, "late")

    def test_return_inside_the_window(self) -> None:
        order = self.delivered(("HOM-1001", 1))
        self.clock.advance(days=RETURN_WINDOW_DAYS - 1)
        self.assertIsNotNone(self.app.returns.request_return(order.id, {"HOM-1001": 1}, "ok"))

    def test_cannot_return_more_than_bought(self) -> None:
        order = self.delivered(("HOM-1001", 1))
        with self.assertRaises(ValidationError):
            self.app.returns.request_return(order.id, {"HOM-1001": 5}, "greedy")

    def test_cannot_return_unknown_item(self) -> None:
        order = self.delivered(("HOM-1001", 1))
        with self.assertRaises(ValidationError):
            self.app.returns.request_return(order.id, {"HOM-1002": 1}, "wrong")

    def test_rejected_return_cannot_be_refunded(self) -> None:
        order = self.delivered(("HOM-1001", 1))
        request = self.app.returns.request_return(order.id, {"HOM-1001": 1}, "x")
        self.app.returns.reject(request.id)
        with self.assertRaises(InvalidStateError):
            self.app.returns.refund(request.id)

    def test_steps_cannot_be_skipped(self) -> None:
        order = self.delivered(("HOM-1001", 1))
        request = self.app.returns.request_return(order.id, {"HOM-1001": 1}, "x")
        with self.assertRaises(InvalidStateError):
            self.app.returns.receive(request.id)

    def test_digital_return_does_not_restock(self) -> None:
        order = self.delivered(("BOK-3001", 1))
        request = self.app.returns.request_return(order.id, {"BOK-3001": 1}, "dislike")
        self.app.returns.approve(request.id)
        self.app.returns.receive(request.id)
        self.assertEqual(self.app.inventory.on_hand("BOK-3001"), 0)


if __name__ == "__main__":
    unittest.main()
