"""Allowed order status transitions."""

from __future__ import annotations

from store.common.errors import InvalidStateError
from store.orders.models import OrderStatus

TRANSITIONS: dict[OrderStatus, frozenset[OrderStatus]] = {
    OrderStatus.PENDING: frozenset({OrderStatus.PAID, OrderStatus.CANCELLED}),
    OrderStatus.PAID: frozenset({OrderStatus.PACKED, OrderStatus.CANCELLED}),
    OrderStatus.PACKED: frozenset({OrderStatus.SHIPPED, OrderStatus.CANCELLED}),
    OrderStatus.SHIPPED: frozenset({OrderStatus.DELIVERED}),
    OrderStatus.DELIVERED: frozenset({OrderStatus.RETURNED}),
    OrderStatus.CANCELLED: frozenset(),
    OrderStatus.RETURNED: frozenset(),
}


class OrderStateMachine:
    def __init__(self, transitions: dict[OrderStatus, frozenset[OrderStatus]] | None = None) -> None:
        self._transitions = transitions or TRANSITIONS

    def can_transition(self, current: OrderStatus, target: OrderStatus) -> bool:
        return target in self._transitions.get(current, frozenset())

    def ensure(self, current: OrderStatus, target: OrderStatus) -> None:
        if not self.can_transition(current, target):
            raise InvalidStateError(
                f"order cannot move from {current.value} to {target.value}",
                details={"from": current.value, "to": target.value},
            )

    def next_states(self, current: OrderStatus) -> list[OrderStatus]:
        return sorted(self._transitions.get(current, frozenset()), key=lambda status: status.value)

    def is_terminal(self, status: OrderStatus) -> bool:
        return not self._transitions.get(status)
