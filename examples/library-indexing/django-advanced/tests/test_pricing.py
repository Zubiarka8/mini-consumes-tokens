import importlib.util
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("pricing", Path(__file__).resolve().parents[1] / "catalog" / "pricing.py")
pricing = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pricing)


class PricingTests(unittest.TestCase):
    def test_vat_rounds_half_up(self):
        self.assertEqual(pricing.with_vat(1000), 1210)
        self.assertEqual(pricing.with_vat(50), 61)  # 60.5 -> 61

    def test_format_and_slug(self):
        self.assertEqual(pricing.format_eur(650), "6.50 EUR")
        self.assertEqual(pricing.slug_for("  Desk Lamp, XL! "), "desk-lamp-xl")


if __name__ == "__main__":
    unittest.main()
