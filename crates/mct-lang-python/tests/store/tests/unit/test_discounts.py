import unittest
from decimal import Decimal

from store.common.errors import ValidationError
from store.common.money import Money
from store.pricing.discounts import (
    CompositeDiscount,
    CompositionMode,
    Discount,
    FixedAmountDiscount,
    PercentageDiscount,
    PricingContext,
    PricingLine,
    QuantityDiscount,
)


def context(*pairs: tuple[str, int]) -> PricingContext:
    lines = [PricingLine(sku="S" + str(index), unit_price=Money.of(price), quantity=quantity)
             for index, (price, quantity) in enumerate(pairs)]
    return PricingContext(lines=lines)


class ContextTests(unittest.TestCase):
    def test_subtotal_and_count(self) -> None:
        ctx = context(("10", 2), ("5", 1))
        self.assertEqual(ctx.subtotal, Money.of(25))
        self.assertEqual(ctx.item_count, 3)

    def test_empty_context(self) -> None:
        self.assertEqual(PricingContext(lines=[]).subtotal, Money.zero())


class PercentageTests(unittest.TestCase):
    def test_ten_percent(self) -> None:
        discount = PercentageDiscount("ten", Decimal("10"))
        self.assertEqual(discount.amount_for(context(("50", 2))), Money.of(10))

    def test_maximum_caps_the_amount(self) -> None:
        discount = PercentageDiscount("capped", Decimal("50"), maximum=Money.of(5))
        self.assertEqual(discount.amount_for(context(("100", 1))), Money.of(5))

    def test_out_of_range_percent_is_rejected(self) -> None:
        with self.assertRaises(ValidationError):
            PercentageDiscount("bad", Decimal("150"))


class FixedAmountTests(unittest.TestCase):
    def test_never_exceeds_subtotal(self) -> None:
        discount = FixedAmountDiscount("five", Money.of(5))
        self.assertEqual(discount.amount_for(context(("3", 1))), Money.of(3))
        self.assertEqual(discount.amount_for(context(("30", 1))), Money.of(5))


class QuantityTests(unittest.TestCase):
    def test_not_applicable_below_minimum(self) -> None:
        discount = QuantityDiscount("bulk", 3, Decimal("10"))
        self.assertFalse(discount.is_applicable(context(("10", 2))))
        self.assertTrue(discount.is_applicable(context(("10", 3))))

    def test_amount_when_applicable(self) -> None:
        discount = QuantityDiscount("bulk", 3, Decimal("10"))
        self.assertEqual(discount.amount_for(context(("10", 3))), Money.of(3))


class CompositeTests(unittest.TestCase):
    def children(self) -> list[Discount]:
        return [PercentageDiscount("ten", Decimal("10")), FixedAmountDiscount("five", Money.of(5))]

    def test_stack_adds_children(self) -> None:
        composite = CompositeDiscount("both", self.children(), CompositionMode.STACK)
        self.assertEqual(composite.amount_for(context(("100", 1))), Money.of(15))

    def test_best_of_picks_largest(self) -> None:
        composite = CompositeDiscount("best", self.children(), CompositionMode.BEST_OF)
        self.assertEqual(composite.amount_for(context(("100", 1))), Money.of(10))
        self.assertEqual(composite.amount_for(context(("20", 1))), Money.of(5))

    def test_describe_mentions_children(self) -> None:
        composite = CompositeDiscount("both", self.children())
        self.assertIn("ten", composite.describe())

    def test_abstract_base_cannot_be_built(self) -> None:
        with self.assertRaises(TypeError):
            Discount("x")  # type: ignore[abstract]


if __name__ == "__main__":
    unittest.main()
