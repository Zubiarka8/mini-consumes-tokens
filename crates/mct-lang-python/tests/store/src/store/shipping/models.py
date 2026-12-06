"""Shipping models."""

from __future__ import annotations

from dataclasses import dataclass, field
from datetime import datetime
from enum import Enum

from store.common.entities import Entity
from store.common.money import Money


class ShipmentStatus(Enum):
    LABEL_CREATED = "label_created"
    IN_TRANSIT = "in_transit"
    OUT_FOR_DELIVERY = "out_for_delivery"
    DELIVERED = "delivered"
    RETURNED_TO_SENDER = "returned_to_sender"


@dataclass(frozen=True)
class ShippingMethod:
    code: str
    name: str
    base_rate: Money
    per_kg_rate: Money
    estimated_days: int
    free_over: Money | None = None


@dataclass
class Package:
    weight_grams: int
    items: list[str] = field(default_factory=list)

    @property
    def weight_kg(self) -> float:
        return self.weight_grams / 1000


@dataclass(frozen=True)
class TrackingEvent:
    status: ShipmentStatus
    description: str
    occurred_at: datetime
    location: str = ""


@dataclass(kw_only=True)
class Shipment(Entity):
    order_id: str
    method_code: str
    packages: list[Package]
    tracking_number: str
    cost: Money
    status: ShipmentStatus = ShipmentStatus.LABEL_CREATED
    events: list[TrackingEvent] = field(default_factory=list)

    @property
    def total_weight_grams(self) -> int:
        return sum(package.weight_grams for package in self.packages)

    @property
    def is_delivered(self) -> bool:
        return self.status is ShipmentStatus.DELIVERED
