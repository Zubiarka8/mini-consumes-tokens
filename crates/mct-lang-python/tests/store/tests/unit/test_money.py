import unittest
from decimal import Decimal

from store.common.errors import ValidationError
from store.common.money import Money, round_money, sum_money, to_decimal


class MoneyTests(unittest.TestCase):
    def test_rounds_to_cents(self) -> None:
        self.assertEqual(round_money(Decimal("1.005")), Decimal("1.01"))
        self.assertEqual(Money.of("2.345").amount, Decimal("2.35"))

    def test_addition_and_subtraction(self) -> None:
        self.assertEqual(Money.of(5) + Money.of("2.50"), Money.of("7.50"))
        self.assertEqual(Money.of(5) - Money.of("2.50"), Money.of("2.50"))

    def test_currency_mismatch_is_rejected(self) -> None:
        with self.assertRaises(ValidationError):
            Money.of(1, "EUR") + Money.of(1, "USD")

    def test_multiplication_both_sides(self) -> None:
        self.assertEqual(Money.of("1.10") * 3, Money.of("3.30"))
        self.assertEqual(3 * Money.of("1.10"), Money.of("3.30"))

    def test_negation_and_zero(self) -> None:
        self.assertEqual(-Money.of(4), Money.of(-4))
        self.assertTrue(Money.zero().is_zero())
        self.assertFalse(Money.of("0.01").is_zero())

    def test_ordering(self) -> None:
        self.assertLess(Money.of(1), Money.of(2))
        self.assertGreaterEqual(Money.of(2), Money.of(2))
        self.assertEqual(max(Money.of(1), Money.of(9)), Money.of(9))

    def test_percentage(self) -> None:
        self.assertEqual(Money.of(200).percentage(Decimal("12.5")), Money.of(25))

    def test_clamp_to(self) -> None:
        self.assertEqual(Money.of(50).clamp_to(Money.of(30)), Money.of(30))
        self.assertEqual(Money.of(10).clamp_to(Money.of(30)), Money.of(10))

    def test_sum_of_empty_is_zero(self) -> None:
        self.assertEqual(sum_money([]), Money.zero())
        self.assertEqual(sum_money([Money.of(1), Money.of(2)]), Money.of(3))

    def test_to_decimal_accepts_text_and_ints(self) -> None:
        self.assertEqual(to_decimal("3.5"), Decimal("3.5"))
        self.assertEqual(to_decimal(4), Decimal(4))

    def test_string_form(self) -> None:
        self.assertEqual(str(Money.of("3.5")), "3.50 EUR")

    def test_frozen(self) -> None:
        with self.assertRaises(Exception):
            Money.of(1).amount = Decimal(2)  # type: ignore[misc]


if __name__ == "__main__":
    unittest.main()
