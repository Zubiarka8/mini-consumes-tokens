"""A small synchronous publish/subscribe bus."""

from __future__ import annotations

from collections import defaultdict
from collections.abc import Callable
from dataclasses import dataclass, field
from datetime import datetime
from typing import Any

EventHandler = Callable[["Event"], None]


@dataclass(frozen=True)
class Event:
    name: str
    payload: dict[str, Any] = field(default_factory=dict)
    occurred_at: datetime | None = None


class EventBus:
    def __init__(self) -> None:
        self._handlers: dict[str, list[EventHandler]] = defaultdict(list)
        self.history: list[Event] = []

    def subscribe(self, name: str, handler: EventHandler) -> None:
        self._handlers[name].append(handler)

    def unsubscribe(self, name: str, handler: EventHandler) -> bool:
        handlers = self._handlers.get(name, [])
        if handler in handlers:
            handlers.remove(handler)
            return True
        return False

    def publish(self, name: str, payload: dict[str, Any] | None = None,
                occurred_at: datetime | None = None) -> Event:
        event = Event(name=name, payload=payload or {}, occurred_at=occurred_at)
        self.history.append(event)
        for handler in list(self._handlers.get(name, [])):
            handler(event)
        return event

    def handler_count(self, name: str) -> int:
        return len(self._handlers.get(name, []))


ORDER_PLACED = "order.placed"
ORDER_CANCELLED = "order.cancelled"
ORDER_SHIPPED = "order.shipped"
RETURN_REQUESTED = "return.requested"
PAYMENT_CAPTURED = "payment.captured"
CUSTOMER_REGISTERED = "customer.registered"
STOCK_LOW = "inventory.low"
