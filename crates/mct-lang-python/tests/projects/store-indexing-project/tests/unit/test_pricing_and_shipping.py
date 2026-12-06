import unittest
from decimal import Decimal

from store.common.errors import NotFoundError
from store.common.money import Money
from store.pricing.discounts import PricingContext, PricingLine
from store.pricing.tax import TaxRule, TaxTable, default_tax_table
from store.shipping.models import ShipmentStatus
from tests.support import StoreTestCase


class TaxTests(unittest.TestCase):
    def test_default_table_has_a_standard_rate(self) -> None:
        rate = default_tax_table().rate_for("ES")
        self.assertGreater(rate, Decimal("0"))
        self.assertLess(rate, Decimal("1"))

    def test_tax_on_amount(self) -> None:
        table = TaxTable([TaxRule("ES", "standard", Decimal("0.21"))])
        self.assertEqual(table.tax_on(Money.of(100), "ES"), Money.of(21))

    def test_added_rule_wins(self) -> None:
        table = TaxTable([TaxRule("ES", "standard", Decimal("0.21"))])
        table.add_rule(TaxRule("ES", "reduced", Decimal("0.10")))
        self.assertEqual(table.tax_on(Money.of(100), "ES", "reduced"), Money.of(10))


class PricingEngineTests(StoreTestCase):
    def context(self, *codes: str) -> PricingContext:
        line = PricingLine(sku="HOM-1001", unit_price=Money.of("24.90"), quantity=2)
        return PricingContext(lines=[line], coupon_codes=list(codes))

    def test_totals_add_up(self) -> None:
        result = self.app.pricing.price(self.context())
        self.assertEqual(result.total, result.subtotal - result.discount_total + result.tax_total)

    def test_coupon_reduces_total(self) -> None:
        plain = self.app.pricing.price(self.context())
        discounted = self.app.pricing.price(self.context("WELCOME10"))
        self.assertLess(discounted.total, plain.total)
        self.assertTrue(discounted.applied)

    def test_redeeming_counts_the_coupon(self) -> None:
        result = self.app.pricing.price(self.context("WELCOME10"))
        self.app.pricing.redeem(result)
        coupon = self.app.coupons.resolve(["WELCOME10"], self.context("WELCOME10"))[0]
        self.assertGreaterEqual(coupon.used_count, 1)


class ShippingTests(StoreTestCase):
    def test_methods_are_registered(self) -> None:
        quotes = self.app.shipping.quote_all({"HOM-1001": 1200}, Money.of(30))
        self.assertIn("standard", quotes)
        self.assertGreaterEqual(len(quotes), 2)

    def test_unknown_method(self) -> None:
        with self.assertRaises(NotFoundError):
            self.app.shipping.quote("teleport", {"HOM-1001": 1}, Money.of(10))

    def test_heavier_parcels_cost_no_less(self) -> None:
        light = self.app.shipping.quote("standard", {"HOM-1001": 500}, Money.of(10))
        heavy = self.app.shipping.quote("standard", {"HOM-1001": 9000}, Money.of(10))
        self.assertLessEqual(light, heavy)

    def test_shipment_tracking_after_delivery(self) -> None:
        order = self.deliver(self.place_order(("HOM-1001", 1)))
        shipment = self.app.shipping.for_order(order.id)
        self.assertIsNotNone(shipment)
        events = list(self.app.shipping.track(shipment.tracking_number))
        self.assertIs(events[-1].status, ShipmentStatus.DELIVERED)

    def test_packages_cover_every_unit(self) -> None:
        order = self.place_order(("HOM-1001", 3))
        shipment = self.app.shipping.for_order(order.id)
        self.assertTrue(self.app.shipping.packages_of(shipment.id))


if __name__ == "__main__":
    unittest.main()
