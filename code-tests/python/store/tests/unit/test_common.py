import unittest
from datetime import datetime, timezone

from store.common.clock import FixedClock
from store.common.errors import InsufficientStockError, NotFoundError, StoreError
from store.common.events import ORDER_PLACED, EventBus
from store.common.identifiers import IdGenerator, split_id
from store.common.pagination import chunked, paginate


class IdentifierTests(unittest.TestCase):
    def test_sequences_are_per_prefix(self) -> None:
        ids = IdGenerator()
        self.assertEqual(ids.next_id("prd"), "prd-000001")
        self.assertEqual(ids.next_id("prd"), "prd-000002")
        self.assertEqual(ids.next_id("ord"), "ord-000001")

    def test_reset(self) -> None:
        ids = IdGenerator(width=3)
        ids.next_id("x")
        ids.reset()
        self.assertEqual(ids.next_id("x"), "x-001")

    def test_split_id(self) -> None:
        self.assertEqual(split_id("cus-000042"), ("cus", 42))


class ClockTests(unittest.TestCase):
    def test_fixed_clock_advances(self) -> None:
        clock = FixedClock(datetime(2026, 1, 1, tzinfo=timezone.utc))
        clock.advance(days=2, hours=3)
        self.assertEqual(clock.now(), datetime(2026, 1, 3, 3, tzinfo=timezone.utc))

    def test_after_does_not_move_clock(self) -> None:
        clock = FixedClock(datetime(2026, 1, 1, tzinfo=timezone.utc))
        later = clock.after(minutes=30)
        self.assertGreater(later, clock.now())
        self.assertEqual(clock.now(), datetime(2026, 1, 1, tzinfo=timezone.utc))


class EventBusTests(unittest.TestCase):
    def test_publish_reaches_subscribers(self) -> None:
        bus = EventBus()
        seen: list[str] = []
        bus.subscribe(ORDER_PLACED, lambda event: seen.append(event.name))
        bus.publish(ORDER_PLACED, {"id": "1"})
        self.assertEqual(seen, [ORDER_PLACED])

    def test_unsubscribe(self) -> None:
        bus = EventBus()

        def handler(event) -> None:
            raise AssertionError("must not run")

        bus.subscribe("x", handler)
        self.assertTrue(bus.unsubscribe("x", handler))
        self.assertFalse(bus.unsubscribe("x", handler))
        bus.publish("x")
        self.assertEqual(bus.handler_count("x"), 0)


class ErrorTests(unittest.TestCase):
    def test_hierarchy(self) -> None:
        self.assertTrue(issubclass(InsufficientStockError, StoreError))
        self.assertTrue(issubclass(NotFoundError, StoreError))

    def test_not_found_message(self) -> None:
        self.assertIn("prd-1", str(NotFoundError("Product", "prd-1")))

    def test_insufficient_stock_details(self) -> None:
        error = InsufficientStockError("SKU", 5, 2)
        self.assertIn("SKU", str(error))


class PaginationTests(unittest.TestCase):
    def test_chunked(self) -> None:
        self.assertEqual(list(chunked([1, 2, 3, 4, 5], 2)), [[1, 2], [3, 4], [5]])

    def test_paginate(self) -> None:
        page = paginate(list(range(10)), 2, 4)
        self.assertEqual(list(page.items), [4, 5, 6, 7])


if __name__ == "__main__":
    unittest.main()
