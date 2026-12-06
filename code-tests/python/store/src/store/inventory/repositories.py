"""Inventory storage."""

from __future__ import annotations

from store.inventory.models import Reservation, StockItem, StockMovement, Warehouse
from store.persistence.repository import InMemoryRepository


class WarehouseRepository(InMemoryRepository[Warehouse]):
    entity_name = "warehouse"

    def active(self) -> list[Warehouse]:
        return self.find_where(lambda warehouse: warehouse.active)


class StockRepository(InMemoryRepository[StockItem]):
    entity_name = "stock item"

    def for_sku(self, sku: str) -> list[StockItem]:
        return self.find_where(lambda item: item.sku == sku)

    def find_in_warehouse(self, warehouse_id: str, sku: str) -> StockItem | None:
        return self.first_where(
            lambda item: item.warehouse_id == warehouse_id and item.sku == sku
        )


class MovementRepository(InMemoryRepository[StockMovement]):
    entity_name = "stock movement"

    def for_sku(self, sku: str) -> list[StockMovement]:
        return self.find_where(lambda movement: movement.sku == sku)


class ReservationRepository(InMemoryRepository[Reservation]):
    entity_name = "reservation"

    def for_reference(self, reference: str) -> list[Reservation]:
        return self.find_where(lambda reservation: reservation.reference == reference)

    def active(self) -> list[Reservation]:
        return self.find_where(lambda reservation: reservation.is_active)
