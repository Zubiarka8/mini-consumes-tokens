"""Customer accounts."""

from __future__ import annotations

from dataclasses import dataclass, field
from enum import Enum

from store.common.entities import AuditedEntity
from store.common.errors import InvalidStateError, NotFoundError, ValidationError
from store.common.money import Money
from store.customers.models.address import Address, AddressKind
from store.customers.models.preferences import Preferences


class CustomerStatus(Enum):
    ACTIVE = "active"
    SUSPENDED = "suspended"
    CLOSED = "closed"


@dataclass(kw_only=True)
class Customer(AuditedEntity):
    email: str
    first_name: str
    last_name: str
    phone: str = ""
    status: CustomerStatus = CustomerStatus.ACTIVE
    addresses: list[Address] = field(default_factory=list)
    default_address_id: str | None = None
    preferences: Preferences = field(default_factory=Preferences)
    balance: Money = field(default_factory=Money.zero)
    loyalty_points: int = 0

    @property
    def full_name(self) -> str:
        return f"{self.first_name} {self.last_name}".strip()

    @property
    def is_active(self) -> bool:
        return self.status is CustomerStatus.ACTIVE

    def find_address(self, address_id: str) -> Address:
        for address in self.addresses:
            if address.id == address_id:
                return address
        raise NotFoundError("address", address_id)

    def default_address(self) -> Address | None:
        if self.default_address_id is None:
            return self.addresses[0] if self.addresses else None
        return self.find_address(self.default_address_id)

    def add_address(self, address: Address, make_default: bool = False) -> None:
        self.addresses.append(address)
        if make_default or self.default_address_id is None:
            self.default_address_id = address.id

    def remove_address(self, address_id: str) -> None:
        address = self.find_address(address_id)
        self.addresses.remove(address)
        if self.default_address_id == address_id:
            self.default_address_id = self.addresses[0].id if self.addresses else None

    def shipping_addresses(self) -> list[Address]:
        return [address for address in self.addresses if address.usable_for(AddressKind.SHIPPING)]

    def credit(self, amount: Money) -> Money:
        if amount.is_zero() or amount.amount < 0:
            raise ValidationError("credit amount must be positive")
        self.balance = self.balance + amount
        return self.balance

    def debit(self, amount: Money) -> Money:
        if not self.is_active:
            raise InvalidStateError("account is not active")
        if amount > self.balance:
            raise ValidationError("insufficient account balance")
        self.balance = self.balance - amount
        return self.balance

    def earn_points(self, order_total: Money) -> int:
        earned = int(order_total.amount)
        self.loyalty_points += earned
        return earned
