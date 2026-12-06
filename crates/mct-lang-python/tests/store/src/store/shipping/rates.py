"""Rate calculation strategies and package building."""

from __future__ import annotations

import math
from abc import ABC, abstractmethod
from decimal import Decimal

from store.common.money import Money
from store.constants import MAX_PACKAGE_WEIGHT_GRAMS
from store.shipping.models import Package, ShippingMethod


class RateStrategy(ABC):
    @abstractmethod
    def quote(self, method: ShippingMethod, packages: list[Package], order_value: Money) -> Money:
        """Return the shipping price for the packages."""


class FlatRateStrategy(RateStrategy):
    def quote(self, method: ShippingMethod, packages: list[Package], order_value: Money) -> Money:
        return method.base_rate * len(packages)


class WeightRateStrategy(RateStrategy):
    def quote(self, method: ShippingMethod, packages: list[Package], order_value: Money) -> Money:
        total = Money.zero(method.base_rate.currency)
        for package in packages:
            billable_kg = max(1, math.ceil(package.weight_kg))
            total = total + method.base_rate + method.per_kg_rate * Decimal(billable_kg - 1)
        return total


class FreeOverThresholdStrategy(RateStrategy):
    """Wraps another strategy and waives the price above a threshold."""

    def __init__(self, inner: RateStrategy) -> None:
        self._inner = inner

    def quote(self, method: ShippingMethod, packages: list[Package], order_value: Money) -> Money:
        if method.free_over is not None and order_value >= method.free_over:
            return Money.zero(method.base_rate.currency)
        return self._inner.quote(method, packages, order_value)


def build_packages(weights_by_sku: dict[str, int],
                   limit: int = MAX_PACKAGE_WEIGHT_GRAMS) -> list[Package]:
    """Greedy packing: fill each package up to ``limit`` grams."""
    packages: list[Package] = []
    current = Package(0)
    for sku, weight in sorted(weights_by_sku.items()):
        if current.weight_grams + weight > limit and current.items:
            packages.append(current)
            current = Package(0)
        current.weight_grams += weight
        current.items.append(sku)
    if current.items:
        packages.append(current)
    return packages
