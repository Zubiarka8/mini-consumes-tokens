"""Price formatting with no Django import, so it tests alone."""

from decimal import Decimal


def format_price(amount: Decimal) -> str:
    return f"{Decimal(amount):.2f} EUR"
