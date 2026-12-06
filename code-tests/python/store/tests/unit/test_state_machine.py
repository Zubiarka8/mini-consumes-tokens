import unittest

from store.common.errors import InvalidStateError
from store.orders.models import OrderStatus
from store.orders.state_machine import TRANSITIONS, OrderStateMachine


class StateMachineTests(unittest.TestCase):
    def setUp(self) -> None:
        self.machine = OrderStateMachine()

    def test_happy_path(self) -> None:
        path = [OrderStatus.PENDING, OrderStatus.PAID, OrderStatus.PACKED,
                OrderStatus.SHIPPED, OrderStatus.DELIVERED, OrderStatus.RETURNED]
        for current, target in zip(path, path[1:]):
            self.assertTrue(self.machine.can_transition(current, target))

    def test_cancellation_only_before_shipping(self) -> None:
        for status in (OrderStatus.PENDING, OrderStatus.PAID, OrderStatus.PACKED):
            self.assertTrue(self.machine.can_transition(status, OrderStatus.CANCELLED))
        self.assertFalse(self.machine.can_transition(OrderStatus.SHIPPED, OrderStatus.CANCELLED))

    def test_ensure_raises_with_details(self) -> None:
        with self.assertRaises(InvalidStateError) as caught:
            self.machine.ensure(OrderStatus.PENDING, OrderStatus.SHIPPED)
        self.assertIn("pending", str(caught.exception))

    def test_terminal_states(self) -> None:
        self.assertTrue(self.machine.is_terminal(OrderStatus.CANCELLED))
        self.assertTrue(self.machine.is_terminal(OrderStatus.RETURNED))
        self.assertFalse(self.machine.is_terminal(OrderStatus.PAID))

    def test_next_states_sorted(self) -> None:
        self.assertEqual(self.machine.next_states(OrderStatus.PENDING),
                         [OrderStatus.CANCELLED, OrderStatus.PAID])

    def test_every_status_has_an_entry(self) -> None:
        self.assertEqual(set(TRANSITIONS), set(OrderStatus))

    def test_custom_table(self) -> None:
        machine = OrderStateMachine({OrderStatus.PENDING: frozenset({OrderStatus.PAID})})
        self.assertFalse(machine.can_transition(OrderStatus.PENDING, OrderStatus.CANCELLED))


if __name__ == "__main__":
    unittest.main()
