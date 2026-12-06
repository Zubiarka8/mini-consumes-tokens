"""Inventory models: warehouses, stock items, movements and reservations."""

from __future__ import annotations

from dataclasses import dataclass
from datetime import datetime
from enum import Enum

from store.common.entities import Entity


class MovementKind(Enum):
    RECEIPT = "receipt"
    ADJUSTMENT = "adjustment"
    SHIPMENT = "shipment"
    RETURN = "return"
    TRANSFER = "transfer"


class ReservationStatus(Enum):
    ACTIVE = "active"
    RELEASED = "released"
    COMMITTED = "committed"
    EXPIRED = "expired"


@dataclass(kw_only=True)
class Warehouse(Entity):
    name: str
    city: str
    active: bool = True


@dataclass(kw_only=True)
class StockItem(Entity):
    warehouse_id: str
    sku: str
    on_hand: int = 0
    reserved: int = 0

    @property
    def available(self) -> int:
        return self.on_hand - self.reserved

    def can_reserve(self, quantity: int) -> bool:
        return 0 < quantity <= self.available


@dataclass(kw_only=True)
class StockMovement(Entity):
    sku: str
    warehouse_id: str
    kind: MovementKind
    quantity: int
    reason: str = ""

    @property
    def is_inbound(self) -> bool:
        return self.quantity > 0


@dataclass(kw_only=True)
class Reservation(Entity):
    reference: str
    sku: str
    warehouse_id: str
    quantity: int
    expires_at: datetime
    status: ReservationStatus = ReservationStatus.ACTIVE

    @property
    def is_active(self) -> bool:
        return self.status is ReservationStatus.ACTIVE
