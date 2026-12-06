"""Customer storage."""

from __future__ import annotations

from store.customers.models.customer import Customer, CustomerStatus
from store.persistence.repository import InMemoryRepository


class CustomerRepository(InMemoryRepository[Customer]):
    entity_name = "customer"

    def find_by_email(self, email: str) -> Customer | None:
        return self.first_where(lambda customer: customer.email == email.lower())

    def with_status(self, status: CustomerStatus) -> list[Customer]:
        return self.find_where(lambda customer: customer.status is status)
