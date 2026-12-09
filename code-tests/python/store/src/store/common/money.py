"""Monetary values built on :class:`decimal.Decimal`."""

from __future__ import annotations

from dataclasses import dataclass
from decimal import ROUND_HALF_UP, Decimal
from functools import total_ordering

from store.common.errors import ValidationError
from store.constants import DEFAULT_CURRENCY, MONEY_PRECISION, SUPPORTED_CURRENCIES


def round_money(value: Decimal) -> Decimal:
    """Round a decimal to cents using bankers-free half-up rounding."""
    return value.quantize(MONEY_PRECISION, rounding=ROUND_HALF_UP)


def to_decimal(value: int | str | Decimal) -> Decimal:
    if isinstance(value, float):
        raise ValidationError("floats are not accepted for monetary values")
    try:
        return Decimal(value)
    except Exception as error:  # noqa: BLE001 - decimal raises several types
        raise ValidationError(f"invalid monetary value: {value!r}") from error


@total_ordering
@dataclass(frozen=True)
class Money:
    """An amount in a single currency."""

    amount: Decimal
    currency: str = DEFAULT_CURRENCY

    def __post_init__(self) -> None:
        if self.currency not in SUPPORTED_CURRENCIES:
            raise ValidationError(f"unsupported currency: {self.currency}")
        object.__setattr__(self, "amount", round_money(to_decimal(self.amount)))

    @classmethod
    def of(cls, value: int | str | Decimal, currency: str = DEFAULT_CURRENCY) -> Money:
        return cls(to_decimal(value), currency)

    @classmethod
    def zero(cls, currency: str = DEFAULT_CURRENCY) -> Money:
        return cls(Decimal("0"), currency)

    def _check(self, other: Money) -> None:
        if self.currency != other.currency:
            raise ValidationError(f"currency mismatch: {self.currency} vs {other.currency}")

    def __add__(self, other: Money) -> Money:
        self._check(other)
        return Money(self.amount + other.amount, self.currency)

    def __sub__(self, other: Money) -> Money:
        self._check(other)
        return Money(self.amount - other.amount, self.currency)

    def __mul__(self, factor: int | Decimal) -> Money:
        return Money(self.amount * Decimal(factor), self.currency)

    __rmul__ = __mul__

    def __neg__(self) -> Money:
        return Money(-self.amount, self.currency)

    def __lt__(self, other: Money) -> bool:
        self._check(other)
        return self.amount < other.amount

    def percentage(self, percent: Decimal) -> Money:
        """Return ``percent`` percent of this amount."""
        return Money(self.amount * percent / Decimal(100), self.currency)

    def is_zero(self) -> bool:
        return self.amount == 0

    def clamp_to(self, maximum: Money) -> Money:
        return self if self <= maximum else maximum

    def __str__(self) -> str:
        return f"{self.amount} {self.currency}"


def sum_money(values: list[Money] | tuple[Money, ...], currency: str = DEFAULT_CURRENCY) -> Money:
    total = Money.zero(currency)
    for value in values:
        total = total + value
    return total
