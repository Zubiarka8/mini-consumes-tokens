"""Sellable variants of a product, such as a size or a colour."""

from __future__ import annotations

from dataclasses import dataclass, field

from store.common.entities import Entity
from store.common.money import Money


@dataclass(kw_only=True)
class ProductVariant(Entity):
    product_id: str
    sku: str
    attributes: dict[str, str] = field(default_factory=dict)
    price_delta: Money | None = None
    active: bool = True

    def label(self) -> str:
        if not self.attributes:
            return self.sku
        parts = [f"{key}={value}" for key, value in sorted(self.attributes.items())]
        return f"{self.sku} [{', '.join(parts)}]"

    def apply_to(self, base_price: Money) -> Money:
        return base_price if self.price_delta is None else base_price + self.price_delta
