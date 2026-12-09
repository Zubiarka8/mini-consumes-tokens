"""Order, order line and return models."""

from __future__ import annotations

from dataclasses import dataclass, field
from datetime import datetime
from enum import Enum

from store.common.entities import AuditedEntity, Entity
from store.common.money import Money
from store.customers.models.address import Address


class OrderStatus(Enum):
    PENDING = "pending"
    PAID = "paid"
    PACKED = "packed"
    SHIPPED = "shipped"
    DELIVERED = "delivered"
    CANCELLED = "cancelled"
    RETURNED = "returned"


class ReturnStatus(Enum):
    REQUESTED = "requested"
    APPROVED = "approved"
    REJECTED = "rejected"
    RECEIVED = "received"
    REFUNDED = "refunded"


@dataclass(frozen=True)
class OrderLine:
    product_id: str
    sku: str
    name: str
    unit_price: Money
    quantity: int
    requires_shipping: bool = True
    weight_grams: int = 0

    @property
    def total(self) -> Money:
        return self.unit_price * self.quantity


@dataclass(frozen=True)
class StatusChange:
    status: OrderStatus
    at: datetime
    note: str = ""


@dataclass(kw_only=True)
class Order(AuditedEntity):
    customer_id: str
    lines: list[OrderLine]
    subtotal: Money
    discount_total: Money
    tax_total: Money
    shipping_cost: Money
    total: Money
    shipping_address: Address | None = None
    status: OrderStatus = OrderStatus.PENDING
    history: list[StatusChange] = field(default_factory=list)
    payment_id: str | None = None
    shipment_id: str | None = None
    coupon_codes: list[str] = field(default_factory=list)

    def find_line(self, sku: str) -> OrderLine | None:
        for line in self.lines:
            if line.sku == sku:
                return line
        return None

    @property
    def item_count(self) -> int:
        return sum(line.quantity for line in self.lines)

    @property
    def is_closed(self) -> bool:
        return self.status in (OrderStatus.CANCELLED, OrderStatus.RETURNED)

    @property
    def delivered_at(self) -> datetime | None:
        for change in reversed(self.history):
            if change.status is OrderStatus.DELIVERED:
                return change.at
        return None


@dataclass(kw_only=True)
class ReturnRequest(Entity):
    order_id: str
    customer_id: str
    quantities: dict[str, int]
    reason: str
    status: ReturnStatus = ReturnStatus.REQUESTED
    refund_amount: Money = field(default_factory=Money.zero)
