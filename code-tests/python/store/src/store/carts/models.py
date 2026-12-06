"""Shopping cart models."""

from __future__ import annotations

from dataclasses import dataclass, field
from enum import Enum

from store.common.entities import AuditedEntity
from store.common.errors import InvalidStateError, NotFoundError
from store.common.money import Money


class CartStatus(Enum):
    OPEN = "open"
    CHECKED_OUT = "checked_out"
    ABANDONED = "abandoned"


@dataclass
class CartItem:
    product_id: str
    sku: str
    name: str
    unit_price: Money
    quantity: int
    variant_id: str | None = None
    requires_shipping: bool = True
    weight_grams: int = 0
    category_id: str | None = None

    @property
    def key(self) -> tuple[str, str | None]:
        return (self.product_id, self.variant_id)

    @property
    def line_total(self) -> Money:
        return self.unit_price * self.quantity


@dataclass(kw_only=True)
class Cart(AuditedEntity):
    customer_id: str
    items: list[CartItem] = field(default_factory=list)
    coupon_codes: list[str] = field(default_factory=list)
    status: CartStatus = CartStatus.OPEN

    def ensure_open(self) -> None:
        if self.status is not CartStatus.OPEN:
            raise InvalidStateError(f"cart {self.id} is {self.status.value}")

    def find_item(self, product_id: str, variant_id: str | None = None) -> CartItem | None:
        for item in self.items:
            if item.key == (product_id, variant_id):
                return item
        return None

    def get_item(self, product_id: str, variant_id: str | None = None) -> CartItem:
        item = self.find_item(product_id, variant_id)
        if item is None:
            raise NotFoundError("cart item", product_id)
        return item

    @property
    def subtotal(self) -> Money:
        total = Money.zero()
        for item in self.items:
            total = total + item.line_total
        return total

    @property
    def item_count(self) -> int:
        return sum(item.quantity for item in self.items)

    @property
    def is_empty(self) -> bool:
        return not self.items

    @property
    def needs_shipping(self) -> bool:
        return any(item.requires_shipping for item in self.items)
