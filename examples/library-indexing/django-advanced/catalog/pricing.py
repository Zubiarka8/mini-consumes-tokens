"""Price rules with no Django import, so they test alone."""
from decimal import ROUND_HALF_UP, Decimal

VAT_RATE = Decimal("0.21")


def with_vat(price_cents):
    gross = Decimal(price_cents) * (1 + VAT_RATE)
    return int(gross.quantize(Decimal("1"), rounding=ROUND_HALF_UP))


def format_eur(price_cents):
    return f"{Decimal(price_cents) / 100:.2f} EUR"


def slug_for(name):
    words = "".join(c if c.isalnum() else " " for c in name.lower()).split()
    return "-".join(words)
