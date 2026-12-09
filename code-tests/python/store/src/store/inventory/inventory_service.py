"""Stock levels, adjustments and reservations."""

from __future__ import annotations

from datetime import timedelta

from store.common.clock import Clock
from store.common.errors import InsufficientStockError, InvalidStateError, ValidationError
from store.common.events import STOCK_LOW, EventBus
from store.common.identifiers import IdGenerator
from store.constants import RESERVATION_TTL_MINUTES
from store.inventory.models import (
    MovementKind,
    Reservation,
    ReservationStatus,
    StockItem,
    StockMovement,
    Warehouse,
)
from store.inventory.repositories import (
    MovementRepository,
    ReservationRepository,
    StockRepository,
    WarehouseRepository,
)

LOW_STOCK_THRESHOLD = 3


class InventoryService:
    def __init__(self, warehouses: WarehouseRepository, stock: StockRepository,
                 movements: MovementRepository, reservations: ReservationRepository,
                 ids: IdGenerator, clock: Clock, events: EventBus | None = None) -> None:
        self._warehouses = warehouses
        self._stock = stock
        self._movements = movements
        self._reservations = reservations
        self._ids = ids
        self._clock = clock
        self._events = events

    def add_warehouse(self, name: str, city: str) -> Warehouse:
        warehouse = Warehouse(id=self._ids.next_id("whs"), name=name, city=city,
                              created_at=self._clock.now())
        return self._warehouses.add(warehouse)

    def available(self, sku: str) -> int:
        active_ids = {warehouse.id for warehouse in self._warehouses.active()}
        return sum(item.available for item in self._stock.for_sku(sku)
                   if item.warehouse_id in active_ids)

    def on_hand(self, sku: str) -> int:
        return sum(item.on_hand for item in self._stock.for_sku(sku))

    def has_availability(self, sku: str, quantity: int) -> bool:
        return self.available(sku) >= quantity

    def receive(self, warehouse_id: str, sku: str, quantity: int, reason: str = "receipt") -> StockItem:
        if quantity <= 0:
            raise ValidationError("received quantity must be positive")
        self._warehouses.get(warehouse_id)
        item = self._get_or_create(warehouse_id, sku)
        item.on_hand += quantity
        self._stock.update(item)
        self._record(sku, warehouse_id, MovementKind.RECEIPT, quantity, reason)
        return item

    def adjust(self, warehouse_id: str, sku: str, new_on_hand: int, reason: str) -> StockItem:
        item = self._get_or_create(warehouse_id, sku)
        if new_on_hand < item.reserved:
            raise InvalidStateError("cannot adjust below the reserved quantity")
        delta = new_on_hand - item.on_hand
        item.on_hand = new_on_hand
        self._stock.update(item)
        self._record(sku, warehouse_id, MovementKind.ADJUSTMENT, delta, reason)
        self._warn_if_low(item)
        return item

    def reserve(self, reference: str, sku: str, quantity: int) -> list[Reservation]:
        """Reserve ``quantity`` units, spreading over warehouses when needed."""
        if quantity <= 0:
            raise ValidationError("reserved quantity must be positive")
        if not self.has_availability(sku, quantity):
            raise InsufficientStockError(sku, quantity, self.available(sku))
        remaining = quantity
        made: list[Reservation] = []
        for item in self._candidates(sku):
            if remaining == 0:
                break
            take = min(item.available, remaining)
            item.reserved += take
            self._stock.update(item)
            made.append(self._new_reservation(reference, item, take))
            remaining -= take
        return made

    def release(self, reservation_id: str) -> Reservation:
        reservation = self._reservations.get(reservation_id)
        if not reservation.is_active:
            raise InvalidStateError(f"reservation {reservation_id} is not active")
        self._free(reservation)
        reservation.status = ReservationStatus.RELEASED
        return self._reservations.update(reservation)

    def release_reference(self, reference: str) -> int:
        released = 0
        for reservation in self._reservations.for_reference(reference):
            if reservation.is_active:
                self.release(reservation.id)
                released += 1
        return released

    def commit_reference(self, reference: str) -> list[StockMovement]:
        """Turn active reservations into shipped stock."""
        movements: list[StockMovement] = []
        for reservation in self._reservations.for_reference(reference):
            if not reservation.is_active:
                continue
            item = self._stock.find_in_warehouse(reservation.warehouse_id, reservation.sku)
            assert item is not None
            item.on_hand -= reservation.quantity
            item.reserved -= reservation.quantity
            self._stock.update(item)
            reservation.status = ReservationStatus.COMMITTED
            self._reservations.update(reservation)
            movements.append(self._record(reservation.sku, reservation.warehouse_id,
                                          MovementKind.SHIPMENT, -reservation.quantity, reference))
            self._warn_if_low(item)
        return movements

    def restock_return(self, sku: str, quantity: int, reason: str = "customer return") -> StockItem:
        warehouses = self._warehouses.active()
        if not warehouses:
            raise InvalidStateError("no active warehouse can accept the return")
        item = self._get_or_create(warehouses[0].id, sku)
        item.on_hand += quantity
        self._stock.update(item)
        self._record(sku, warehouses[0].id, MovementKind.RETURN, quantity, reason)
        return item

    def expire_reservations(self) -> int:
        now = self._clock.now()
        expired = 0
        for reservation in self._reservations.active():
            if reservation.expires_at <= now:
                self._free(reservation)
                reservation.status = ReservationStatus.EXPIRED
                self._reservations.update(reservation)
                expired += 1
        return expired

    def movements_for(self, sku: str) -> list[StockMovement]:
        return self._movements.for_sku(sku)

    def stock_levels(self) -> list[StockItem]:
        return self._stock.list_all()

    def _candidates(self, sku: str) -> list[StockItem]:
        active_ids = {warehouse.id for warehouse in self._warehouses.active()}
        items = [item for item in self._stock.for_sku(sku)
                 if item.warehouse_id in active_ids and item.available > 0]
        return sorted(items, key=lambda item: item.available, reverse=True)

    def _get_or_create(self, warehouse_id: str, sku: str) -> StockItem:
        item = self._stock.find_in_warehouse(warehouse_id, sku)
        if item is None:
            item = StockItem(id=self._ids.next_id("stk"), warehouse_id=warehouse_id, sku=sku,
                             created_at=self._clock.now())
            self._stock.add(item)
        return item

    def _new_reservation(self, reference: str, item: StockItem, quantity: int) -> Reservation:
        reservation = Reservation(
            id=self._ids.next_id("rsv"), reference=reference, sku=item.sku,
            warehouse_id=item.warehouse_id, quantity=quantity,
            expires_at=self._clock.now() + timedelta(minutes=RESERVATION_TTL_MINUTES),
            created_at=self._clock.now(),
        )
        return self._reservations.add(reservation)

    def _free(self, reservation: Reservation) -> None:
        item = self._stock.find_in_warehouse(reservation.warehouse_id, reservation.sku)
        if item is not None:
            item.reserved -= reservation.quantity
            self._stock.update(item)

    def _record(self, sku: str, warehouse_id: str, kind: MovementKind, quantity: int,
                reason: str) -> StockMovement:
        movement = StockMovement(id=self._ids.next_id("mov"), sku=sku, warehouse_id=warehouse_id,
                                 kind=kind, quantity=quantity, reason=reason,
                                 created_at=self._clock.now())
        return self._movements.add(movement)

    def _warn_if_low(self, item: StockItem) -> None:
        if self._events is not None and item.available <= LOW_STOCK_THRESHOLD:
            self._events.publish(STOCK_LOW, {"sku": item.sku, "available": item.available},
                                 self._clock.now())
