"""Discount hierarchy: percentage, fixed amount, quantity and composite."""

from __future__ import annotations

from abc import ABC, abstractmethod
from dataclasses import dataclass, field
from decimal import Decimal
from enum import Enum

from store.common.errors import ValidationError
from store.common.money import Money


@dataclass(frozen=True)
class PricingLine:
    sku: str
    unit_price: Money
    quantity: int
    category_id: str | None = None
    tax_rate: Decimal = Decimal("0.21")

    @property
    def total(self) -> Money:
        return self.unit_price * self.quantity


@dataclass
class PricingContext:
    lines: list[PricingLine]
    coupon_codes: list[str] = field(default_factory=list)
    customer_id: str | None = None
    currency: str = "EUR"

    @property
    def subtotal(self) -> Money:
        total = Money.zero(self.currency)
        for line in self.lines:
            total = total + line.total
        return total

    @property
    def item_count(self) -> int:
        return sum(line.quantity for line in self.lines)


class Discount(ABC):
    """A rule that computes a monetary reduction for a pricing context."""

    def __init__(self, name: str) -> None:
        self.name = name

    @abstractmethod
    def amount_for(self, context: PricingContext) -> Money:
        """Return the reduction (never negative, never above the subtotal)."""

    def is_applicable(self, context: PricingContext) -> bool:
        return not self.amount_for(context).is_zero()

    def describe(self) -> str:
        return self.name

    def _cap(self, amount: Money, context: PricingContext) -> Money:
        return amount.clamp_to(context.subtotal)


class PercentageDiscount(Discount):
    def __init__(self, name: str, percent: Decimal, *, maximum: Money | None = None) -> None:
        super().__init__(name)
        if not Decimal(0) < percent <= Decimal(100):
            raise ValidationError("percentage must be in (0, 100]")
        self.percent = percent
        self.maximum = maximum

    def amount_for(self, context: PricingContext) -> Money:
        amount = context.subtotal.percentage(self.percent)
        if self.maximum is not None:
            amount = amount.clamp_to(self.maximum)
        return self._cap(amount, context)

    def describe(self) -> str:
        return f"{self.name} (-{self.percent}%)"


class FixedAmountDiscount(Discount):
    def __init__(self, name: str, amount: Money) -> None:
        super().__init__(name)
        self.amount = amount

    def amount_for(self, context: PricingContext) -> Money:
        if context.subtotal.is_zero():
            return Money.zero(context.currency)
        return self._cap(self.amount, context)

    def describe(self) -> str:
        return f"{self.name} (-{self.amount})"


class QuantityDiscount(Discount):
    """Percentage off lines that reach a minimum quantity."""

    def __init__(self, name: str, min_quantity: int, percent: Decimal, *,
                 sku: str | None = None) -> None:
        super().__init__(name)
        self.min_quantity = min_quantity
        self.percent = percent
        self.sku = sku

    def amount_for(self, context: PricingContext) -> Money:
        total = Money.zero(context.currency)
        for line in context.lines:
            if self.sku is not None and line.sku != self.sku:
                continue
            if line.quantity >= self.min_quantity:
                total = total + line.total.percentage(self.percent)
        return self._cap(total, context)

    def describe(self) -> str:
        return f"{self.name} (buy {self.min_quantity}+, -{self.percent}%)"


class CompositionMode(Enum):
    STACK = "stack"
    BEST_OF = "best_of"


class CompositeDiscount(Discount):
    def __init__(self, name: str, children: list[Discount],
                 mode: CompositionMode = CompositionMode.STACK) -> None:
        super().__init__(name)
        self.children = children
        self.mode = mode

    def amount_for(self, context: PricingContext) -> Money:
        amounts = [child.amount_for(context) for child in self.children]
        if not amounts:
            return Money.zero(context.currency)
        if self.mode is CompositionMode.BEST_OF:
            return max(amounts)
        total = Money.zero(context.currency)
        for amount in amounts:
            total = total + amount
        return self._cap(total, context)

    def describe(self) -> str:
        inner = ", ".join(child.describe() for child in self.children)
        return f"{self.name} [{self.mode.value}: {inner}]"
