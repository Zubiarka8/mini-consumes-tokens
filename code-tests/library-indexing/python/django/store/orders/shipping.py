"""Shipment state machine and tracking history."""

from datetime import datetime

from django.db import transaction
from django.utils import timezone

from .models import (
    Order,
    Shipment,
    ShipmentEvent,
)

Status = Shipment.Status
TRANSITIONS: dict[str, frozenset[str]] = {
    Status.PENDING: frozenset({Status.PACKED, Status.CANCELLED}),
    Status.PACKED: frozenset({Status.IN_TRANSIT, Status.CANCELLED}),
    Status.IN_TRANSIT: frozenset({Status.DELIVERED}),
    Status.DELIVERED: frozenset(),
    Status.CANCELLED: frozenset(),
}
ORDER_STATUS_AFTER = {
    Status.IN_TRANSIT: Order.Status.SHIPPED,
    Status.DELIVERED: Order.Status.DELIVERED,
}


class InvalidTransition(Exception):
    pass


def open_shipment(order: Order) -> Shipment:
    shipment = Shipment.objects.create(order=order)
    ShipmentEvent.objects.create(
        shipment=shipment, status=Status.PENDING, note="Order received", occurred_at=timezone.now()
    )
    return shipment


def allowed_next(shipment: Shipment) -> list[str]:
    return sorted(TRANSITIONS[shipment.status])


@transaction.atomic
def advance_shipment(
    shipment: Shipment, status: str, note: str = "", at: datetime | None = None
) -> ShipmentEvent:
    shipment = Shipment.objects.select_for_update().select_related("order").get(pk=shipment.pk)
    if status not in TRANSITIONS[shipment.status]:
        raise InvalidTransition(
            f"A {shipment.get_status_display().lower()} shipment cannot become {status}."
        )
    shipment.status = status
    if status == Status.IN_TRANSIT and not shipment.tracking_number:
        shipment.tracking_number = f"LC{shipment.order_id:08d}"
    shipment.save(update_fields=["status", "tracking_number"])
    if status in ORDER_STATUS_AFTER:
        Order.objects.filter(pk=shipment.order_id).update(status=ORDER_STATUS_AFTER[status])
    return ShipmentEvent.objects.create(
        shipment=shipment, status=status, note=note, occurred_at=at or timezone.now()
    )


def delivered_at(shipment: Shipment) -> datetime | None:
    event = shipment.events.filter(status=Status.DELIVERED).last()
    return event.occurred_at if event else None
