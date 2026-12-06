"""Shipping methods, quotes, shipments and tracking."""

from __future__ import annotations

from collections.abc import Iterator

from store.common.clock import Clock
from store.common.errors import InvalidStateError, NotFoundError, ValidationError
from store.common.events import ORDER_SHIPPED, EventBus
from store.common.identifiers import IdGenerator
from store.common.money import Money
from store.persistence.repository import InMemoryRepository
from store.shipping.models import (
    Package,
    Shipment,
    ShipmentStatus,
    ShippingMethod,
    TrackingEvent,
)
from store.shipping.rates import (
    FlatRateStrategy,
    FreeOverThresholdStrategy,
    RateStrategy,
    WeightRateStrategy,
    build_packages,
)

STATUS_ORDER = (
    ShipmentStatus.LABEL_CREATED,
    ShipmentStatus.IN_TRANSIT,
    ShipmentStatus.OUT_FOR_DELIVERY,
    ShipmentStatus.DELIVERED,
)


class ShipmentRepository(InMemoryRepository[Shipment]):
    entity_name = "shipment"

    def for_order(self, order_id: str) -> Shipment | None:
        return self.first_where(lambda shipment: shipment.order_id == order_id)

    def find_by_tracking(self, tracking_number: str) -> Shipment | None:
        return self.first_where(lambda shipment: shipment.tracking_number == tracking_number)


class ShippingService:
    def __init__(self, shipments: ShipmentRepository, ids: IdGenerator, clock: Clock,
                 events: EventBus | None = None) -> None:
        self._shipments = shipments
        self._ids = ids
        self._clock = clock
        self._events = events
        self._methods: dict[str, tuple[ShippingMethod, RateStrategy]] = {}

    def register_method(self, method: ShippingMethod, strategy: RateStrategy | None = None) -> None:
        self._methods[method.code] = (method, strategy or FlatRateStrategy())

    def method(self, code: str) -> ShippingMethod:
        if code not in self._methods:
            raise NotFoundError("shipping method", code)
        return self._methods[code][0]

    def quote(self, code: str, weights_by_sku: dict[str, int], order_value: Money) -> Money:
        method, strategy = self._methods.get(code) or self._raise_unknown(code)
        packages = build_packages(weights_by_sku)
        if not packages:
            return Money.zero(method.base_rate.currency)
        return strategy.quote(method, packages, order_value)

    def quote_all(self, weights_by_sku: dict[str, int], order_value: Money) -> dict[str, Money]:
        return {code: self.quote(code, weights_by_sku, order_value) for code in sorted(self._methods)}

    def create_shipment(self, order_id: str, code: str, weights_by_sku: dict[str, int],
                        cost: Money) -> Shipment:
        self.method(code)
        packages = build_packages(weights_by_sku)
        if not packages:
            raise ValidationError("nothing to ship")
        shipment = Shipment(id=self._ids.next_id("shp"), order_id=order_id, method_code=code,
                            packages=packages, tracking_number=self._tracking_number(),
                            cost=cost, created_at=self._clock.now())
        shipment.events.append(TrackingEvent(ShipmentStatus.LABEL_CREATED, "label created",
                                             self._clock.now(), "warehouse"))
        return self._shipments.add(shipment)

    def add_event(self, shipment_id: str, status: ShipmentStatus, description: str,
                  location: str = "") -> Shipment:
        shipment = self._shipments.get(shipment_id)
        if shipment.is_delivered:
            raise InvalidStateError("shipment already delivered")
        shipment.status = status
        shipment.events.append(TrackingEvent(status, description, self._clock.now(), location))
        if status is ShipmentStatus.IN_TRANSIT and self._events is not None:
            self._events.publish(ORDER_SHIPPED, {"order_id": shipment.order_id}, self._clock.now())
        return self._shipments.update(shipment)

    def advance(self, shipment_id: str) -> Shipment:
        shipment = self._shipments.get(shipment_id)
        position = STATUS_ORDER.index(shipment.status)
        if position + 1 >= len(STATUS_ORDER):
            raise InvalidStateError("shipment is already at its final status")
        next_status = STATUS_ORDER[position + 1]
        return self.add_event(shipment_id, next_status, next_status.value.replace("_", " "))

    def track(self, tracking_number: str) -> Iterator[TrackingEvent]:
        shipment = self._shipments.find_by_tracking(tracking_number)
        if shipment is None:
            raise NotFoundError("shipment", tracking_number)
        yield from shipment.events

    def for_order(self, order_id: str) -> Shipment | None:
        return self._shipments.for_order(order_id)

    def packages_of(self, shipment_id: str) -> list[Package]:
        return self._shipments.get(shipment_id).packages

    def _tracking_number(self) -> str:
        return "TRK" + self._ids.next_id("trk").split("-")[1]

    def _raise_unknown(self, code: str) -> tuple[ShippingMethod, RateStrategy]:
        raise NotFoundError("shipping method", code)


def default_methods() -> list[tuple[ShippingMethod, RateStrategy]]:
    standard = ShippingMethod("standard", "Standard delivery", Money.of("4.90"), Money.of("0.80"),
                              5, free_over=Money.of("50"))
    express = ShippingMethod("express", "Express delivery", Money.of("9.90"), Money.of("1.50"), 2)
    return [(standard, FreeOverThresholdStrategy(WeightRateStrategy())),
            (express, WeightRateStrategy())]
