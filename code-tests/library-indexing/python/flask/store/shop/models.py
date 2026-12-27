from dataclasses import dataclass
from decimal import Decimal

ROLES = ("customer", "support", "manager")
STAFF = ("support", "manager")


@dataclass(frozen=True)
class Product:
    id: int
    name: str
    price_cents: int = 0
    stock: int = 0
    members_only: bool = False
    category: str = ""
    description: str = ""

    @property
    def price(self) -> Decimal:
        return Decimal(self.price_cents) / 100


@dataclass(frozen=True)
class User:
    id: int
    email: str
    name: str
    role: str = "customer"

    @property
    def is_staff(self) -> bool:
        return self.role in STAFF


@dataclass(frozen=True)
class Quote:
    subtotal: int
    member_discount: int
    coupon_discount: int
    shipping: int

    @property
    def total(self) -> int:
        return self.subtotal - self.member_discount - self.coupon_discount + self.shipping


@dataclass(frozen=True)
class Page:
    items: list
    number: int
    pages: int
    total: int
