"""Customer account management."""

from __future__ import annotations

from store.common.clock import Clock
from store.common.errors import ConflictError, InvalidStateError
from store.common.events import CUSTOMER_REGISTERED, EventBus
from store.common.identifiers import IdGenerator
from store.common.money import Money
from store.common.validation import require_email, require_non_empty
from store.customers.models.address import Address, AddressKind
from store.customers.models.customer import Customer, CustomerStatus
from store.customers.models.preferences import Preferences
from store.customers.repositories.customer_repository import CustomerRepository


class CustomerService:
    def __init__(self, customers: CustomerRepository, ids: IdGenerator, clock: Clock,
                 events: EventBus | None = None) -> None:
        self._customers = customers
        self._ids = ids
        self._clock = clock
        self._events = events

    def register(self, email: str, first_name: str, last_name: str, *, phone: str = "",
                 preferences: Preferences | None = None) -> Customer:
        email = require_email(email)
        if self._customers.find_by_email(email) is not None:
            raise ConflictError(f"a customer with email {email} already exists")
        customer = Customer(
            id=self._ids.next_id("cus"),
            email=email,
            first_name=require_non_empty(first_name, "first name"),
            last_name=require_non_empty(last_name, "last name"),
            phone=phone,
            preferences=preferences or Preferences(),
            created_at=self._clock.now(),
        )
        self._customers.add(customer)
        if self._events is not None:
            self._events.publish(CUSTOMER_REGISTERED, {"customer_id": customer.id},
                                 self._clock.now())
        return customer

    def get(self, customer_id: str) -> Customer:
        return self._customers.get(customer_id)

    def update_contact(self, customer_id: str, *, email: str | None = None,
                       phone: str | None = None) -> Customer:
        customer = self._customers.get(customer_id)
        if email is not None:
            email = require_email(email)
            owner = self._customers.find_by_email(email)
            if owner is not None and owner.id != customer.id:
                raise ConflictError(f"email {email} belongs to another customer")
            customer.email = email
        if phone is not None:
            customer.phone = phone
        customer.touch(self._clock.now())
        return self._customers.update(customer)

    def add_address(self, customer_id: str, label: str, line1: str, city: str, postal_code: str,
                    *, country: str = "ES", line2: str = "", region: str = "",
                    kind: AddressKind = AddressKind.BOTH, make_default: bool = False) -> Address:
        customer = self._customers.get(customer_id)
        address = Address(id=self._ids.next_id("adr"), label=label, line1=line1, city=city,
                          postal_code=postal_code, country=country, line2=line2, region=region,
                          kind=kind)
        customer.add_address(address, make_default)
        customer.touch(self._clock.now())
        self._customers.update(customer)
        return address

    def remove_address(self, customer_id: str, address_id: str) -> None:
        customer = self._customers.get(customer_id)
        customer.remove_address(address_id)
        self._customers.update(customer)

    def set_preferences(self, customer_id: str, preferences: Preferences) -> Customer:
        customer = self._customers.get(customer_id)
        customer.preferences = preferences
        return self._customers.update(customer)

    def deposit(self, customer_id: str, amount: Money) -> Money:
        customer = self._customers.get(customer_id)
        balance = customer.credit(amount)
        self._customers.update(customer)
        return balance

    def suspend(self, customer_id: str) -> Customer:
        customer = self._customers.get(customer_id)
        customer.status = CustomerStatus.SUSPENDED
        return self._customers.update(customer)

    def reactivate(self, customer_id: str) -> Customer:
        customer = self._customers.get(customer_id)
        if customer.status is CustomerStatus.CLOSED:
            raise InvalidStateError("closed accounts cannot be reactivated")
        customer.status = CustomerStatus.ACTIVE
        return self._customers.update(customer)

    def close(self, customer_id: str) -> Customer:
        customer = self._customers.get(customer_id)
        customer.status = CustomerStatus.CLOSED
        return self._customers.update(customer)

    def search_by_name(self, text: str) -> list[Customer]:
        needle = text.lower()
        return self._customers.find_where(lambda customer: needle in customer.full_name.lower())
