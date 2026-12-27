from typing_extensions import Protocol, Self, deprecated, override, runtime_checkable

from events.text import label, with_note
from events.types import OrderPlaced, OrderShipped


@runtime_checkable
class Handler(Protocol):
    def handle(self, event) -> str: ...


class BaseHandler:
    def describe(self) -> str:
        return type(self).__name__

    def renamed(self, name: str) -> Self:
        self.name = name
        return self


class PlacedHandler(BaseHandler):
    @override
    def describe(self) -> str:
        return "placed orders"

    def handle(self, event: OrderPlaced) -> str:
        return with_note(label(event["kind"], event["id"]), event.get("note"))


class ShippedHandler(BaseHandler):
    def handle(self, event: OrderShipped) -> str:
        return label(event["kind"], event["id"]) + f" via {event.get('carrier', '?')}"


@deprecated("Use PlacedHandler")
class LegacyHandler(PlacedHandler):
    pass
