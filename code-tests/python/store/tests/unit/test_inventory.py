import unittest

from store.common.errors import InsufficientStockError
from store.inventory.models import ReservationStatus
from tests.support import StoreTestCase


class InventoryTests(StoreTestCase):
    def test_reserve_reduces_availability_not_on_hand(self) -> None:
        inventory = self.app.inventory
        inventory.reserve("ref-1", "HOM-1001", 4)
        self.assertEqual(inventory.available("HOM-1001"), 11)
        self.assertEqual(inventory.on_hand("HOM-1001"), 15)

    def test_reserve_more_than_available_fails(self) -> None:
        with self.assertRaises(InsufficientStockError):
            self.app.inventory.reserve("ref-1", "HOM-1002", 100)
        self.assertEqual(self.app.inventory.available("HOM-1002"), 6)

    def test_release_restores_availability(self) -> None:
        inventory = self.app.inventory
        inventory.reserve("ref-1", "HOM-1001", 4)
        self.assertEqual(inventory.release_reference("ref-1"), 1)
        self.assertEqual(inventory.available("HOM-1001"), 15)

    def test_commit_reduces_on_hand(self) -> None:
        inventory = self.app.inventory
        inventory.reserve("ref-1", "HOM-1001", 4)
        movements = inventory.commit_reference("ref-1")
        self.assertEqual(sum(abs(m.quantity) for m in movements), 4)
        self.assertEqual(inventory.on_hand("HOM-1001"), 11)
        self.assertEqual(inventory.available("HOM-1001"), 11)

    def test_reservations_expire_with_the_clock(self) -> None:
        inventory = self.app.inventory
        inventory.reserve("ref-1", "HOM-1001", 2)
        self.clock.advance(hours=2)
        self.assertEqual(inventory.expire_reservations(), 1)
        self.assertEqual(inventory.available("HOM-1001"), 15)

    def test_unexpired_reservation_is_kept(self) -> None:
        self.app.inventory.reserve("ref-1", "HOM-1001", 2)
        self.clock.advance(minutes=5)
        self.assertEqual(self.app.inventory.expire_reservations(), 0)

    def test_restock_return_adds_stock(self) -> None:
        self.app.inventory.restock_return("HOM-1001", 3)
        self.assertEqual(self.app.inventory.on_hand("HOM-1001"), 18)

    def test_adjust_sets_absolute_quantity(self) -> None:
        warehouse = self.app.inventory.stock_levels()[0].warehouse_id
        self.app.inventory.adjust(warehouse, "HOM-1001", 7, "count")
        self.assertTrue(any(m.sku == "HOM-1001" for m in self.app.inventory.movements_for("HOM-1001")))

    def test_movements_are_recorded(self) -> None:
        self.app.inventory.reserve("ref-1", "HOM-1001", 1)
        self.app.inventory.commit_reference("ref-1")
        self.assertTrue(self.app.inventory.movements_for("HOM-1001"))

    def test_reservation_status_after_release(self) -> None:
        reservation = self.app.inventory.reserve("ref-1", "HOM-1001", 1)[0]
        released = self.app.inventory.release(reservation.id)
        self.assertIs(released.status, ReservationStatus.RELEASED)


if __name__ == "__main__":
    unittest.main()
