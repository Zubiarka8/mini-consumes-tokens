"""Shared fixtures for the test suites."""

from __future__ import annotations

import io
import unittest
from datetime import datetime, timezone

from store.application import StoreApplication, build_application
from store.common.clock import FixedClock
from store.configuration import StoreConfiguration
from store.interface.sample_data import SampleData, seed_sample_data
from store.orders.checkout import CheckoutRequest
from store.orders.models import Order

START = datetime(2026, 1, 15, 9, 0, tzinfo=timezone.utc)
GOOD_CARD = {"card_number": "4242424242424242"}


class StoreTestCase(unittest.TestCase):
    """Builds a fresh seeded application with a fixed clock for every test."""

    app: StoreApplication
    data: SampleData
    clock: FixedClock
    output: io.StringIO

    def setUp(self) -> None:
        self.clock = FixedClock(START)
        self.output = io.StringIO()
        self.app = build_application(StoreConfiguration(), clock=self.clock, stream=self.output)
        self.data = seed_sample_data(self.app)
        self.customer = self.app.customers.search_by_name("Ana")[0]

    def product(self, sku: str):
        found = self.app.catalog.get_by_sku(sku)
        assert found is not None, sku
        return found

    def fill_cart(self, *items: tuple[str, int]) -> str:
        cart = self.app.carts.get_or_create(self.customer.id)
        for sku, quantity in items:
            self.app.carts.add_item(cart.id, self.product(sku).id, quantity)
        return cart.id

    def place_order(self, *items: tuple[str, int], payment: str = "card") -> Order:
        cart_id = self.fill_cart(*items or (("HOM-1001", 1),))
        details = GOOD_CARD if payment == "card" else {}
        return self.app.checkout.checkout(CheckoutRequest(cart_id, payment, payment_details=details))

    def deliver(self, order: Order) -> Order:
        self.app.orders.pack(order.id)
        self.app.orders.ship(order.id)
        return self.app.orders.deliver(order.id)
