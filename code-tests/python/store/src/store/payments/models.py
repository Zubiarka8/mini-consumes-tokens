"""Payment models."""

from __future__ import annotations

from dataclasses import dataclass, field
from enum import Enum

from store.common.entities import Entity
from store.common.money import Money


class PaymentStatus(Enum):
    PENDING = "pending"
    CAPTURED = "captured"
    DECLINED = "declined"
    REFUNDED = "refunded"
    PARTIALLY_REFUNDED = "partially_refunded"


@dataclass
class PaymentRequest:
    reference: str
    amount: Money
    customer_id: str
    details: dict[str, str] = field(default_factory=dict)


@dataclass
class PaymentResult:
    approved: bool
    status: PaymentStatus
    transaction_id: str = ""
    message: str = ""


@dataclass(kw_only=True)
class Payment(Entity):
    reference: str
    customer_id: str
    method_code: str
    amount: Money
    status: PaymentStatus
    transaction_id: str = ""
    refunded: Money = field(default_factory=Money.zero)

    @property
    def refundable(self) -> Money:
        return self.amount - self.refunded
